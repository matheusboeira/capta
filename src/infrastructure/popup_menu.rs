use std::{iter, pin::Pin, ptr, rc::Rc};

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{BitBlt, CreateSolidBrush, DeleteObject, ExcludeClipRect, HBRUSH, SRCCOPY},
        System::Threading::GetCurrentThreadId,
        UI::{
            Accessibility::{MSAA_MENU_SIG, MSAAMENUINFO},
            Controls::{
                DRAWITEMSTRUCT, DRAWITEMSTRUCT_CTL_TYPE, MEASUREITEMSTRUCT, ODS_DISABLED, ODS_FLAGS, ODS_SELECTED,
                ODT_MENU,
            },
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{
                CreatePopupMenu, DestroyMenu, EnumThreadWindows, GetClassNameW, GetCursorPos, GetMenuItemCount, HMENU,
                InsertMenuItemW, MENU_ITEM_STATE, MENU_ITEM_TYPE, MENUINFO, MENUITEMINFOW, MFS_DISABLED, MFS_ENABLED,
                MFT_OWNERDRAW, MFT_SEPARATOR, MIIM_DATA, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_SUBMENU, MIM_BACKGROUND,
                PostMessageW, SetForegroundWindow, SetMenuInfo, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
                WM_NULL,
            },
        },
    },
    core::{Error, PWSTR, Result},
};

use super::{
    chrome_canvas::{ChromeCanvas, Tint},
    fonts::{CHROME_FACE, Fonts},
    frame::Frame,
    gdi::{colorref, from_win_rect},
    icons::{self, Icon},
    screen_areas::collect_window,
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

const FIRST_COMMAND: i32 = 1;
const NO_COMMAND: u32 = 0;
const HANDLED: Option<LRESULT> = Some(LRESULT(1));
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
const HOVER_INSET: i32 = 2;
const HOVER_RADIUS: f32 = 6.0;
const MINIMUM_WIDTH: i32 = 200;
const MENU_CLASS: &str = "#32768";
const CLASS_NAME_ROOM: usize = 16;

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
    edge: Color { red: 0x41, green: 0x41, blue: 0x41 },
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
    edge: Color { red: 0xDB, green: 0xDB, blue: 0xDB },
};

const PALETTES: [MenuPalette; 2] = [DARK, LIGHT];

pub enum Entry {
    Command { id: i32, label: String, icon: Option<Icon> },
    Note(String),
    Submenu { label: String, icon: Icon, entries: Vec<Entry> },
}

impl Entry {
    pub fn command(id: i32, label: &str, icon: Icon) -> Entry {
        Entry::Command { id, label: label.into(), icon: Some(icon) }
    }

    fn has_icon(&self) -> bool {
        matches!(self, Entry::Command { icon: Some(_), .. } | Entry::Submenu { .. })
    }
}

struct Item<'a> {
    name: &'a str,
    id: u32,
    state: MENU_ITEM_STATE,
    submenu: Option<HMENU>,
    kind: MENU_ITEM_TYPE,
}

impl Item<'_> {
    fn enabled(name: &str, id: u32) -> Item<'_> {
        Item {
            name,
            id,
            state: MFS_ENABLED,
            submenu: None,
            kind: MFT_OWNERDRAW,
        }
    }

    fn opening(name: &str, submenu: HMENU) -> Item<'_> {
        Item {
            name,
            id: NO_COMMAND,
            state: MFS_ENABLED,
            submenu: Some(submenu),
            kind: MFT_OWNERDRAW,
        }
    }

    fn disabled(name: &str) -> Item<'_> {
        Item {
            name,
            id: NO_COMMAND,
            state: MFS_DISABLED,
            submenu: None,
            kind: MFT_OWNERDRAW,
        }
    }

    fn divider() -> Item<'static> {
        Item {
            name: "",
            id: NO_COMMAND,
            state: MFS_ENABLED,
            submenu: None,
            kind: MFT_OWNERDRAW | MFT_SEPARATOR,
        }
    }
}

struct Style {
    palette: &'static MenuPalette,
    scale: Scale,
    fonts: Fonts,
}

impl Style {
    fn for_dpi(dpi: u32) -> Result<Style> {
        let palette = &PALETTES[system_theme() as usize];

        Ok(Style {
            palette,
            scale: Scale::from_dpi(dpi as i32),
            fonts: Fonts::new(CHROME_FACE)?,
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

trait Piece {
    fn width(&self, style: &Style) -> i32;
    fn height(&self) -> i32;
    fn paint(&self, frame: &mut Frame, style: &Style, ink: Color);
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
}

impl Row {
    fn new(name: &str, style: &Rc<Style>, piece: Box<dyn Piece>) -> Pin<Box<Row>> {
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
        })
    }

    fn size(&self) -> Size {
        let scale = self.style.scale;

        Size {
            width: self.piece.width(&self.style).max(scale.px(MINIMUM_WIDTH)),
            height: scale.px(self.piece.height()),
        }
    }

    fn painted(&self, size: Size, state: ODS_FLAGS) -> Result<Frame> {
        let (palette, scale) = (self.style.palette, self.style.scale);
        let is_disabled = has(state, ODS_DISABLED);
        let mut frame = Frame::blank(size)?;
        let whole = frame.bounds();
        let mut canvas = ChromeCanvas::new(&mut frame, Point::default());
        canvas.fill_rounded(whole, 0.0, Tint::opaque(palette.background));

        if has(state, ODS_SELECTED) && !is_disabled {
            let band = Rect {
                left: whole.left + scale.px(HOVER_INSET),
                right: whole.right - scale.px(HOVER_INSET),
                ..whole
            };

            canvas.fill_rounded(band, scale.exact_px(HOVER_RADIUS), Tint::opaque(palette.hover));
        }

        let ink = if is_disabled { palette.muted } else { palette.text };
        self.piece.paint(&mut frame, &self.style, ink);

        Ok(frame)
    }
}

struct Menu {
    handle: HMENU,
    background: HBRUSH,
    style: Rc<Style>,
    rows: Vec<Pin<Box<Row>>>,
}

pub fn show(window: HWND, groups: &[&[Entry]]) -> Result<i32> {
    let mut menu = Menu::new(Style::for_dpi(unsafe { GetDpiForWindow(window) })?)?;
    menu.fill(groups)?;

    Ok(track(window, menu.handle))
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

    if let Ok(frame) = row.painted(area.size(), drawn.itemState) {
        let _ = unsafe { BitBlt(drawn.hDC, left, top, area.width(), area.height(), Some(frame.dc()), 0, 0, SRCCOPY) };
    }

    unsafe { ExcludeClipRect(drawn.hDC, left, top, right, bottom) };

    HANDLED
}

pub fn frame_open_menus() -> Option<LRESULT> {
    let palette = &PALETTES[system_theme() as usize];
    let mut windows: Vec<HWND> = Vec::new();
    let list = LPARAM((&raw mut windows) as isize);
    let _ = unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(collect_window), list) };
    windows.into_iter().for_each(|window| frame_menu(window, palette));

    None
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
    let mut name = [0u16; CLASS_NAME_ROOM];
    let length = unsafe { GetClassNameW(window, &mut name) } as usize;

    String::from_utf16_lossy(&name[..length]) == MENU_CLASS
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
    fn new(style: Style) -> Result<Menu> {
        let background = unsafe { CreateSolidBrush(colorref(style.palette.background)) };

        if background.is_invalid() {
            return Err(Error::from_thread());
        }

        let handle = popup(background).inspect_err(|_| {
            let _ = unsafe { DeleteObject(background.into()) };
        })?;

        Ok(Menu { handle, background, style: Rc::new(style), rows: Vec::new() })
    }

    fn fill(&mut self, groups: &[&[Entry]]) -> Result<()> {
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

    fn append_all(&mut self, menu: HMENU, entries: &[Entry], left: i32) -> Result<()> {
        entries.iter().try_for_each(|entry| self.append(menu, entry, left))
    }

    fn append(&mut self, menu: HMENU, entry: &Entry, left: i32) -> Result<()> {
        match entry {
            Entry::Command { id, label, icon } => {
                self.insert(menu, Item::enabled(label, *id as u32), Box::new(Command::new(label, *icon, left)))
            }
            Entry::Note(label) => self.insert(menu, Item::disabled(label), Box::new(Command::new(label, None, left))),
            Entry::Submenu { label, icon, entries } => {
                let opener = Opener {
                    label: Label { text: label.clone(), icon: Some(*icon), left },
                };

                self.append_submenu(menu, label, entries, opener)
            }
        }
    }

    fn append_submenu(&mut self, menu: HMENU, label: &str, entries: &[Entry], opener: Opener) -> Result<()> {
        let submenu = popup(self.background)?;
        let filled = self.append_all(submenu, entries, label_left(entries.iter()));
        let appended = filled.and_then(|_| self.insert(menu, Item::opening(label, submenu), Box::new(opener)));

        appended.inspect_err(|_| {
            let _ = unsafe { DestroyMenu(submenu) };
        })
    }

    fn insert(&mut self, menu: HMENU, item: Item, piece: Box<dyn Piece>) -> Result<()> {
        let row = Row::new(item.name, &self.style, piece);

        let info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_ID | MIIM_STATE | MIIM_SUBMENU | MIIM_FTYPE | MIIM_DATA,
            fType: item.kind,
            fState: item.state,
            wID: item.id,
            hSubMenu: item.submenu.unwrap_or_default(),
            dwItemData: ptr::from_ref::<Row>(&row) as usize,
            ..Default::default()
        };

        self.rows.push(row);
        let end = unsafe { GetMenuItemCount(Some(menu)) } as u32;

        unsafe { InsertMenuItemW(menu, end, true, &info) }
    }
}

impl Drop for Menu {
    fn drop(&mut self) {
        let _ = unsafe { DestroyMenu(self.handle) };
        let _ = unsafe { DeleteObject(self.background.into()) };
    }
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

fn frame_menu(window: HWND, palette: &MenuPalette) {
    if !is_menu(window) {
        return;
    }

    round_corners(window);
    color_border(window, colorref(palette.edge));
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::GetMenuItemInfoW;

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
        let short = Row::new("Sair", &style(96), Box::new(Command::new("Sair", Some(icons::POWER), ICONED_LABEL_LEFT)));
        let zoomed = Row::new("Sair", &style(144), Box::new(Command::new("Sair", None, ICONED_LABEL_LEFT)));

        assert_eq!(short.size(), Size { width: 200, height: 32 });
        assert_eq!(zoomed.size(), Size { width: 300, height: 48 });
    }

    #[test]
    fn a_long_command_fits_its_label_its_shortcut_and_the_gap_between() {
        let style = style(96);
        let text = "Copiar o texto da captura inteira\tCtrl+Shift+C";
        let row = Row::new(text, &style, Box::new(Command::new(text, None, ICONED_LABEL_LEFT)));
        let label = style.text_width("Copiar o texto da captura inteira", LABEL_TEXT);
        let shortcut = style.text_width("Ctrl+Shift+C", SHORTCUT_TEXT);

        assert_eq!(row.size().width, ICONED_LABEL_LEFT + label + ASIDE_GAP + shortcut + RIGHT_PADDING);
    }

    #[test]
    fn a_selected_row_lights_a_band_inset_from_both_sides() {
        let row = Row::new("Sair", &style(96), Box::new(Command::new("Sair", None, PLAIN_LABEL_LEFT)));
        let lit = row.painted(ROW, ODS_SELECTED).unwrap();
        let idle = row.painted(ROW, ODS_FLAGS(0)).unwrap();

        assert_eq!(at(&lit, 1, 16), pixel(DARK.background));
        assert_eq!(at(&lit, 10, 16), pixel(DARK.hover));
        assert_eq!(at(&lit, ROW.width - 10, 16), pixel(DARK.hover));
        assert_eq!(at(&idle, 10, 16), pixel(DARK.background));
    }

    #[test]
    fn a_disabled_row_never_lights_and_writes_in_the_muted_color() {
        let row = Row::new("Versão", &style(96), Box::new(Command::new("Versão", None, PLAIN_LABEL_LEFT)));
        let note = row.painted(ROW, ODS_FLAGS(ODS_SELECTED.0 | ODS_DISABLED.0)).unwrap();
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

        let row = Row::new("Capturas recentes", &style(96), Box::new(Opener { label }));
        let frame = row.painted(ROW, ODS_FLAGS(0)).unwrap();
        let arrow = (ROW.width - RIGHT_PADDING - ICON_SIDE)..(ROW.width - RIGHT_PADDING);
        let mut inked = arrow.flat_map(|x| (0..ROW.height).map(move |y| (x, y)));

        assert!(inked.any(|(x, y)| at(&frame, x, y) != pixel(DARK.background)));
    }

    #[test]
    fn a_divider_is_a_thin_line_across_the_middle_of_its_row() {
        let row = Row::new("", &style(96), Box::new(Divider));
        let size = row.size();
        let frame = row.painted(size, ODS_FLAGS(0)).unwrap();

        assert_eq!(size.height, DIVIDER_HEIGHT);
        assert_eq!(at(&frame, 0, 3), pixel(DARK.background));
        assert_ne!(at(&frame, 0, 4), pixel(DARK.background));
        assert_eq!(at(&frame, size.width - 1, 5), pixel(DARK.background));
    }

    #[test]
    fn only_menu_items_made_here_are_measured_or_drawn() {
        let row = Row::new("Sair", &style(96), Box::new(Divider));
        let stranger = [0u64; 4];
        let address = |data: &[u64; 4]| ptr::from_ref(data) as usize;

        assert!(row_of(ODT_MENU, ptr::from_ref::<Row>(&row) as usize).is_some());
        assert!(row_of(DRAWITEMSTRUCT_CTL_TYPE(4), ptr::from_ref::<Row>(&row) as usize).is_none());
        assert!(row_of(ODT_MENU, 0).is_none());
        assert!(row_of(ODT_MENU, address(&stranger)).is_none());
    }

    #[test]
    fn a_filled_menu_owner_draws_every_item_with_a_divider_between_groups() {
        let mut menu = Menu::new(dark(96)).unwrap();
        let first = [Entry::command(1, "Capturar tela\tPrtSc", icons::VIEWFINDER), Entry::Note("Versão 0.8.0".into())];
        let second = [Entry::command(2, "Sair", icons::POWER)];
        menu.fill(&[&first, &[], &second]).unwrap();

        let kinds: Vec<MENU_ITEM_TYPE> = (0..unsafe { GetMenuItemCount(Some(menu.handle)) } as u32)
            .map(|index| {
                let mut info = MENUITEMINFOW {
                    cbSize: size_of::<MENUITEMINFOW>() as u32,
                    fMask: MIIM_FTYPE,
                    ..Default::default()
                };

                unsafe { GetMenuItemInfoW(menu.handle, index, true, &mut info).unwrap() };

                info.fType
            })
            .collect();

        assert_eq!(kinds, [MFT_OWNERDRAW, MFT_OWNERDRAW, MFT_OWNERDRAW | MFT_SEPARATOR, MFT_OWNERDRAW]);
        assert_eq!(menu.rows.len(), 4);
    }
}
