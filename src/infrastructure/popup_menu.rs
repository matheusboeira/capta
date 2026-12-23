use std::{cell::RefCell, iter, pin::Pin, ptr, rc::Rc};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            BitBlt, CreateSolidBrush, DeleteObject, ExcludeClipRect, HBRUSH, HDC, InvalidateRect, SRCCOPY,
            ScreenToClient, WindowFromDC,
        },
        System::Threading::GetCurrentThreadId,
        UI::{
            Accessibility::{MSAA_MENU_SIG, MSAAMENUINFO},
            Controls::{
                DRAWITEMSTRUCT, DRAWITEMSTRUCT_CTL_TYPE, MEASUREITEMSTRUCT, ODS_DISABLED, ODS_FLAGS, ODS_SELECTED,
                ODT_MENU,
            },
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::VK_RETURN,
            WindowsAndMessaging::{
                CallNextHookEx, CreatePopupMenu, DestroyMenu, EndMenu, GetCursorPos, GetMenuItemCount,
                GetMenuItemInfoW, GetMenuItemRect, HMENU, InsertMenuItemW, MENU_ITEM_STATE, MENU_ITEM_TYPE, MENUINFO,
                MENUITEMINFOW, MFS_DISABLED, MFS_ENABLED, MFS_HILITE, MFT_OWNERDRAW, MFT_SEPARATOR, MIIM_DATA,
                MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_SUBMENU, MIM_BACKGROUND, MN_GETHMENU, MSG, MSGF_MENU,
                MenuItemFromPoint, PostMessageW, SW_HIDE, SendMessageW, SetForegroundWindow, SetMenuInfo,
                SetMenuItemInfoW, SetWindowsHookExW, ShowWindow, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTALIGN,
                TPM_RIGHTBUTTON, TPM_VERTICAL, TPMPARAMS, TRACK_POPUP_MENU_FLAGS, TrackPopupMenu, TrackPopupMenuEx,
                UnhookWindowsHookEx, WH_MSGFILTER, WM_COMMAND, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
                WM_LBUTTONUP, WM_MOUSEMOVE, WM_NULL, WM_RBUTTONDOWN, WM_RBUTTONUP,
            },
        },
    },
    core::{Error, PWSTR, Result},
};

use super::{
    chrome_canvas::{CIRCLE, ChromeCanvas, Tint},
    fonts::{CHROME_FACE, Fonts},
    frame::Frame,
    gdi::{colorref, from_win_rect, win_rect},
    icons::{self, Icon},
    screen_areas::{class_of, thread_windows},
    theme::system_theme,
    window_frame::{color_border, round_corners},
};
use crate::{
    application::ports::TextMeasure,
    domain::{
        geometry::{Point, Rect, Scale, Size},
        shapes::{Color, Font},
    },
};

pub const NO_COMMAND: i32 = 0;

const FIRST_COMMAND: i32 = 1;
const HANDLED: Option<LRESULT> = Some(LRESULT(1));
const TAKEN_FROM_THE_MENU: LRESULT = LRESULT(1);
const LEFT_TO_THE_MENU: LRESULT = LRESULT(0);
const SHORTCUT_SEPARATOR: char = '\t';
const ROW_HEIGHT: i32 = 32;
const DIVIDER_HEIGHT: i32 = 9;
const DIVIDER_THICKNESS: i32 = 1;
const LABEL_TEXT: i32 = 14;
const SHORTCUT_TEXT: i32 = 13;
const ICON_SIDE: i32 = 16;
const ICON_LEFT: i32 = 10;
const ICONED_LABEL_LEFT: i32 = 38;
const PLAIN_LABEL_LEFT: i32 = 14;
const ASIDE_GAP: i32 = 28;
const RIGHT_PADDING: i32 = 10;
const HOVER_INSET: i32 = 4;
const HOVER_RADIUS: f32 = 6.0;
const STEP_INSET: i32 = 2;
const NARROWEST_MENU: i32 = 200;
const NARROWEST_SELECT: i32 = 112;
const STEPS: usize = 3;
const MIDDLE_STEP: usize = 1;
const MENU_CLASS: &str = "#32768";
const SQUARE_SHADOW_CLASS: &str = "SysShadow";

struct MenuPalette {
    background: Color,
    text: Color,
    muted: Color,
    hover: Color,
    divider: Tint,
    edge: Color,
}

const DARK: MenuPalette = MenuPalette {
    background: Color { red: 0x2C, green: 0x2C, blue: 0x2C },
    text: Color { red: 0xFF, green: 0xFF, blue: 0xFF },
    muted: Color { red: 0xA3, green: 0xA3, blue: 0xA3 },
    hover: Color { red: 0x3D, green: 0x3D, blue: 0x3D },
    divider: Tint {
        color: Color { red: 0xFF, green: 0xFF, blue: 0xFF },
        opacity: 0x1A,
    },
    edge: Color { red: 0x3D, green: 0x3D, blue: 0x3D },
};

const LIGHT: MenuPalette = MenuPalette {
    background: Color { red: 0xF9, green: 0xF9, blue: 0xF9 },
    text: Color { red: 0x1A, green: 0x1A, blue: 0x1A },
    muted: Color { red: 0x5D, green: 0x5D, blue: 0x5D },
    hover: Color { red: 0xEA, green: 0xEA, blue: 0xEA },
    divider: Tint {
        color: Color { red: 0x00, green: 0x00, blue: 0x00 },
        opacity: 0x1A,
    },
    edge: Color { red: 0xE3, green: 0xE3, blue: 0xE3 },
};

const PALETTES: [MenuPalette; 2] = [DARK, LIGHT];

pub enum Entry {
    Command { id: i32, label: String, icon: Option<Icon> },
    Staying { id: i32, label: String, icon: Icon },
    Note { id: i32, label: String, icon: Option<Icon> },
    Submenu { label: String, icon: Icon, entries: Vec<Entry> },
    Steps { ids: [i32; STEPS], label: String },
}

impl Entry {
    pub fn command(id: i32, label: &str, icon: Icon) -> Entry {
        Entry::Command { id, label: label.into(), icon: Some(icon) }
    }

    fn has_icon(&self) -> bool {
        match self {
            Entry::Command { icon, .. } | Entry::Note { icon, .. } => icon.is_some(),
            Entry::Staying { .. } | Entry::Submenu { .. } | Entry::Steps { .. } => true,
        }
    }
}

struct Item<'a> {
    name: &'a str,
    id: u32,
    state: MENU_ITEM_STATE,
    submenu: Option<HMENU>,
    kind: MENU_ITEM_TYPE,
    stays: bool,
}

impl Item<'_> {
    fn enabled(name: &str, id: i32) -> Item<'_> {
        Item {
            name,
            id: id as u32,
            state: MFS_ENABLED,
            submenu: None,
            kind: MFT_OWNERDRAW,
            stays: false,
        }
    }

    fn staying(name: &str, id: i32) -> Item<'_> {
        Item { stays: true, ..Item::enabled(name, id) }
    }

    fn opening(name: &str, submenu: HMENU) -> Item<'_> {
        Item { submenu: Some(submenu), ..Item::enabled(name, NO_COMMAND) }
    }

    fn disabled(name: &str, id: i32) -> Item<'_> {
        Item { state: MFS_DISABLED, ..Item::enabled(name, id) }
    }

    fn divider() -> Item<'static> {
        Item {
            kind: MFT_OWNERDRAW | MFT_SEPARATOR,
            ..Item::enabled("", NO_COMMAND)
        }
    }
}

struct Style {
    palette: &'static MenuPalette,
    scale: Scale,
    fonts: Fonts,
    narrowest: i32,
}

impl Style {
    fn for_dpi(dpi: u32) -> Result<Style> {
        let palette = &PALETTES[system_theme() as usize];

        Ok(Style {
            palette,
            scale: Scale::from_dpi(dpi as i32),
            fonts: Fonts::new(CHROME_FACE)?,
            narrowest: NARROWEST_MENU,
        })
    }

    fn text_width(&self, text: &str, height: i32) -> i32 {
        self.fonts.measure(text, self.scale.px(height)).width
    }

    fn write_centered(&self, frame: &Frame, left: i32, text: &str, font: Font) {
        let height = self.fonts.measure(text, font.height).height;
        let top = (frame.size().height - height) / 2;

        self.fonts.write(frame.dc(), Point { x: left, y: top }, text, font);
    }
}

struct HoverShape {
    inset: i32,
    radius: f32,
}

trait Piece {
    fn width(&self, style: &Style) -> i32;
    fn height(&self) -> i32;
    fn paint(&self, frame: &mut Frame, style: &Style, ink: Color);

    fn hover_band(&self, row: Rect, _pointer: Option<Point>) -> Rect {
        row
    }

    fn hover_shape(&self) -> HoverShape {
        HoverShape { inset: 0, radius: HOVER_RADIUS }
    }

    fn steps(&self) -> Option<[u32; STEPS]> {
        None
    }
}

struct Divider;

impl Piece for Divider {
    fn width(&self, _: &Style) -> i32 {
        0
    }

    fn height(&self) -> i32 {
        DIVIDER_HEIGHT
    }

    fn paint(&self, frame: &mut Frame, style: &Style, _: Color) {
        let whole = frame.bounds();
        let thickness = style.scale.px(DIVIDER_THICKNESS).max(1);

        let line = Rect::sized(
            Point { x: 0, y: (whole.height() - thickness) / 2 },
            Size { width: whole.width(), height: thickness },
        );

        ChromeCanvas::new(frame, Point::default()).fill_rounded(line, 0.0, style.palette.divider);
    }
}

struct Label {
    text: String,
    icon: Option<Icon>,
    left: i32,
}

impl Label {
    fn width(&self, style: &Style) -> i32 {
        style.scale.px(self.left) + style.text_width(&self.text, LABEL_TEXT)
    }

    fn paint(&self, frame: &mut Frame, style: &Style, ink: Color) {
        let scale = style.scale;

        if let Some(icon) = self.icon {
            let area = centered_square(frame, scale.px(ICON_LEFT), scale.px(ICON_SIDE));
            ChromeCanvas::new(frame, Point::default()).icon(icon, area, Tint::opaque(ink));
        }

        style.write_centered(frame, scale.px(self.left), &self.text, Font { color: ink, height: scale.px(LABEL_TEXT) });
    }
}

struct Command {
    label: Label,
    shortcut: Option<String>,
}

impl Command {
    fn new(text: &str, icon: Option<Icon>, left: i32) -> Command {
        let (label, shortcut) =
            text.split_once(SHORTCUT_SEPARATOR).map_or((text, None), |(label, shortcut)| (label, Some(shortcut)));

        Command {
            label: Label { text: label.into(), icon, left },
            shortcut: shortcut.map(String::from),
        }
    }
}

impl Piece for Command {
    fn width(&self, style: &Style) -> i32 {
        let shortcut = self
            .shortcut
            .as_deref()
            .map_or(0, |shortcut| style.scale.px(ASIDE_GAP) + style.text_width(shortcut, SHORTCUT_TEXT));

        self.label.width(style) + shortcut + style.scale.px(RIGHT_PADDING)
    }

    fn height(&self) -> i32 {
        ROW_HEIGHT
    }

    fn paint(&self, frame: &mut Frame, style: &Style, ink: Color) {
        self.label.paint(frame, style, ink);

        let Some(shortcut) = self.shortcut.as_deref() else {
            return;
        };

        let font = Font {
            color: style.palette.muted,
            height: style.scale.px(SHORTCUT_TEXT),
        };

        let width = style.fonts.measure(shortcut, font.height).width;
        let left = frame.size().width - style.scale.px(RIGHT_PADDING) - width;

        style.write_centered(frame, left, shortcut, font);
    }
}

struct Stepper {
    label: String,
    commands: [u32; STEPS],
}

impl Piece for Stepper {
    fn width(&self, style: &Style) -> i32 {
        STEPS as i32 * (style.text_width(&self.label, LABEL_TEXT) + 2 * style.scale.px(PLAIN_LABEL_LEFT))
    }

    fn height(&self) -> i32 {
        ROW_HEIGHT
    }

    fn paint(&self, frame: &mut Frame, style: &Style, ink: Color) {
        let [less, middle, more] = thirds(frame.bounds());
        let side = style.scale.px(ICON_SIDE);
        let mut canvas = ChromeCanvas::new(frame, Point::default());
        canvas.icon(icons::MINUS, square_in(less, side), Tint::opaque(ink));
        canvas.icon(icons::PLUS, square_in(more, side), Tint::opaque(ink));
        let font = Font { color: ink, height: style.scale.px(LABEL_TEXT) };
        let width = style.fonts.measure(&self.label, font.height).width;

        style.write_centered(frame, middle.left + (middle.width() - width) / 2, &self.label, font);
    }

    fn hover_band(&self, row: Rect, pointer: Option<Point>) -> Rect {
        let step = pointer.filter(|at| row.contains(*at)).map_or(MIDDLE_STEP, |at| step_at(row, at.x));

        thirds(row)[step]
    }

    fn hover_shape(&self) -> HoverShape {
        HoverShape { inset: STEP_INSET, radius: CIRCLE }
    }

    fn steps(&self) -> Option<[u32; STEPS]> {
        Some(self.commands)
    }
}

fn thirds(row: Rect) -> [Rect; STEPS] {
    let edge = |index: usize| row.left + row.width() * index as i32 / STEPS as i32;

    [0, 1, 2].map(|index| Rect { left: edge(index), right: edge(index + 1), ..row })
}

fn step_at(row: Rect, x: i32) -> usize {
    let step = (x - row.left) * STEPS as i32 / row.width().max(1);

    step.clamp(0, MIDDLE_STEP as i32 * 2) as usize
}

fn square_in(area: Rect, side: i32) -> Rect {
    let corner = Point {
        x: area.left + (area.width() - side) / 2,
        y: area.top + (area.height() - side) / 2,
    };

    Rect::sized(corner, Size { width: side, height: side })
}

struct Opener {
    label: Label,
}

impl Piece for Opener {
    fn width(&self, style: &Style) -> i32 {
        self.label.width(style) + style.scale.px(ASIDE_GAP + ICON_SIDE + RIGHT_PADDING)
    }

    fn height(&self) -> i32 {
        ROW_HEIGHT
    }

    fn paint(&self, frame: &mut Frame, style: &Style, ink: Color) {
        self.label.paint(frame, style, ink);
        let side = style.scale.px(ICON_SIDE);
        let area = centered_square(frame, frame.size().width - style.scale.px(RIGHT_PADDING) - side, side);

        ChromeCanvas::new(frame, Point::default()).icon(icons::SUBMENU, area, Tint::opaque(style.palette.muted));
    }
}

#[repr(C)]
struct Row {
    accessible: MSAAMENUINFO,
    _accessible_name: Vec<u16>,
    style: Rc<Style>,
    piece: Box<dyn Piece>,
    staying: Option<Choice>,
}

#[derive(Clone, Copy)]
struct Choice {
    owner: HWND,
    command: u32,
}

impl Row {
    fn new(name: &str, style: &Rc<Style>, piece: Box<dyn Piece>, staying: Option<Choice>) -> Pin<Box<Row>> {
        let mut wide: Vec<u16> = name.encode_utf16().chain(iter::once(0)).collect();

        let accessible = MSAAMENUINFO {
            dwMSAASignature: MSAA_MENU_SIG as u32,
            cchWText: (wide.len() - 1) as u32,
            pszWText: PWSTR(wide.as_mut_ptr()),
        };

        Box::pin(Row {
            accessible,
            _accessible_name: wide,
            style: Rc::clone(style),
            piece,
            staying,
        })
    }

    fn size(&self) -> Size {
        let scale = self.style.scale;

        Size {
            width: self.piece.width(&self.style).max(scale.px(self.style.narrowest)),
            height: scale.px(self.piece.height()),
        }
    }

    fn painted(&self, size: Size, state: ODS_FLAGS, pointer: Option<Point>) -> Result<Frame> {
        let (palette, scale) = (self.style.palette, self.style.scale);
        let is_disabled = has(state, ODS_DISABLED);
        let mut frame = Frame::blank(size)?;
        let whole = frame.bounds();
        let mut canvas = ChromeCanvas::new(&mut frame, Point::default());
        canvas.fill_rounded(whole, 0.0, Tint::opaque(palette.background));

        if has(state, ODS_SELECTED) && !is_disabled {
            let (lit, shape) = (self.piece.hover_band(whole, pointer), self.piece.hover_shape());

            let band = Rect {
                left: lit.left + scale.px(HOVER_INSET),
                top: lit.top + scale.px(shape.inset),
                right: lit.right - scale.px(HOVER_INSET),
                bottom: lit.bottom - scale.px(shape.inset),
            };

            canvas.fill_rounded(band, scale.exact_px(shape.radius), Tint::opaque(palette.hover));
        }

        let ink = if is_disabled { palette.muted } else { palette.text };
        self.piece.paint(&mut frame, &self.style, ink);

        Ok(frame)
    }
}

pub struct Menu {
    owner: HWND,
    handle: HMENU,
    background: HBRUSH,
    style: Rc<Style>,
    rows: RefCell<Vec<Pin<Box<Row>>>>,
}

pub fn measure(lparam: LPARAM) -> Option<LRESULT> {
    let measured = unsafe { (lparam.0 as *mut MEASUREITEMSTRUCT).as_mut() }?;
    let row = row_of(measured.CtlType, measured.itemData)?;
    let size = row.size();
    measured.itemWidth = size.width as u32;
    measured.itemHeight = size.height as u32;

    HANDLED
}

pub fn draw(lparam: LPARAM) -> Option<LRESULT> {
    let drawn = unsafe { (lparam.0 as *const DRAWITEMSTRUCT).as_ref() }?;
    let row = row_of(drawn.CtlType, drawn.itemData)?;
    let area = from_win_rect(drawn.rcItem);
    let RECT { left, top, right, bottom } = drawn.rcItem;

    if let Ok(frame) = row.painted(area.size(), drawn.itemState, pointer_on(drawn.hDC, area)) {
        let _ = unsafe { BitBlt(drawn.hDC, left, top, area.width(), area.height(), Some(frame.dc()), 0, 0, SRCCOPY) };
    }

    unsafe { ExcludeClipRect(drawn.hDC, left, top, right, bottom) };

    HANDLED
}

fn pointer_on(dc: HDC, item: Rect) -> Option<Point> {
    let mut cursor = POINT::default();
    unsafe { GetCursorPos(&mut cursor) }.ok()?;
    unsafe { ScreenToClient(WindowFromDC(dc), &mut cursor) }.as_bool().then_some(())?;

    Some(Point { x: cursor.x - item.left, y: cursor.y - item.top })
}

pub fn frame_open_menus() -> Option<LRESULT> {
    let palette = &PALETTES[system_theme() as usize];
    let (menus, others): (Vec<HWND>, Vec<HWND>) = thread_windows().into_iter().partition(|window| is_menu(*window));
    let has_round_corners = menus.into_iter().map(|menu| frame_menu(menu, palette)).last().unwrap_or_default();

    if has_round_corners {
        others.into_iter().filter(|window| class_of(*window) == SQUARE_SHADOW_CLASS).for_each(hide);
    }

    None
}

pub fn dismiss() {
    let _ = unsafe { EndMenu() };
}

pub fn command_at(index: usize) -> i32 {
    FIRST_COMMAND + index as i32
}

pub fn index_of(command: i32) -> Option<usize> {
    usize::try_from(command - FIRST_COMMAND).ok()
}

fn row_of<'a>(control: DRAWITEMSTRUCT_CTL_TYPE, data: usize) -> Option<&'a Row> {
    if control != ODT_MENU {
        return None;
    }

    let row = unsafe { (data as *const Row).as_ref() }?;

    (row.accessible.dwMSAASignature == MSAA_MENU_SIG as u32).then_some(row)
}

fn is_menu(window: HWND) -> bool {
    class_of(window) == MENU_CLASS
}

fn has(state: ODS_FLAGS, flag: ODS_FLAGS) -> bool {
    state.0 & flag.0 != 0
}

fn centered_square(frame: &Frame, left: i32, side: i32) -> Rect {
    let top = (frame.size().height - side) / 2;

    Rect::sized(Point { x: left, y: top }, Size { width: side, height: side })
}

fn label_left<'a>(mut entries: impl Iterator<Item = &'a Entry>) -> i32 {
    if entries.any(Entry::has_icon) {
        return ICONED_LABEL_LEFT;
    }

    PLAIN_LABEL_LEFT
}

impl Menu {
    pub fn with(owner: HWND, groups: &[&[Entry]]) -> Result<Menu> {
        let menu = Menu::new(owner, Style::for_dpi(unsafe { GetDpiForWindow(owner) })?)?;
        menu.fill(groups)?;

        Ok(menu)
    }

    pub fn of_choices(owner: HWND, labels: &[String], chosen: usize) -> Result<Menu> {
        let style = Style {
            narrowest: NARROWEST_SELECT,
            ..Style::for_dpi(unsafe { GetDpiForWindow(owner) })?
        };
        let menu = Menu::new(owner, style)?;
        menu.fill(&[&choices(labels, chosen)])?;

        Ok(menu)
    }

    pub fn pick(&self) -> i32 {
        self.pick_with(track)
    }

    pub fn pick_under(&self, button: Rect) -> i32 {
        self.pick_with(|window, menu| track_beside(window, menu, button, (TPM_RIGHTALIGN, button.right)))
    }

    pub fn pick_from_select(&self, select: Rect) -> i32 {
        self.pick_with(|window, menu| track_beside(window, menu, select, (TPM_LEFTALIGN, select.left)))
    }

    fn pick_with(&self, tracking: impl FnOnce(HWND, HMENU) -> i32) -> i32 {
        let hook = unsafe { SetWindowsHookExW(WH_MSGFILTER, Some(keep_open), None, GetCurrentThreadId()) };
        let picked = tracking(self.owner, self.handle);

        if let Ok(hook) = hook {
            let _ = unsafe { UnhookWindowsHookEx(hook) };
        }

        picked
    }

    pub fn change(&self, entry: &Entry) -> bool {
        let (item, piece) = made_of(entry, ICONED_LABEL_LEFT);

        let Some(shown) = items_of(self.handle).into_iter().find(|shown| shown.wID == item.id) else {
            return false;
        };

        let lit = shown.fState.0 & MFS_HILITE.0;
        let item = Item { state: MENU_ITEM_STATE(item.state.0 | lit), ..item };
        let info = MENUITEMINFOW { fMask: MIIM_STATE | MIIM_DATA, ..self.info(&item, piece) };
        let changed = unsafe { SetMenuItemInfoW(self.handle, item.id, false, &info) };

        for (window, _) in open_menus().into_iter().filter(|(_, menu)| *menu == self.handle) {
            let _ = unsafe { InvalidateRect(Some(window), None, false) };
        }

        changed.is_ok()
    }

    fn new(owner: HWND, style: Style) -> Result<Menu> {
        let background = unsafe { CreateSolidBrush(colorref(style.palette.background)) };

        if background.is_invalid() {
            return Err(Error::from_thread());
        }

        let handle = popup(background).inspect_err(|_| {
            let _ = unsafe { DeleteObject(background.into()) };
        })?;

        Ok(Menu {
            owner,
            handle,
            background,
            style: Rc::new(style),
            rows: RefCell::default(),
        })
    }

    fn fill(&self, groups: &[&[Entry]]) -> Result<()> {
        let handle = self.handle;
        let filled: Vec<&[Entry]> = groups.iter().copied().filter(|group| !group.is_empty()).collect();
        let left = label_left(filled.iter().flat_map(|group| group.iter()));

        for (index, group) in filled.iter().enumerate() {
            if index > 0 {
                self.insert(handle, Item::divider(), Box::new(Divider))?;
            }

            self.append_all(handle, group, left)?;
        }

        Ok(())
    }

    fn append_all(&self, menu: HMENU, entries: &[Entry], left: i32) -> Result<()> {
        entries.iter().try_for_each(|entry| self.append(menu, entry, left))
    }

    fn append(&self, menu: HMENU, entry: &Entry, left: i32) -> Result<()> {
        let (item, piece) = made_of(entry, left);

        let Entry::Submenu { label, entries, .. } = entry else {
            return self.insert(menu, item, piece);
        };

        self.append_submenu(menu, label, entries, piece)
    }

    fn append_submenu(&self, menu: HMENU, label: &str, entries: &[Entry], opener: Box<dyn Piece>) -> Result<()> {
        let submenu = popup(self.background)?;
        let filled = self.append_all(submenu, entries, label_left(entries.iter()));
        let appended = filled.and_then(|_| self.insert(menu, Item::opening(label, submenu), opener));

        appended.inspect_err(|_| {
            let _ = unsafe { DestroyMenu(submenu) };
        })
    }

    fn insert(&self, menu: HMENU, item: Item, piece: Box<dyn Piece>) -> Result<()> {
        let info = self.info(&item, piece);
        let end = unsafe { GetMenuItemCount(Some(menu)) } as u32;

        unsafe { InsertMenuItemW(menu, end, true, &info) }
    }

    fn info(&self, item: &Item, piece: Box<dyn Piece>) -> MENUITEMINFOW {
        let staying = item.stays.then_some(Choice { owner: self.owner, command: item.id });
        let row = Row::new(item.name, &self.style, piece, staying);
        let data = ptr::from_ref::<Row>(&row) as usize;
        self.rows.borrow_mut().push(row);

        MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_ID | MIIM_STATE | MIIM_SUBMENU | MIIM_FTYPE | MIIM_DATA,
            fType: item.kind,
            fState: item.state,
            wID: item.id,
            hSubMenu: item.submenu.unwrap_or_default(),
            dwItemData: data,
            ..Default::default()
        }
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        let _ = unsafe { DestroyMenu(self.handle) };
        let _ = unsafe { DeleteObject(self.background.into()) };
    }
}

fn choices(labels: &[String], chosen: usize) -> Vec<Entry> {
    let choice = |(index, label): (usize, &String)| Entry::Command {
        id: command_at(index),
        label: label.clone(),
        icon: (index == chosen).then_some(icons::CHECK),
    };

    labels.iter().enumerate().map(choice).collect()
}

fn made_of(entry: &Entry, left: i32) -> (Item<'_>, Box<dyn Piece>) {
    match entry {
        Entry::Command { id, label, icon } => (Item::enabled(label, *id), Box::new(Command::new(label, *icon, left))),
        Entry::Staying { id, label, icon } => {
            (Item::staying(label, *id), Box::new(Command::new(label, Some(*icon), left)))
        }
        Entry::Note { id, label, icon } => (Item::disabled(label, *id), Box::new(Command::new(label, *icon, left))),
        Entry::Steps { ids, label } => {
            let stepper = Stepper { label: label.clone(), commands: ids.map(|id| id as u32) };

            (Item::staying(label, ids[MIDDLE_STEP]), Box::new(stepper))
        }
        Entry::Submenu { label, icon, .. } => {
            let label_piece = Label { text: label.clone(), icon: Some(*icon), left };

            (Item::enabled(label, NO_COMMAND), Box::new(Opener { label: label_piece }))
        }
    }
}

unsafe extern "system" fn keep_open(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let message = unsafe { (lparam.0 as *const MSG).as_ref() }.filter(|_| code == MSGF_MENU as i32);

    if let Some(answer) = message.and_then(step) {
        return answer;
    }

    let chosen = message.filter(|message| is_choice(message)).and_then(|message| Some((message, lit_choice()?)));

    let Some((message, choice)) = chosen else {
        return unsafe { CallNextHookEx(None, code, wparam, lparam) };
    };

    unsafe { SendMessageW(choice.owner, WM_COMMAND, Some(WPARAM(choice.command as usize)), None) };

    if message.message == WM_KEYDOWN {
        return TAKEN_FROM_THE_MENU;
    }

    LEFT_TO_THE_MENU
}

struct StepsUnder {
    window: HWND,
    area: Rect,
    owner: HWND,
    commands: [u32; STEPS],
}

fn step(message: &MSG) -> Option<LRESULT> {
    let steps = steps_under(message.pt)?;

    match message.message {
        WM_MOUSEMOVE => steps.repaint(),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN => Some(TAKEN_FROM_THE_MENU),
        WM_LBUTTONUP | WM_RBUTTONUP => Some(steps.press(message.pt.x)),
        _ => None,
    }
}

impl StepsUnder {
    fn repaint(&self) -> Option<LRESULT> {
        let _ = unsafe { InvalidateRect(Some(self.window), None, false) };

        None
    }

    fn press(&self, x: i32) -> LRESULT {
        let command = self.commands[step_at(self.area, x)];
        unsafe { SendMessageW(self.owner, WM_COMMAND, Some(WPARAM(command as usize)), None) };

        TAKEN_FROM_THE_MENU
    }
}

fn steps_under(point: POINT) -> Option<StepsUnder> {
    open_menus().into_iter().find_map(|(window, menu)| steps_at(window, menu, point))
}

fn steps_at(window: HWND, menu: HMENU, point: POINT) -> Option<StepsUnder> {
    let place = u32::try_from(unsafe { MenuItemFromPoint(Some(window), menu, point) }).ok()?;
    let row = row_of(ODT_MENU, item_at(menu, place).ok()?.dwItemData)?;
    let (commands, owner) = (row.piece.steps()?, row.staying?.owner);
    let mut area = RECT::default();
    unsafe { GetMenuItemRect(Some(window), menu, place, &mut area) }.ok()?;

    Some(StepsUnder { window, area: from_win_rect(area), owner, commands })
}

fn is_choice(message: &MSG) -> bool {
    match message.message {
        WM_LBUTTONUP | WM_RBUTTONUP => true,
        WM_KEYDOWN => message.wParam.0 == usize::from(VK_RETURN.0),
        _ => false,
    }
}

fn lit_choice() -> Option<Choice> {
    let items = open_menus().into_iter().flat_map(|(_, menu)| items_of(menu));
    let lit = items.filter(|item| item.fState.0 & MFS_HILITE.0 != 0);

    lit.filter_map(|item| row_of(ODT_MENU, item.dwItemData)).find_map(|row| row.staying)
}

fn items_of(menu: HMENU) -> Vec<MENUITEMINFOW> {
    let count = unsafe { GetMenuItemCount(Some(menu)) }.max(0) as u32;

    (0..count).filter_map(|place| item_at(menu, place).ok()).collect()
}

fn item_at(menu: HMENU, place: u32) -> Result<MENUITEMINFOW> {
    let mut info = MENUITEMINFOW {
        cbSize: size_of::<MENUITEMINFOW>() as u32,
        fMask: MIIM_FTYPE | MIIM_ID | MIIM_STATE | MIIM_DATA,
        ..Default::default()
    };

    unsafe { GetMenuItemInfoW(menu, place, true, &mut info)? };

    Ok(info)
}

fn open_menus() -> Vec<(HWND, HMENU)> {
    let menu_in = |window: HWND| HMENU(unsafe { SendMessageW(window, MN_GETHMENU, None, None) }.0 as _);

    thread_windows().into_iter().filter(|window| is_menu(*window)).map(|window| (window, menu_in(window))).collect()
}

fn popup(background: HBRUSH) -> Result<HMENU> {
    let menu = unsafe { CreatePopupMenu()? };

    let info = MENUINFO {
        cbSize: size_of::<MENUINFO>() as u32,
        fMask: MIM_BACKGROUND,
        hbrBack: background,
        ..Default::default()
    };

    let styled = unsafe { SetMenuInfo(menu, &info) };

    styled.map(|_| menu).inspect_err(|_| {
        let _ = unsafe { DestroyMenu(menu) };
    })
}

fn track(window: HWND, menu: HMENU) -> i32 {
    let mut cursor = POINT::default();

    unsafe {
        let _ = GetCursorPos(&mut cursor);
        let _ = SetForegroundWindow(window);
        let picked = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, cursor.x, cursor.y, None, window, None);
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));

        picked.0
    }
}

fn track_beside(window: HWND, menu: HMENU, button: Rect, (side, x): (TRACK_POPUP_MENU_FLAGS, i32)) -> i32 {
    let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_VERTICAL | side;
    let kept_clear = TPMPARAMS {
        cbSize: size_of::<TPMPARAMS>() as u32,
        rcExclude: win_rect(button),
    };

    unsafe {
        let _ = SetForegroundWindow(window);
        let picked = TrackPopupMenuEx(menu, flags.0, x, button.bottom, window, Some(&raw const kept_clear));
        let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));

        picked.0
    }
}

fn frame_menu(menu: HWND, palette: &MenuPalette) -> bool {
    color_border(menu, colorref(palette.edge));

    round_corners(menu)
}

fn hide(window: HWND) {
    let _ = unsafe { ShowWindow(window, SW_HIDE) };
}

#[cfg(test)]
mod tests {
    use super::*;

    const MENU_ICONS: [Icon; 11] = [
        icons::VIEWFINDER,
        icons::TIMER,
        icons::RECENT,
        icons::GEAR,
        icons::REFRESH,
        icons::POWER,
        icons::COPY,
        icons::COPY_TEXT,
        icons::SAVE,
        icons::CLOSE,
        icons::SUBMENU,
    ];

    const ICON_SIDES: [i32; 3] = [16, 20, 24];
    const CENTERING_TOLERANCE: i32 = 1;
    const ROW: Size = Size { width: 200, height: 32 };
    const OPAQUE: u32 = 0xFF00_0000;
    const BLUE: u32 = 0xFF;

    fn dark(dpi: i32) -> Style {
        Style {
            palette: &DARK,
            scale: Scale::from_dpi(dpi),
            fonts: Fonts::new(CHROME_FACE).unwrap(),
            narrowest: NARROWEST_MENU,
        }
    }

    fn style(dpi: i32) -> Rc<Style> {
        Rc::new(dark(dpi))
    }

    fn pixel(color: Color) -> u32 {
        OPAQUE | (color.red as u32) << 16 | (color.green as u32) << 8 | color.blue as u32
    }

    fn at(frame: &Frame, x: i32, y: i32) -> u32 {
        frame.pixels()[(y * frame.size().width + x) as usize]
    }

    fn icon_frame(icon: Icon, side: i32) -> Frame {
        let mut frame = Frame::blank(Size { width: side, height: side }).unwrap();
        let area = frame.bounds();
        ChromeCanvas::new(&mut frame, Point::default()).icon(icon, area, Tint::opaque(DARK.text));

        frame
    }

    fn inked_columns_and_rows(frame: &Frame, side: i32) -> ([i32; 2], [i32; 2]) {
        let inked = |x: i32, y: i32| frame.pixels()[(y * side + x) as usize] >> 24 > 0;
        let columns: Vec<i32> = (0..side).filter(|x| (0..side).any(|y| inked(*x, y))).collect();
        let rows: Vec<i32> = (0..side).filter(|y| (0..side).any(|x| inked(x, *y))).collect();

        ([columns[0], columns[columns.len() - 1]], [rows[0], rows[rows.len() - 1]])
    }

    #[test]
    fn every_menu_icon_sits_in_the_middle_of_its_square() {
        for side in ICON_SIDES {
            for icon in MENU_ICONS {
                let frame = icon_frame(icon, side);
                let ([left, right], [top, bottom]) = inked_columns_and_rows(&frame, side);

                assert!((left - (side - 1 - right)).abs() <= CENTERING_TOLERANCE, "{side}: {left}..{right}");
                assert!((top - (side - 1 - bottom)).abs() <= CENTERING_TOLERANCE, "{side}: {top}..{bottom}");
            }
        }
    }

    #[test]
    fn commands_count_from_one_and_map_back_to_their_place() {
        assert_eq!(command_at(0), 1);
        assert_eq!(index_of(command_at(3)), Some(3));
        assert_eq!(index_of(0), None);
    }

    #[test]
    fn a_short_command_is_a_row_of_the_minimum_width_scaled_by_dpi() {
        let short =
            Row::new("Sair", &style(96), Box::new(Command::new("Sair", Some(icons::POWER), ICONED_LABEL_LEFT)), None);
        let zoomed = Row::new("Sair", &style(144), Box::new(Command::new("Sair", None, ICONED_LABEL_LEFT)), None);

        assert_eq!(short.size(), Size { width: 200, height: 32 });
        assert_eq!(zoomed.size(), Size { width: 300, height: 48 });
    }

    #[test]
    fn a_long_command_fits_its_label_its_shortcut_and_the_gap_between() {
        let style = style(96);
        let text = "Copiar o texto da captura inteira\tCtrl+Shift+C";
        let row = Row::new(text, &style, Box::new(Command::new(text, None, ICONED_LABEL_LEFT)), None);
        let label = style.text_width("Copiar o texto da captura inteira", LABEL_TEXT);
        let shortcut = style.text_width("Ctrl+Shift+C", SHORTCUT_TEXT);

        assert_eq!(row.size().width, ICONED_LABEL_LEFT + label + ASIDE_GAP + shortcut + RIGHT_PADDING);
    }

    #[test]
    fn a_selected_row_lights_a_band_inset_from_both_sides() {
        let row = Row::new("Sair", &style(96), Box::new(Command::new("Sair", None, PLAIN_LABEL_LEFT)), None);
        let lit = row.painted(ROW, ODS_SELECTED, None).unwrap();
        let idle = row.painted(ROW, ODS_FLAGS(0), None).unwrap();

        assert_eq!(at(&lit, 1, 16), pixel(DARK.background));
        assert_eq!(at(&lit, 10, 16), pixel(DARK.hover));
        assert_eq!(at(&lit, ROW.width - 10, 16), pixel(DARK.hover));
        assert_eq!(at(&idle, 10, 16), pixel(DARK.background));
    }

    #[test]
    fn a_row_of_steps_lights_only_the_third_under_the_pointer_and_the_middle_one_from_the_keyboard() {
        let stepper = Stepper { label: "Ajustar".into(), commands: [1, 2, 3] };
        let row = Row::new("Ajustar", &style(96), Box::new(stepper), None);
        let on_the_right = row.painted(ROW, ODS_SELECTED, Some(Point { x: ROW.width - 20, y: 16 })).unwrap();
        let from_the_keyboard = row.painted(ROW, ODS_SELECTED, None).unwrap();
        let [left, middle, right] = [10, ROW.width / 2, ROW.width - 10];
        let [idle, lit] = [pixel(DARK.background), pixel(DARK.hover)];
        let thirds = Rect::sized(Point::default(), Size { width: 300, height: 32 });

        assert_eq!([left, middle, right].map(|x| at(&on_the_right, x, 6)), [idle, idle, lit]);
        assert_eq!([left, middle, right].map(|x| at(&from_the_keyboard, x, 6)), [idle, lit, idle]);
        assert_eq!([0, 150, 299].map(|x| step_at(thirds, x)), [0, 1, 2]);
    }

    #[test]
    fn a_disabled_row_never_lights_and_writes_in_the_muted_color() {
        let row = Row::new("Versão", &style(96), Box::new(Command::new("Versão", None, PLAIN_LABEL_LEFT)), None);
        let note = row.painted(ROW, ODS_FLAGS(ODS_SELECTED.0 | ODS_DISABLED.0), None).unwrap();
        let brightest = note.pixels().iter().map(|pixel| pixel & BLUE).max().unwrap();

        assert_eq!(at(&note, 10, 16), pixel(DARK.background));
        assert!(brightest <= DARK.muted.blue as u32);
    }

    #[test]
    fn an_opener_draws_its_arrow_at_the_right_edge() {
        let label = Label {
            text: "Capturas recentes".into(),
            icon: None,
            left: PLAIN_LABEL_LEFT,
        };

        let row = Row::new("Capturas recentes", &style(96), Box::new(Opener { label }), None);
        let frame = row.painted(ROW, ODS_FLAGS(0), None).unwrap();
        let arrow = (ROW.width - RIGHT_PADDING - ICON_SIDE)..(ROW.width - RIGHT_PADDING);
        let mut inked = arrow.flat_map(|x| (0..ROW.height).map(move |y| (x, y)));

        assert!(inked.any(|(x, y)| at(&frame, x, y) != pixel(DARK.background)));
    }

    #[test]
    fn a_divider_is_a_thin_line_across_the_middle_of_its_row() {
        let row = Row::new("", &style(96), Box::new(Divider), None);
        let size = row.size();
        let frame = row.painted(size, ODS_FLAGS(0), None).unwrap();

        assert_eq!(size.height, DIVIDER_HEIGHT);
        assert_eq!(at(&frame, 0, 3), pixel(DARK.background));
        assert_ne!(at(&frame, 0, 4), pixel(DARK.background));
        assert_eq!(at(&frame, size.width - 1, 5), pixel(DARK.background));
    }

    #[test]
    fn only_menu_items_made_here_are_measured_or_drawn() {
        let row = Row::new("Sair", &style(96), Box::new(Divider), None);
        let stranger = [0u64; 4];
        let address = |data: &[u64; 4]| ptr::from_ref(data) as usize;

        assert!(row_of(ODT_MENU, ptr::from_ref::<Row>(&row) as usize).is_some());
        assert!(row_of(DRAWITEMSTRUCT_CTL_TYPE(4), ptr::from_ref::<Row>(&row) as usize).is_none());
        assert!(row_of(ODT_MENU, 0).is_none());
        assert!(row_of(ODT_MENU, address(&stranger)).is_none());
    }

    #[test]
    fn a_filled_menu_owner_draws_every_item_with_a_divider_between_groups() {
        let menu = Menu::new(HWND::default(), dark(96)).unwrap();
        let first = [Entry::command(1, "Capturar tela\tPrtSc", icons::VIEWFINDER), note("Versão 0.8.0")];
        let second = [Entry::command(2, "Sair", icons::POWER)];
        menu.fill(&[&first, &[], &second]).unwrap();

        let kinds: Vec<MENU_ITEM_TYPE> = items_of(menu.handle).iter().map(|item| item.fType).collect();

        assert_eq!(kinds, [MFT_OWNERDRAW, MFT_OWNERDRAW, MFT_OWNERDRAW | MFT_SEPARATOR, MFT_OWNERDRAW]);
        assert_eq!(menu.rows.borrow().len(), 4);
    }

    fn note(label: &str) -> Entry {
        Entry::Note { id: NO_COMMAND, label: label.into(), icon: None }
    }

    #[test]
    fn changing_an_entry_swaps_what_it_shows_and_keeps_its_number_and_its_light() {
        const ASKED: i32 = 6;
        let menu = Menu::new(HWND::default(), dark(96)).unwrap();
        let asking = Entry::Staying { id: ASKED, label: "Procurar".into(), icon: icons::REFRESH };
        let waiting = Entry::Note {
            id: ASKED,
            label: "Procurando…".into(),
            icon: Some(icons::REFRESH),
        };
        menu.fill(&[&[note("Versão 0.8.0"), asking]]).unwrap();
        let before = items_of(menu.handle);
        let lit = MENUITEMINFOW { fMask: MIIM_STATE, fState: MFS_HILITE, ..before[1] };
        unsafe { SetMenuItemInfoW(menu.handle, 1, true, &lit).unwrap() };

        assert!(menu.change(&waiting));

        let after = items_of(menu.handle);
        let staying = |item: &MENUITEMINFOW| row_of(ODT_MENU, item.dwItemData).unwrap().staying.is_some();

        assert_eq!([after.len(), after[1].wID as usize], [2, ASKED as usize]);
        assert_eq!(after[1].fState, MENU_ITEM_STATE(MFS_DISABLED.0 | MFS_HILITE.0));
        assert_eq!([&before[1], &after[1]].map(staying), [true, false]);
        assert!(!menu.change(&Entry::command(ASKED + 1, "Sair", icons::POWER)));
    }
}
