use std::{cell::RefCell, rc::Rc};

use windows::{
    Win32::{
        Foundation::{COLORREF, RECT},
        Graphics::Gdi::{
            DC_BRUSH, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DrawFocusRect, FrameRect, GetClipBox,
            GetStockObject, HBRUSH, HDC, HFONT, RestoreDC, SaveDC, SetBkMode, SetDCBrushColor, SetTextColor,
            SetViewportOrgEx, TRANSPARENT,
        },
    },
    core::Result,
};

use crate::{
    application::{
        chrome::{Chrome, Label, Loupe, MenuChrome, SizePreview, StylePreview, ToolbarItem},
        pin::{PinChrome, TitleBar},
        scroll_panel::ScrollPanel,
        scrolling::Phase,
    },
    domain::{
        geometry::{Point, Rect, Scale, Size},
        settings::ColorFormat,
        shapes::{Color, PALETTE, Stroke, Tool},
        toolbar::{Button, Menu},
    },
    infrastructure::{
        chrome_canvas::{CIRCLE, ChromeCanvas, Tint},
        fonts::Fonts,
        frame::Frame,
        gdi::{colorref, draw_text, from_win_rect, win_rect, with_selected},
        icons::{self, Icon},
        theme::Theme,
    },
};

const ACCENT: Color = Color { red: 0x3B, green: 0x82, blue: 0xF6 };
const PANEL: Color = Color { red: 0x1F, green: 0x1F, blue: 0x1F };
const WHITE: Color = Color { red: 0xFF, green: 0xFF, blue: 0xFF };
const BLACK: Color = Color { red: 0x00, green: 0x00, blue: 0x00 };
const PRIMARY_HOVER: Color = Color { red: 0x5B, green: 0x95, blue: 0xF7 };
const CHOSEN: Tint = Tint { color: ACCENT, opacity: 0x3D };
const CHOSEN_HOVER: Tint = Tint { color: ACCENT, opacity: 0x5A };
const SIZE_DOTS: [f32; 3] = [4.0, 7.0, 10.0];
const STYLE_DOTS: [f32; 3] = [6.0, 9.0, 12.0];
const SIZE_LETTERS: [i32; 3] = [9, 12, 15];
const SIZE_LETTER: &str = "A";
const EDGE: Tint = Tint { color: WHITE, opacity: 0x1F };
const HOVERED_OUTLINE: Tint = Tint { color: ACCENT, opacity: 0x99 };
const PANEL_RADIUS: f32 = 10.0;
const BUTTON_RADIUS: f32 = 6.0;
const ICON_FILL_RADIUS: f32 = 5.0;
const ICON_FILL_INSET: i32 = 2;
const SEGMENT_GAP: i32 = 1;
const LABEL_RADIUS: f32 = 6.0;
const HAIRLINE: f32 = 1.0;
const RING_WIDTH: f32 = 1.5;
const HANDLE_EDGE: f32 = 1.5;
const GRIP_DOT: i32 = 8;
const GRIP_PILL_LENGTH: i32 = 16;
const GRIP_PILL_THICKNESS: i32 = 6;
const GRIP_EDGE: i32 = 1;
const GRIP_SHADOW: Tint = Tint { color: BLACK, opacity: 0x66 };
const SELECTION_SHADOW: Tint = Tint { color: BLACK, opacity: 0x99 };
const SELECTION_LINE_PIXELS: i32 = 1;
const SELECTION_SHADOW_PIXELS: i32 = 1;
const DETECTED_DASH: f32 = 4.0;
const OUTLINE_RADIUS: f32 = 4.0;
const PICKED_OUTLINE_WIDTH: f32 = 2.0;
const HOVERED_OUTLINE_WIDTH: f32 = 1.0;
const ICON_SIZE: i32 = 18;
const SWATCH_SIZE: f32 = 14.0;
const RING_SIZE: f32 = 20.0;
const DIVIDER_INSET: i32 = 6;
const DIVIDER_WIDTH: i32 = 1;
const PICKED_CELL_RING: i32 = 1;
const PIN_EDGE: Color = Color { red: 0x4A, green: 0x4A, blue: 0x4A };
const PIN_BORDERS: [Color; 2] = [PIN_EDGE, ACCENT];
const PICTURE_EDGE: Color = Color { red: 0x35, green: 0x35, blue: 0x35 };
const PICTURE_EDGE_WIDTH: i32 = 1;
const CLOSE_HOVER: Color = Color { red: 0xC4, green: 0x2B, blue: 0x1C };
const CLOSE_BACKGROUNDS: [Color; 2] = [PANEL, CLOSE_HOVER];
const CAPTION_HOVER: Color = Color { red: 0x33, green: 0x33, blue: 0x33 };
const EDIT_BACKGROUNDS: [[Tint; 2]; 2] = [[Tint::opaque(PANEL), Tint::opaque(CAPTION_HOVER)], [CHOSEN, CHOSEN_HOVER]];
const LIT_PENCIL: Color = Color { red: 0x93, green: 0xC5, blue: 0xFD };
const PENCIL_COLORS: [Color; 2] = [WHITE, LIT_PENCIL];
const EDIT_ICON_SIZE: i32 = 16;
const TITLE_ICON: Color = Color { red: 0x60, green: 0xA5, blue: 0xFA };
const PIN_KIND_ICONS: [Icon; 2] = [icons::PIN, icons::SCROLL];
const SCROLL_BAR: Tint = Tint { color: PANEL, opacity: 0xB0 };
const LIGHT_EDGE: Tint = Tint { color: WHITE, opacity: 0x80 };
const LIGHT_EDGE_WIDTH: i32 = 1;
const CLOSE_ICON_SIZE: i32 = 20;
const ROLLING: Color = Color { red: 0xEF, green: 0x44, blue: 0x44 };
const ROLLING_TEXT: Color = Color { red: 0xFC, green: 0xA5, blue: 0xA5 };
const BY_HAND: Color = Color { red: 0xFB, green: 0xBF, blue: 0x24 };
const HINT: Color = Color { red: 0xA3, green: 0xA3, blue: 0xA3 };
const SCROLL_RINGS: [Color; 3] = [ACCENT, ROLLING, ROLLING];
const OPAQUE: u8 = 0xFF;
const DOT_RADIUS: f32 = 5.0;

struct PieceStyle {
    fill: Tint,
    radius: f32,
    text: Color,
}

const CLEAR: Tint = Tint { color: PANEL, opacity: 0 };

const PIECE_STYLES: [PieceStyle; 8] = [
    PieceStyle {
        fill: Tint { color: ACCENT, opacity: OPAQUE },
        radius: BUTTON_RADIUS,
        text: WHITE,
    },
    PieceStyle { fill: EDGE, radius: BUTTON_RADIUS, text: WHITE },
    PieceStyle { fill: CLEAR, radius: 0.0, text: HINT },
    PieceStyle { fill: CLEAR, radius: 0.0, text: ROLLING_TEXT },
    PieceStyle { fill: CLEAR, radius: 0.0, text: BY_HAND },
    PieceStyle { fill: CLEAR, radius: 0.0, text: WHITE },
    PieceStyle {
        fill: Tint { color: ROLLING, opacity: OPAQUE },
        radius: DOT_RADIUS,
        text: WHITE,
    },
    PieceStyle {
        fill: Tint { color: BY_HAND, opacity: OPAQUE },
        radius: DOT_RADIUS,
        text: WHITE,
    },
];

struct ToolbarPalette {
    panel: Color,
    edge: Tint,
    divider: Tint,
    hover: Tint,
    icon: Color,
    chosen_icon: Color,
    disabled: Color,
    swatch_edge: Tint,
}

const DARK_TOOLBAR: ToolbarPalette = ToolbarPalette {
    panel: PANEL,
    edge: EDGE,
    divider: Tint { color: WHITE, opacity: 0x24 },
    hover: Tint { color: WHITE, opacity: 0x24 },
    icon: WHITE,
    chosen_icon: Color { red: 0x93, green: 0xC5, blue: 0xFD },
    disabled: Color { red: 0x6B, green: 0x6B, blue: 0x6B },
    swatch_edge: Tint { color: WHITE, opacity: 0x4D },
};

const LIGHT_TOOLBAR: ToolbarPalette = ToolbarPalette {
    panel: Color { red: 0xF9, green: 0xF9, blue: 0xF9 },
    edge: Tint { color: BLACK, opacity: 0x24 },
    divider: Tint { color: BLACK, opacity: 0x1A },
    hover: Tint { color: BLACK, opacity: 0x0F },
    icon: Color { red: 0x1A, green: 0x1A, blue: 0x1A },
    chosen_icon: Color { red: 0x1D, green: 0x4E, blue: 0xD8 },
    disabled: Color { red: 0xA0, green: 0xA0, blue: 0xA0 },
    swatch_edge: Tint { color: BLACK, opacity: 0x33 },
};

const TOOLBARS: [ToolbarPalette; 2] = [DARK_TOOLBAR, LIGHT_TOOLBAR];

pub struct ChromePainter {
    fonts: Rc<Fonts>,
    scale: Scale,
    toolbar: &'static ToolbarPalette,
    drawn_toolbar: RefCell<Option<DrawnToolbar>>,
    color_format: ColorFormat,
}

struct DrawnToolbar {
    look: ToolbarLook,
    picture: Frame,
}

#[derive(PartialEq)]
struct ToolbarLook {
    size: Size,
    items: Vec<ToolbarItem>,
    size_preview: SizePreview,
    style: StylePreview,
}

impl ToolbarLook {
    fn of(chrome: &Chrome, panel: Rect) -> ToolbarLook {
        let to_panel = Point { x: -panel.left, y: -panel.top };
        let placed = |item: &ToolbarItem| ToolbarItem { area: item.area.translated(to_panel), ..*item };

        ToolbarLook {
            size: panel.size(),
            items: chrome.toolbar.iter().map(placed).collect(),
            size_preview: chrome.size_preview,
            style: chrome.style,
        }
    }
}

impl ChromePainter {
    pub fn new(fonts: Rc<Fonts>, scale: Scale, theme: Theme) -> ChromePainter {
        ChromePainter {
            fonts,
            scale,
            toolbar: &TOOLBARS[theme as usize],
            drawn_toolbar: RefCell::new(None),
            color_format: ColorFormat::default(),
        }
    }

    pub fn writing_colors_as(self, color_format: ColorFormat) -> ChromePainter {
        ChromePainter { color_format, ..self }
    }

    pub fn paint(&self, scene: &mut Frame, origin: Point, chrome: &Chrome) {
        let dc = scene.dc();
        with_viewport(dc, origin, || self.paint_parts(dc, &mut ChromeCanvas::new(scene, origin), chrome));
    }

    pub fn paint_loupe(&self, scene: &mut Frame, origin: Point, loupe: &Loupe, screen: &Frame) {
        let radius = self.scale.exact_px(LABEL_RADIUS);
        let mut canvas = ChromeCanvas::new(scene, origin);
        canvas.fill_rounded(loupe.panel, radius, Tint::opaque(PANEL));
        canvas.outline_rounded(loupe.panel, radius, EDGE, self.scale.exact_px(HAIRLINE));
        scene.magnify(screen, loupe.source, loupe.view, origin);
        let color = screen.pixel(loupe.pixel).map(|pixel| self.color_format.write(Color::from_bgra(pixel)));
        let font = self.fonts.font(loupe.text_height);
        let dc = scene.dc();

        with_viewport(dc, origin, || {
            outline(dc, loupe.picked_cell.inflated(PICKED_CELL_RING), colorref(PANEL));
            outline(dc, loupe.picked_cell, colorref(WHITE));
            write_centered(dc, &loupe.position, loupe.lines[0], font, colorref(WHITE));
            write_centered(dc, &color.unwrap_or_default(), loupe.lines[1], font, colorref(WHITE));
        });
    }

    pub fn paint_scroll_bar(&self, scene: &mut Frame, origin: Point, bar: Rect) {
        let mut canvas = ChromeCanvas::new(scene, origin);
        fill_with_light_edge(&mut canvas, bar, bar.width().min(bar.height()) as f32 / 2.0, SCROLL_BAR);
    }

    pub fn paint_pin(&self, scene: &mut Frame, chrome: &PinChrome) {
        let dc = scene.dc();
        let mut canvas = ChromeCanvas::new(scene, Point::default());

        with_viewport(dc, Point::default(), || {
            for band in chrome.border.around_hole(chrome.picture) {
                canvas.fill_rounded(band, 0.0, Tint::opaque(PANEL));
            }

            outline(dc, chrome.picture.inflated(PICTURE_EDGE_WIDTH), colorref(PICTURE_EDGE));
            outline(dc, chrome.border, pin_border(chrome.is_hovered));

            if let Some(bar) = chrome.scroll_bar {
                fill_with_light_edge(&mut canvas, bar, bar.width() as f32 / 2.0, SCROLL_BAR);
            }

            self.paint_title_bar(dc, &mut canvas, &chrome.title_bar);
        });
    }

    pub fn paint_editing_bar(&self, scene: &mut Frame, origin: Point, bar: &TitleBar) {
        let dc = scene.dc();
        let mut canvas = ChromeCanvas::new(scene, origin);

        with_viewport(dc, origin, || self.paint_title_bar(dc, &mut canvas, bar));
    }

    fn paint_title_bar(&self, dc: HDC, canvas: &mut ChromeCanvas, bar: &TitleBar) {
        canvas.fill_rounded(bar.area, 0.0, Tint::opaque(PANEL));
        canvas.icon(PIN_KIND_ICONS[bar.kind.index()], bar.icon, Tint::opaque(TITLE_ICON));
        self.paint_caption_buttons(canvas, bar);
        let labels = [(&bar.title, WHITE), (&bar.info, HINT)];
        let shown = labels.into_iter().filter_map(|(label, color)| label.as_ref().map(|label| (label, color)));

        for (label, color) in shown {
            write_left(dc, &label.text, label.area, self.fonts.font(label.text_height), colorref(color));
        }
    }

    fn paint_caption_buttons(&self, canvas: &mut ChromeCanvas, bar: &TitleBar) {
        let line_width = self.scale.exact_px(HAIRLINE);

        if let Some(edit_button) = bar.edit_button {
            let edit_background = EDIT_BACKGROUNDS[usize::from(bar.is_editing)][usize::from(bar.is_edit_hovered)];
            canvas.fill_rounded(edit_button, 0.0, edit_background);
            let pencil = centered_square(edit_button, self.scale.px(EDIT_ICON_SIZE));
            let pencil_color = PENCIL_COLORS[usize::from(bar.is_editing)];
            canvas.icon_lined(icons::PEN, pencil, Tint::opaque(pencil_color), line_width);
        }

        let close_background = CLOSE_BACKGROUNDS[usize::from(bar.is_close_hovered)];
        canvas.fill_rounded(bar.close_button, 0.0, Tint::opaque(close_background));
        let cross = centered_square(bar.close_button, self.scale.px(CLOSE_ICON_SIZE));
        canvas.icon_lined(icons::CLOSE, cross, Tint::opaque(WHITE), line_width);
    }

    pub fn paint_scroll_panel(&self, scene: &mut Frame, panel: &ScrollPanel) {
        let dc = scene.dc();
        let font = self.fonts.font(panel.text_height);
        let mut canvas = ChromeCanvas::new(scene, Point::default());
        canvas.fill_rounded(Rect::sized(Point::default(), panel.size), 0.0, Tint::opaque(PANEL));

        with_viewport(dc, Point::default(), || {
            for piece in &panel.pieces {
                let style = &PIECE_STYLES[piece.look as usize];
                canvas.fill_rounded(piece.area, self.scale.exact_px(style.radius), style.fill);
                write_centered(dc, &piece.text, piece.area, font, colorref(style.text));
            }
        });
    }

    fn paint_parts(&self, dc: HDC, canvas: &mut ChromeCanvas, chrome: &Chrome) {
        self.paint_outlines(canvas, chrome);

        if let Some(selection) = chrome.outlined {
            self.paint_selection_line(canvas, selection);
        }

        if let Some(selection) = chrome.grips {
            self.paint_grips(canvas, selection);
        }

        if let Some(label) = &chrome.label {
            self.paint_label(dc, canvas, label);
        }

        self.paint_toolbar(canvas, chrome);

        if let Some(menu) = &chrome.menu {
            self.paint_menu(dc, canvas, menu, chrome);
        }

        if let Some(tip) = &chrome.tip {
            self.paint_label(dc, canvas, tip);
        }

        if let Some(area) = chrome.editing_box {
            let _ = unsafe { DrawFocusRect(dc, &win_rect(area)) };
        }
    }

    fn paint_outlines(&self, canvas: &mut ChromeCanvas, chrome: &Chrome) {
        let radius = self.scale.exact_px(OUTLINE_RADIUS);

        if let Some(area) = chrome.window_outline {
            self.paint_detected_line(canvas, area);
        }

        if let Some(area) = chrome.hovered_outline {
            canvas.outline_rounded(area, radius, HOVERED_OUTLINE, self.scale.exact_px(HOVERED_OUTLINE_WIDTH));
        }

        if let Some(area) = chrome.picked_outline {
            canvas.outline_rounded(area, radius, Tint::opaque(ACCENT), self.scale.exact_px(PICKED_OUTLINE_WIDTH));
        }

        for handle in &chrome.picked_handles {
            self.paint_handle(canvas, *handle);
        }
    }

    fn paint_selection_line(&self, canvas: &mut ChromeCanvas, area: Rect) {
        let (line, shadow) = (SELECTION_LINE_PIXELS, SELECTION_SHADOW_PIXELS);
        canvas.outline_rounded(area.inflated(line + shadow), 0.0, SELECTION_SHADOW, (line + 2 * shadow) as f32);
        canvas.outline_rounded(area.inflated(line), 0.0, Tint::opaque(ACCENT), line as f32);
    }

    fn paint_detected_line(&self, canvas: &mut ChromeCanvas, area: Rect) {
        let (line, shadow) = (SELECTION_LINE_PIXELS, SELECTION_SHADOW_PIXELS);
        let dash = self.scale.exact_px(DETECTED_DASH);
        canvas.outline_rounded(area.inflated(line + shadow), 0.0, SELECTION_SHADOW, (line + 2 * shadow) as f32);
        canvas.outline_dashed(area.inflated(line), Tint::opaque(WHITE), line as f32, dash);
    }

    fn paint_grips(&self, canvas: &mut ChromeCanvas, selection: Rect) {
        let line_parity = |size: i32| size + (size - SELECTION_LINE_PIXELS).rem_euclid(2);
        let [dot, length, thickness] =
            [GRIP_DOT, GRIP_PILL_LENGTH, GRIP_PILL_THICKNESS].map(|size| self.scale.px(size));
        let pieces = grip_pieces(selection, SELECTION_LINE_PIXELS, [line_parity(dot), length, line_parity(thickness)]);
        let edge = self.scale.px(GRIP_EDGE);
        let ring = self.scale.exact_px(HANDLE_EDGE).round() as i32;
        pieces.iter().for_each(|piece| canvas.fill_rounded(piece.inflated(edge), CIRCLE, GRIP_SHADOW));
        pieces.iter().for_each(|piece| canvas.fill_rounded(*piece, CIRCLE, Tint::opaque(ACCENT)));
        pieces.iter().for_each(|piece| canvas.fill_rounded(piece.inflated(-ring), CIRCLE, Tint::opaque(WHITE)));
    }

    fn paint_handle(&self, canvas: &mut ChromeCanvas, handle: Rect) {
        canvas.fill_rounded(handle, CIRCLE, Tint::opaque(WHITE));
        canvas.outline_rounded(handle, CIRCLE, Tint::opaque(ACCENT), self.scale.exact_px(HANDLE_EDGE));
    }

    fn paint_label(&self, dc: HDC, canvas: &mut ChromeCanvas, label: &Label) {
        let radius = self.scale.exact_px(LABEL_RADIUS);
        canvas.fill_rounded(label.area, radius, Tint::opaque(PANEL));
        canvas.outline_rounded(label.area, radius, EDGE, self.scale.exact_px(HAIRLINE));
        write_centered(dc, &label.text, label.area, self.fonts.font(label.text_height), colorref(WHITE));
    }

    fn paint_toolbar(&self, canvas: &mut ChromeCanvas, chrome: &Chrome) {
        let Some(panel) = chrome.toolbar_panel.filter(|panel| canvas.touches(*panel)) else {
            return;
        };

        let look = ToolbarLook::of(chrome, panel);
        let mut drawn = self.drawn_toolbar.borrow_mut();

        if drawn.as_ref().is_none_or(|drawn| drawn.look != look) {
            *drawn = self.draw_toolbar(chrome, panel).ok().map(|picture| DrawnToolbar { look, picture });
        }

        if let Some(drawn) = drawn.as_ref() {
            canvas.blend(&drawn.picture, panel.origin());
        }
    }

    fn draw_toolbar(&self, chrome: &Chrome, panel: Rect) -> Result<Frame> {
        let mut picture = Frame::blank(panel.size())?;
        let dc = picture.dc();
        let mut canvas = ChromeCanvas::new(&mut picture, panel.origin());
        with_viewport(dc, panel.origin(), || self.paint_panel(dc, &mut canvas, chrome, panel));

        Ok(picture)
    }

    fn paint_panel(&self, dc: HDC, canvas: &mut ChromeCanvas, chrome: &Chrome, panel: Rect) {
        let radius = self.scale.exact_px(PANEL_RADIUS);
        canvas.fill_rounded(panel, radius, Tint::opaque(self.toolbar.panel));
        canvas.outline_rounded(panel, radius, self.toolbar.edge, self.scale.exact_px(HAIRLINE));

        for divider in self.dividers(&chrome.toolbar) {
            canvas.fill_rounded(divider, 0.0, self.toolbar.divider);
        }

        self.paint_items(dc, canvas, &chrome.toolbar, chrome);
    }

    fn paint_items(&self, dc: HDC, canvas: &mut ChromeCanvas, items: &[ToolbarItem], chrome: &Chrome) {
        match items {
            [face, opener, rest @ ..] if opens_split_menu(opener) => {
                self.paint_pair(canvas, [face, opener]);
                self.paint_items(dc, canvas, rest, chrome);
            }
            [item, rest @ ..] => {
                self.paint_item(dc, canvas, item, chrome);
                self.paint_items(dc, canvas, rest, chrome);
            }
            [] => {}
        }
    }

    fn paint_pair(&self, canvas: &mut ChromeCanvas, [face, opener]: [&ToolbarItem; 2]) {
        let inset = self.scale.px(ICON_FILL_INSET);
        let face_fill = face.area.deflated(inset);
        let opener_fill = Rect {
            left: face_fill.right + self.scale.px(SEGMENT_GAP),
            right: opener.area.right - inset,
            ..face_fill
        };
        let is_hovered = (face.is_hovered || opener.is_hovered) && !opener.is_active;

        let (tints, chevron) = match is_hovered {
            true => {
                let chevron = ToolbarItem {
                    is_primary: face.is_primary,
                    is_active: face.is_active,
                    ..*opener
                };

                ([Some(self.lit_fill(face)); 2], chevron)
            }
            false => ([self.background_of(face), self.background_of(opener)], *opener),
        };

        self.paint_segments(canvas, [face_fill, opener_fill], tints);
        self.paint_button(canvas, face);
        self.paint_button(canvas, &ToolbarItem { area: opener_fill, ..chevron });
    }

    fn paint_segments(&self, canvas: &mut ChromeCanvas, [face, opener]: [Rect; 2], tints: [Option<Tint>; 2]) {
        let radius = self.scale.exact_px(ICON_FILL_RADIUS);
        let are_joined = tints.iter().all(Option::is_some);
        let square_reach = if are_joined { radius.ceil() as i32 } else { 0 };
        let inner_edges =
            [Rect { left: face.right - square_reach, ..face }, Rect { right: opener.left + square_reach, ..opener }];

        for ((area, square), tint) in [face, opener].into_iter().zip(inner_edges).zip(tints) {
            let Some(tint) = tint else {
                continue;
            };

            canvas.fill_rounded_except(area, radius, tint, square);
        }
    }

    fn lit_fill(&self, face: &ToolbarItem) -> Tint {
        match (face.is_primary, face.is_active) {
            (true, _) => Tint::opaque(PRIMARY_HOVER),
            (false, true) => CHOSEN_HOVER,
            (false, false) => self.toolbar.hover,
        }
    }

    fn paint_menu(&self, dc: HDC, canvas: &mut ChromeCanvas, menu: &MenuChrome, chrome: &Chrome) {
        if !canvas.touches(menu.panel) {
            return;
        }

        let radius = self.scale.exact_px(PANEL_RADIUS);
        canvas.fill_rounded(menu.panel, radius, Tint::opaque(self.toolbar.panel));
        canvas.outline_rounded(menu.panel, radius, self.toolbar.edge, self.scale.exact_px(HAIRLINE));

        if menu.labels.is_empty() {
            menu.items.iter().for_each(|item| self.paint_item(dc, canvas, item, chrome));
            return;
        }

        for (item, label) in menu.items.iter().zip(&menu.labels) {
            self.paint_row(dc, canvas, item, (label, menu.text_height));
        }
    }

    fn paint_row(&self, dc: HDC, canvas: &mut ChromeCanvas, item: &ToolbarItem, (label, text_height): (&str, i32)) {
        if let Some(fill) = self.background_of(item) {
            canvas.fill_rounded(item.area, self.scale.exact_px(BUTTON_RADIUS), fill);
        }

        let height = item.area.height();
        let icon_place = Rect { right: item.area.left + height, ..item.area };
        self.paint_button(canvas, &ToolbarItem { area: icon_place, ..*item });
        let text_place = Rect { left: icon_place.right, ..item.area };
        write_left(dc, label, text_place, self.fonts.font(text_height), colorref(self.toolbar.icon));
    }

    fn dividers(&self, items: &[ToolbarItem]) -> Vec<Rect> {
        let pairs = items.windows(2).map(|pair| (pair[0].area, pair[1].area));

        let is_group_gap = |(left, right): &(Rect, Rect)| (1..left.height()).contains(&(right.left - left.right));

        pairs.filter(is_group_gap).map(|(left, right)| self.divider(left, right)).collect()
    }

    fn divider(&self, left: Rect, right: Rect) -> Rect {
        let width = self.scale.px(DIVIDER_WIDTH).max(DIVIDER_WIDTH);
        let inset = self.scale.px(DIVIDER_INSET);
        let x = (left.right + right.left - width) / 2;

        Rect {
            left: x,
            top: left.top + inset,
            right: x + width,
            bottom: left.bottom - inset,
        }
    }

    fn paint_item(&self, dc: HDC, canvas: &mut ChromeCanvas, item: &ToolbarItem, chrome: &Chrome) {
        if let Some(fill) = self.background_of(item) {
            canvas.fill_rounded(self.fill_area(item), self.scale.exact_px(ICON_FILL_RADIUS), fill);
        }

        match item.button {
            Button::Color(index) => self.paint_swatch(canvas, item, index),
            Button::Size(_) => self.paint_size(dc, canvas, item, chrome.size_preview),
            Button::Open(Menu::Style) => self.paint_style(canvas, item, chrome),
            _ => self.paint_button(canvas, item),
        }
    }

    fn fill_area(&self, item: &ToolbarItem) -> Rect {
        match icon(item.button) {
            Some(_) => item.area.deflated(self.scale.px(ICON_FILL_INSET)),
            None => item.area,
        }
    }

    fn paint_style(&self, canvas: &mut ChromeCanvas, item: &ToolbarItem, chrome: &Chrome) {
        let Some(diameter) = STYLE_DOTS.get(chrome.style.size) else {
            return;
        };

        self.paint_dot(canvas, item.area, *diameter, chrome.style.color);
        self.paint_button(canvas, item);
    }

    fn paint_button(&self, canvas: &mut ChromeCanvas, item: &ToolbarItem) {
        let Some(icon) = icon(item.button) else {
            return;
        };

        canvas.icon(icon, centered_square(item.area, self.scale.px(ICON_SIZE)), Tint::opaque(self.icon_color(item)));
    }

    fn paint_swatch(&self, canvas: &mut ChromeCanvas, item: &ToolbarItem, index: usize) {
        let Some(color) = PALETTE.get(index) else {
            return;
        };

        self.paint_dot(canvas, item.area, SWATCH_SIZE, *color);
        self.paint_ring(canvas, item);
    }

    fn paint_size(&self, dc: HDC, canvas: &mut ChromeCanvas, item: &ToolbarItem, preview: SizePreview) {
        let Button::Size(index) = item.button else {
            return;
        };

        match preview {
            SizePreview::Dots(color) => self.paint_size_dot(canvas, item.area, index, color),
            SizePreview::Letters => self.paint_size_letter(dc, item.area, index),
        }

        self.paint_ring(canvas, item);
    }

    fn paint_size_dot(&self, canvas: &mut ChromeCanvas, area: Rect, index: usize, color: Color) {
        let Some(diameter) = SIZE_DOTS.get(index) else {
            return;
        };

        self.paint_dot(canvas, area, *diameter, color);
    }

    fn paint_size_letter(&self, dc: HDC, area: Rect, index: usize) {
        let Some(height) = SIZE_LETTERS.get(index) else {
            return;
        };

        write_centered(dc, SIZE_LETTER, area, self.fonts.font(self.scale.px(*height)), colorref(self.toolbar.icon));
    }

    fn paint_dot(&self, canvas: &mut ChromeCanvas, area: Rect, diameter: f32, color: Color) {
        let diameter = self.scale.exact_px(diameter);
        canvas.fill_circle(area, diameter, Tint::opaque(color));
        canvas.outline_circle(area, diameter, self.toolbar.swatch_edge, self.scale.exact_px(HAIRLINE));
    }

    fn paint_ring(&self, canvas: &mut ChromeCanvas, item: &ToolbarItem) {
        if item.is_active {
            let ring = self.scale.exact_px(RING_SIZE);
            canvas.outline_circle(item.area, ring, Tint::opaque(self.toolbar.icon), self.scale.exact_px(RING_WIDTH));
        }
    }

    fn background_of(&self, item: &ToolbarItem) -> Option<Tint> {
        let is_hovered = item.is_hovered && item.is_enabled;
        let has_icon = icon(item.button).is_some();

        match (item.is_primary, item.is_active, is_hovered) {
            (true, _, true) => Some(Tint::opaque(PRIMARY_HOVER)),
            (true, _, false) => Some(Tint::opaque(ACCENT)),
            (false, true, _) => has_icon.then_some(CHOSEN),
            (false, false, true) => Some(self.toolbar.hover),
            (false, false, false) => None,
        }
    }

    fn icon_color(&self, item: &ToolbarItem) -> Color {
        match (item.is_enabled, item.is_primary, item.is_active) {
            (false, _, _) => self.toolbar.disabled,
            (true, true, _) => WHITE,
            (true, false, true) => self.toolbar.chosen_icon,
            (true, false, false) => self.toolbar.icon,
        }
    }
}

fn opens_split_menu(item: &ToolbarItem) -> bool {
    matches!(item.button, Button::Open(menu) if menu.is_split())
}

fn icon(button: Button) -> Option<Icon> {
    match button {
        Button::Tool(Tool::Stroke(Stroke::Pen)) => Some(icons::PEN),
        Button::Tool(Tool::Stroke(Stroke::Line)) => Some(icons::LINE),
        Button::Tool(Tool::Stroke(Stroke::Arrow)) => Some(icons::ARROW),
        Button::Tool(Tool::Stroke(Stroke::Rectangle)) => Some(icons::RECTANGLE),
        Button::Tool(Tool::Stroke(Stroke::Ellipse)) => Some(icons::ELLIPSE),
        Button::Tool(Tool::Stroke(Stroke::Marker)) => Some(icons::MARKER),
        Button::Tool(Tool::Stroke(Stroke::Pixelate)) => Some(icons::PIXELATE),
        Button::Tool(Tool::Stroke(Stroke::Spotlight)) => Some(icons::SPOTLIGHT),
        Button::Tool(Tool::Text) => Some(icons::TEXT),
        Button::Tool(Tool::Badge) => Some(icons::BADGE),
        Button::Color(_) | Button::Size(_) => None,
        Button::Open(Menu::Style) => Some(icons::CARET),
        Button::Open(_) => Some(icons::CHEVRON),
        Button::Undo => Some(icons::UNDO),
        Button::Redo => Some(icons::REDO),
        Button::Copy => Some(icons::COPY),
        Button::CopyText => Some(icons::COPY_TEXT),
        Button::Save => Some(icons::SAVE),
        Button::Pin => Some(icons::PIN),
        Button::Scroll => Some(icons::SCROLL),
        Button::Close => Some(icons::CLOSE),
    }
}

pub fn scroll_ring(phase: Phase) -> COLORREF {
    colorref(SCROLL_RINGS[phase as usize])
}

pub const PANEL_PIXEL: u32 = 0xFF1F_1F1F;

pub fn pin_border(is_hovered: bool) -> COLORREF {
    colorref(PIN_BORDERS[usize::from(is_hovered)])
}

fn fill_with_light_edge(canvas: &mut ChromeCanvas, area: Rect, radius: f32, tint: Tint) {
    let edge = LIGHT_EDGE_WIDTH as f32;
    canvas.fill_rounded(area.inflated(LIGHT_EDGE_WIDTH), radius + edge, LIGHT_EDGE);
    canvas.fill_rounded(area, radius, tint);
}

fn centered_square(area: Rect, side: i32) -> Rect {
    let left = area.left + (area.width() - side) / 2;
    let top = area.top + (area.height() - side) / 2;

    Rect { left, top, right: left + side, bottom: top + side }
}

fn with_viewport(dc: HDC, origin: Point, paint: impl FnOnce()) {
    let saved = unsafe { SaveDC(dc) };

    unsafe {
        let _ = SetViewportOrgEx(dc, -origin.x, -origin.y, None);
        SetBkMode(dc, TRANSPARENT);
    }

    paint();
    let _ = unsafe { RestoreDC(dc, saved) };
}

fn grip_pieces(selection: Rect, line: i32, [dot, length, thickness]: [i32; 3]) -> Vec<Rect> {
    let on_line = |line_start: i32, size: i32| (line_start - (size - line) / 2, line_start - (size - line) / 2 + size);
    let edges_across = [selection.top - line, selection.bottom];
    let edges_down = [selection.left - line, selection.right];
    let middle = selection.center();
    let along_x = (middle.x - length / 2, middle.x - length / 2 + length);
    let along_y = (middle.y - length / 2, middle.y - length / 2 + length);
    let has_room = selection.width().min(selection.height()) >= 2 * (dot + length);
    let corners =
        edges_across.into_iter().flat_map(|row| edges_down.map(|column| (on_line(column, dot), on_line(row, dot))));
    let pills_across = edges_across.map(|row| (along_x, on_line(row, thickness)));
    let pills_down = edges_down.map(|column| (on_line(column, thickness), along_y));
    let pills = pills_across.into_iter().chain(pills_down).filter(|_| has_room);

    corners.chain(pills).map(|((left, right), (top, bottom))| Rect { left, top, right, bottom }).collect()
}

fn outline(dc: HDC, area: Rect, color: COLORREF) {
    unsafe {
        SetDCBrushColor(dc, color);
        FrameRect(dc, &win_rect(area), HBRUSH(GetStockObject(DC_BRUSH).0));
    }
}

fn write_centered(dc: HDC, text: &str, area: Rect, font: HFONT, color: COLORREF) {
    let mut visible = RECT::default();
    unsafe { GetClipBox(dc, &mut visible) };

    if from_win_rect(visible).intersection(area).is_none() {
        return;
    }

    let mut bounds = win_rect(area);
    let format = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
    unsafe { SetTextColor(dc, color) };
    with_selected(dc, font.into(), || draw_text(dc, text, &mut bounds, format));
}

fn write_left(dc: HDC, text: &str, area: Rect, font: HFONT, color: COLORREF) {
    let mut bounds = win_rect(area);
    let format = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
    unsafe { SetTextColor(dc, color) };
    with_selected(dc, font.into(), || draw_text(dc, text, &mut bounds, format));
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use windows::Win32::{
        Foundation::POINT,
        Graphics::Gdi::{CombineRgn, CreateRectRgn, DeleteObject, GetViewportOrgEx, RGN_OR},
    };

    use super::*;
    use crate::{
        application::{chrome::ChromeText, loupe::loupe_at, pin::PinKind, ports::TextMeasure, session::CaptureSession},
        domain::{input::Modifiers, settings::Language, texts::texts},
        infrastructure::{
            fonts::{CHROME_FACE, TEXT_FACE},
            frame::{dim, tests::pixel_at},
            gdi::region_areas,
        },
        interface::settings_painter::tests::{READABLE_CONTRAST, contrast},
    };

    const OFF_SCENE: Rect = Rect { left: 50, top: 60, right: 60, bottom: 70 };
    const ANTIALIASING_SLACK: i32 = 24;
    const BLUE_CHANNEL: u32 = 0xFF;

    #[test]
    fn grips_sit_centered_on_the_selection_line_and_a_small_selection_gets_only_corners() {
        let wide = Rect { left: 100, top: 100, right: 500, bottom: 300 };
        let small = Rect { left: 100, top: 100, right: 130, bottom: 120 };
        let pieces = grip_pieces(wide, 1, [13, 24, 7]);

        assert_eq!(pieces.len(), 8);
        assert!(pieces.contains(&Rect { left: 93, top: 93, right: 106, bottom: 106 }));
        assert!(pieces.contains(&Rect { left: 494, top: 294, right: 507, bottom: 307 }));
        assert!(pieces.contains(&Rect { left: 288, top: 96, right: 312, bottom: 103 }));
        assert!(pieces.contains(&Rect { left: 497, top: 188, right: 504, bottom: 212 }));
        assert!(grip_pieces(wide, 2, [12, 24, 6]).contains(&Rect { left: 93, top: 93, right: 105, bottom: 105 }));
        assert_eq!(grip_pieces(small, 1, [13, 24, 7]).len(), 4);
    }

    #[test]
    fn the_widest_colors_fit_on_the_loupe_line() {
        let fonts = Fonts::new(CHROME_FACE).unwrap();
        let screen = Rect::sized(Point::default(), Size { width: 1920, height: 1080 });

        for dpi in [96, 120, 144, 192] {
            let scale = Scale::from_dpi(dpi);
            let loupe = loupe_at(Point { x: 500, y: 500 }, scale, screen, &fonts);

            for color in ["rgb(255, 255, 255)", "hsl(300, 100%, 50%)", "hsl(280, 100%, 100%)"] {
                let width = fonts.measure(color, loupe.text_height).width;

                assert!(width <= loupe.lines[1].width(), "{dpi}: {color} is {width} wide");
            }
        }
    }

    fn painter() -> ChromePainter {
        let fonts = Rc::new(Fonts::new(TEXT_FACE).unwrap());

        ChromePainter::new(fonts, Scale::from_dpi(96), Theme::Dark)
    }

    fn chrome_with(toolbar: Vec<ToolbarItem>, size_preview: SizePreview) -> Chrome {
        Chrome {
            outlined: Some(OFF_SCENE),
            grips: None,
            label: Some(Label { text: "10 × 10".into(), area: OFF_SCENE, text_height: 12 }),
            toolbar_panel: toolbar.iter().map(|item| item.area).reduce(Rect::union),
            toolbar,
            size_preview,
            style: StylePreview { color: WHITE, size: 0 },
            menu: None,
            tip: None,
            picked_outline: None,
            picked_handles: Vec::new(),
            hovered_outline: None,
            editing_box: None,
            window_outline: None,
        }
    }

    #[test]
    fn painting_leaves_the_scene_origin_where_it_was() {
        let mut scene = Frame::blank(Size { width: 10, height: 10 }).unwrap();
        let chrome = chrome_with(Vec::new(), SizePreview::Letters);
        let mut origin = POINT { x: 1, y: 1 };
        painter().paint(&mut scene, OFF_SCENE.origin(), &chrome);
        let _ = unsafe { GetViewportOrgEx(scene.dc(), &mut origin) };

        assert_eq!((origin.x, origin.y), (0, 0));
    }

    #[test]
    fn a_size_dot_of_odd_diameter_sits_in_the_middle_of_its_button() {
        let button = Rect { left: 0, top: 0, right: 20, bottom: 30 };
        let mut scene = Frame::blank(button.size()).unwrap();

        let middle_size = ToolbarItem {
            button: Button::Size(1),
            area: button,
            is_active: false,
            is_enabled: true,
            is_hovered: false,
            is_primary: false,
        };

        painter().paint(&mut scene, Point::default(), &chrome_with(vec![middle_size], SizePreview::Dots(WHITE)));
        let brightness = |x, y| (pixel_at(&scene, Point { x, y }) & BLUE_CHANNEL) as i32;

        assert!((brightness(6, 15) - brightness(13, 15)).abs() <= ANTIALIASING_SLACK);
        assert!((brightness(10, 11) - brightness(10, 18)).abs() <= ANTIALIASING_SLACK);
    }

    fn title_bar(kind: PinKind, is_close_hovered: bool) -> TitleBar {
        TitleBar { is_close_hovered, ..title_bar_hovering(kind, false) }
    }

    fn title_bar_hovering(kind: PinKind, is_edit_hovered: bool) -> TitleBar {
        let label = |text: &str, left, right| Label {
            text: text.into(),
            area: Rect { left, top: 1, right, bottom: 33 },
            text_height: 12,
        };

        TitleBar {
            area: Rect { left: 1, top: 1, right: 199, bottom: 33 },
            kind,
            icon: Rect { left: 13, top: 9, right: 29, bottom: 25 },
            title: Some(label("Captura", 39, 90)),
            info: Some(label("10 × 10", 95, 105)),
            edit_button: Some(Rect { left: 107, top: 1, right: 153, bottom: 33 }),
            close_button: Rect { left: 153, top: 1, right: 199, bottom: 33 },
            is_edit_hovered,
            is_close_hovered: false,
            is_editing: false,
        }
    }

    fn painted_pin(title_bar: TitleBar, scroll_bar: Option<Rect>) -> Frame {
        framed_pin(title_bar, scroll_bar, Rect { left: 1, top: 33, right: 199, bottom: 119 })
    }

    fn framed_pin(title_bar: TitleBar, scroll_bar: Option<Rect>, picture: Rect) -> Frame {
        let border = Rect { left: 0, top: 0, right: 200, bottom: 120 };
        let mut scene = Frame::blank(border.size()).unwrap();
        let chrome = PinChrome { border, picture, is_hovered: true, title_bar, scroll_bar };
        painter().paint_pin(&mut scene, &chrome);

        scene
    }

    #[test]
    fn the_frame_around_a_pinned_picture_is_the_gray_of_the_title_bar_with_a_faint_line_along_the_picture() {
        let picture = Rect { left: 13, top: 45, right: 187, bottom: 107 };
        let scene = framed_pin(title_bar(PinKind::Capture, false), None, picture);
        let color = |x, y| Color::from_bgra(pixel_at(&scene, Point { x, y }));
        let frame = [(5, 60), (194, 60), (100, 40), (100, 113), (11, 106), (188, 45)];
        let edge = [(12, 60), (187, 60), (100, 44), (100, 107), (12, 44), (187, 107)];

        assert!(frame.into_iter().all(|(x, y)| color(x, y) == PANEL), "{:?}", frame.map(|(x, y)| color(x, y)));
        assert!(edge.into_iter().all(|(x, y)| color(x, y) == PICTURE_EDGE), "{:?}", edge.map(|(x, y)| color(x, y)));
        assert!([(13, 45), (186, 106), (100, 70)].into_iter().all(|(x, y)| color(x, y) == BLACK));
        assert_eq!(Color::from_bgra(PANEL_PIXEL), PANEL);
    }

    #[test]
    fn a_pin_has_a_dark_title_bar_with_a_blue_icon_a_white_title_and_a_close_cross() {
        let scene = painted_pin(title_bar(PinKind::Capture, false), None);
        let color = |x, y| Color::from_bgra(pixel_at(&scene, Point { x, y }));
        let row_has = |left, right, test: &dyn Fn(Color) -> bool| (left..right).any(|x| test(color(x, 17)));

        assert_eq!(color(0, 60), ACCENT);
        assert_eq!(color(100, 60), Color { red: 0, green: 0, blue: 0 });
        assert_eq!(color(145, 5), PANEL);
        assert_eq!(color(155, 5), PANEL);
        assert!(row_has(13, 29, &|pixel| pixel.blue > 0xC0 && pixel.red < 0x90));
        assert!(row_has(39, 90, &|pixel| pixel.red > 0xC0));
        assert!(row_has(165, 188, &|pixel| pixel.red > 0xC0 && pixel.blue > 0xC0));
    }

    #[test]
    fn the_close_button_turns_red_under_the_pointer() {
        let scene = painted_pin(title_bar(PinKind::Scrolling, true), None);

        assert_eq!(Color::from_bgra(pixel_at(&scene, Point { x: 155, y: 5 })), CLOSE_HOVER);
    }

    #[test]
    fn a_white_pencil_sits_in_the_middle_of_the_edit_button_and_its_background_lights_up_under_the_pointer() {
        let button = Rect { left: 107, top: 1, right: 153, bottom: 33 };
        let still = painted_pin(title_bar(PinKind::Capture, false), None);
        let hovered = painted_pin(title_bar_hovering(PinKind::Capture, true), None);
        let pencil = inked_bounds(&still, button);
        let center = |area: Rect| Point { x: area.left + area.right, y: area.top + area.bottom };

        assert!((center(pencil).x - center(button).x).abs() <= 1, "{pencil:?}");
        assert!((center(pencil).y - center(button).y).abs() <= 1, "{pencil:?}");
        assert_eq!(Color::from_bgra(pixel_at(&still, Point { x: 109, y: 5 })), PANEL);
        assert_eq!(Color::from_bgra(pixel_at(&hovered, Point { x: 109, y: 5 })), CAPTION_HOVER);
    }

    #[test]
    fn the_pencil_of_a_pin_being_drawn_on_is_light_blue_on_the_blue_of_a_chosen_tool() {
        let button = Rect { left: 107, top: 1, right: 153, bottom: 33 };
        let lit = painted_pin(TitleBar { is_editing: true, ..title_bar(PinKind::Capture, false) }, None);
        let hovered = painted_pin(
            TitleBar {
                is_editing: true,
                ..title_bar_hovering(PinKind::Capture, true)
            },
            None,
        );
        let color = |scene: &Frame, x, y| Color::from_bgra(pixel_at(scene, Point { x, y }));
        let spots = (button.left..button.right).flat_map(|x| (button.top..button.bottom).map(move |y| (x, y)));
        let bluest = spots.map(|(x, y)| color(&lit, x, y)).max_by_key(|pixel| pixel.blue).unwrap();
        let (background, lighter) = (color(&lit, 109, 5), color(&hovered, 109, 5));

        assert!(background.blue > background.green && background.green > background.red, "{background:?}");
        assert!(lighter.blue > background.blue, "{lighter:?} {background:?}");
        assert!(bluest.red <= LIT_PENCIL.red && bluest.blue > 0xE0, "{bluest:?}");
    }

    #[test]
    fn an_editing_bar_paints_a_red_close_button_where_its_scene_sits_and_no_pencil() {
        let bar = TitleBar {
            area: Rect { left: 0, top: 0, right: 1920, bottom: 32 },
            edit_button: None,
            close_button: Rect { left: 1874, top: 0, right: 1920, bottom: 32 },
            title: None,
            info: None,
            ..title_bar(PinKind::Scrolling, true)
        };

        let mut scene = Frame::blank(Size { width: 200, height: 40 }).unwrap();
        painter().paint_editing_bar(&mut scene, Point { x: 1720, y: 0 }, &bar);
        let color = |x, y| Color::from_bgra(pixel_at(&scene, Point { x, y }));
        let row_is_dark = |left, right| (left..right).all(|x| color(x, 16) == PANEL);

        assert_eq!(color(156, 3), CLOSE_HOVER);
        assert!(row_is_dark(108, 154));
        assert_eq!(color(100, 36), Color { red: 0, green: 0, blue: 0 });
    }

    #[test]
    fn a_tall_pin_shows_a_dark_scroll_bar_with_a_light_edge() {
        let bar = Rect { left: 192, top: 40, right: 197, bottom: 100 };
        let scene = painted_pin(title_bar(PinKind::Scrolling, false), Some(bar));
        let color = |x, y| Color::from_bgra(pixel_at(&scene, Point { x, y }));

        assert!(color(194, 70).red > 0x10 && color(194, 70).red < 0x40);
        assert!(color(191, 70).red > 0x60);
        assert_eq!(color(194, 110), Color { red: 0, green: 0, blue: 0 });
    }

    const INKED: i32 = 0x80;

    fn item(button: Button, area: Rect) -> ToolbarItem {
        ToolbarItem {
            button,
            area,
            is_active: false,
            is_enabled: true,
            is_hovered: false,
            is_primary: false,
        }
    }

    fn painted(item: ToolbarItem, style: StylePreview) -> Frame {
        let mut scene = Frame::blank(item.area.size()).unwrap();
        let chrome = Chrome { style, ..chrome_with(vec![item], SizePreview::Letters) };
        painter().paint(&mut scene, Point::default(), &chrome);

        scene
    }

    fn inked_bounds(scene: &Frame, area: Rect) -> Rect {
        let points = (area.top..area.bottom).flat_map(|y| (area.left..area.right).map(move |x| Point { x, y }));
        let inked = points.filter(|at| (pixel_at(scene, *at) & BLUE_CHANNEL) as i32 > INKED);

        inked.map(|at| Rect::sized(at, Size { width: 1, height: 1 })).reduce(Rect::union).unwrap()
    }

    #[test]
    fn the_style_disc_of_every_size_sits_in_the_middle_of_its_button() {
        let button = Rect { left: 0, top: 0, right: 30, bottom: 30 };

        for size in 0..STYLE_DOTS.len() {
            let scene = painted(item(Button::Open(Menu::Style), button), StylePreview { color: WHITE, size });
            let across = inked_bounds(&scene, Rect { top: 14, bottom: 16, ..button });
            let down = inked_bounds(&scene, Rect { left: 14, right: 16, ..button });

            assert_eq!(across.left, 30 - across.right);
            assert_eq!(down.top, 30 - down.bottom);
        }
    }

    #[test]
    fn the_chevron_sits_in_the_middle_of_its_opener() {
        let opener = Rect { left: 0, top: 0, right: 14, bottom: 30 };
        let scene = painted(item(Button::Open(Menu::Lines), opener), StylePreview { color: WHITE, size: 0 });
        let chevron = inked_bounds(&scene, opener);

        assert_eq!(chevron.left, 14 - chevron.right);
        assert!((chevron.top - (30 - chevron.bottom)).abs() <= 1);
    }

    const PAIR_FACE: Rect = Rect { left: 0, top: 0, right: 30, bottom: 30 };
    const PAIR_OPENER: Rect = Rect { left: 30, top: 0, right: 43, bottom: 30 };
    const FACE_FILL_CORNER: Point = Point { x: 27, y: 2 };
    const FACE_FILL_TOP: Point = Point { x: 15, y: 2 };

    fn painted_pair(face: ToolbarItem, opener: ToolbarItem) -> Frame {
        let mut scene = Frame::blank(PAIR_FACE.union(PAIR_OPENER).size()).unwrap();
        painter().paint(&mut scene, Point::default(), &chrome_with(vec![face, opener], SizePreview::Letters));

        scene
    }

    fn pair_face() -> ToolbarItem {
        item(Button::Tool(Tool::Stroke(Stroke::Rectangle)), PAIR_FACE)
    }

    fn pair_opener() -> ToolbarItem {
        item(Button::Open(Menu::Boxes), PAIR_OPENER)
    }

    #[test]
    fn a_split_chevron_sits_in_the_middle_of_its_segment() {
        let scene = painted_pair(pair_face(), pair_opener());
        let segment = Rect { left: 29, right: 41, ..PAIR_OPENER };
        let chevron = inked_bounds(&scene, segment);

        assert_eq!(chevron.left - segment.left, segment.right - chevron.right);
    }

    #[test]
    fn a_hovered_split_button_squares_the_corners_where_its_segments_meet() {
        let scene = painted_pair(ToolbarItem { is_hovered: true, ..pair_face() }, pair_opener());
        let color = |at| pixel_at(&scene, at);
        let seam = Point { x: 28, y: 4 };

        assert_eq!(color(FACE_FILL_CORNER), color(FACE_FILL_TOP));
        assert_ne!(color(seam), color(FACE_FILL_TOP));
        assert_eq!(color(Point { x: 29, y: 2 }), color(FACE_FILL_TOP));
    }

    #[test]
    fn a_split_segment_lit_alone_keeps_its_round_corners() {
        let scene = painted_pair(ToolbarItem { is_active: true, ..pair_face() }, pair_opener());

        assert_ne!(pixel_at(&scene, FACE_FILL_CORNER), pixel_at(&scene, FACE_FILL_TOP));
    }

    #[test]
    fn an_open_split_menu_lights_its_opener_alone() {
        let opener = ToolbarItem { is_active: true, is_hovered: true, ..pair_opener() };
        let scene = painted_pair(pair_face(), opener);
        let brightness = |x| pixel_at(&scene, Point { x, y: 4 }) & BLUE_CHANNEL;

        assert!(brightness(34) > brightness(15));
    }

    #[test]
    fn the_style_caret_stays_inside_the_bottom_right_corner() {
        let button = Rect { left: 0, top: 0, right: 30, bottom: 30 };
        let scene = painted(item(Button::Open(Menu::Style), button), StylePreview { color: PALETTE[5], size: 2 });
        let caret = inked_bounds(&scene, button);

        assert!(caret.left >= 18 && caret.top >= 18);
        assert!(caret.right <= 30 && caret.bottom <= 30);
    }

    const BACKGROUND: u32 = 0xFF80_8080;
    const TOOLBAR_BUTTONS: [Button; 2] = [Button::Tool(Tool::Stroke(Stroke::Pen)), Button::Undo];
    const TOOLBAR_BUTTON: Size = Size { width: 30, height: 30 };

    fn toolbar_at(origin: Point) -> Chrome {
        let first = Rect::sized(origin, TOOLBAR_BUTTON);
        let place = |index: usize| first.translated(Point { x: first.width() * index as i32, y: 0 });
        let placed = TOOLBAR_BUTTONS.iter().enumerate().map(|(index, button)| item(*button, place(index)));

        chrome_with(placed.collect(), SizePreview::Letters)
    }

    fn painted_over_background(painter: &ChromePainter, chrome: &Chrome) -> Frame {
        let panel = chrome.toolbar_panel.unwrap();
        let mut scene = Frame::blank(panel.size()).unwrap();
        scene.fill(panel, panel.origin(), BACKGROUND);
        painter.paint(&mut scene, panel.origin(), chrome);

        scene
    }

    #[test]
    fn a_moved_toolbar_is_drawn_the_same_at_its_new_place() {
        let painter = painter();
        let first = painted_over_background(&painter, &toolbar_at(Point::default()));
        let moved = painted_over_background(&painter, &toolbar_at(Point { x: 100, y: 200 }));

        assert!(first.pixels().iter().any(|pixel| *pixel != BACKGROUND));
        assert_eq!(first.pixels(), moved.pixels());
    }

    #[test]
    fn every_toolbar_palette_keeps_its_icons_and_labels_readable() {
        for palette in &TOOLBARS {
            assert!(contrast(palette.icon, palette.panel) >= READABLE_CONTRAST, "{:?}", palette.panel);
            assert!(contrast(palette.chosen_icon, palette.panel) >= READABLE_CONTRAST, "{:?}", palette.panel);
        }
    }

    #[test]
    fn the_screen_shows_through_the_toolbar_corners() {
        let scene = painted_over_background(&painter(), &toolbar_at(Point::default()));

        assert_eq!(pixel_at(&scene, Point::default()), BACKGROUND);
        assert_eq!(Color::from_bgra(pixel_at(&scene, Point { x: 2, y: 15 })), PANEL);
    }

    #[test]
    fn hovering_a_button_draws_the_toolbar_again() {
        let painter = painter();
        let resting = painted_over_background(&painter, &toolbar_at(Point::default()));
        let mut chrome = toolbar_at(Point::default());
        chrome.toolbar[0].is_hovered = true;
        let hovered = painted_over_background(&painter, &chrome);

        assert_ne!(resting.pixels(), hovered.pixels());
    }

    #[test]
    fn text_in_a_scene_away_from_the_screen_origin_is_still_written() {
        let origin = Point { x: 500, y: 300 };
        let size = Size { width: 60, height: 20 };
        let scene = Frame::blank(size).unwrap();
        let (dc, font) = (scene.dc(), painter().fonts.font(16));
        with_viewport(dc, origin, || write_centered(dc, "MMMM", Rect::sized(origin, size), font, colorref(WHITE)));
        let points = (0..size.height).flat_map(|y| (0..size.width).map(move |x| Point { x, y }));
        let written = points.filter(|at| pixel_at(&scene, *at) & BLUE_CHANNEL > 0x80).count();

        assert!(written > 20);
    }

    const LARGE_DPI: i32 = 144;
    const LARGE_SCREEN: Rect = Rect { left: 0, top: 0, right: 3840, bottom: 2400 };
    const LARGE_SELECTION: Rect = Rect { left: 200, top: 200, right: 3000, bottom: 1800 };
    const LARGE_CORNER: Point = Point { x: LARGE_SELECTION.right, y: LARGE_SELECTION.bottom };
    const ROUNDS: usize = 10;
    const MOVES: u32 = 100;

    fn update_region(areas: &[Rect]) -> Vec<Rect> {
        let region = unsafe { CreateRectRgn(0, 0, 0, 0) };

        for area in areas {
            let piece = unsafe { CreateRectRgn(area.left, area.top, area.right, area.bottom) };
            unsafe { CombineRgn(Some(region), Some(region), Some(piece), RGN_OR) };
            let _ = unsafe { DeleteObject(piece.into()) };
        }

        let pieces = region_areas(region);
        let _ = unsafe { DeleteObject(region.into()) };

        pieces
    }

    #[test]
    #[ignore]
    fn resizing_a_large_selection_repaints_quickly() {
        let scale = Scale::from_dpi(LARGE_DPI);
        let fonts = Rc::new(Fonts::new(TEXT_FACE).unwrap());
        let text = ChromeText { measure: fonts.clone(), texts: texts(Language::default()) };
        let mut session = CaptureSession::new(LARGE_SCREEN, scale, fonts.clone(), text);
        let painter = ChromePainter::new(fonts, scale, Theme::Dark);
        let screen = Frame::blank(LARGE_SCREEN.size()).unwrap();
        session.press(LARGE_SELECTION.origin(), Modifiers::default());
        session.move_to(LARGE_CORNER, Modifiers::default());
        session.release();
        session.press(LARGE_CORNER, Modifiers::default());
        session.take_dirty();
        let rounds = (0..ROUNDS).map(|_| resize_round(&painter, &mut session, &screen));
        let (total, chrome) = rounds.min().unwrap();

        println!("per move at 150%: {:?}, of which chrome {:?}", total / MOVES, chrome / MOVES);
    }

    fn resize_round(painter: &ChromePainter, session: &mut CaptureSession, screen: &Frame) -> (Duration, Duration) {
        let shrinking = (1..=MOVES as i32).map(|step| Point { x: LARGE_CORNER.x - step, y: LARGE_CORNER.y - step });
        let growing = (0..MOVES as i32).rev().map(|step| Point { x: LARGE_CORNER.x - step, y: LARGE_CORNER.y - step });
        let (mut total, mut chrome_time) = (Duration::ZERO, Duration::ZERO);

        for at in shrinking.chain(growing) {
            let started = Instant::now();
            session.move_to(at, Modifiers::default());
            let chrome = session.chrome().unwrap();

            for area in update_region(&session.take_dirty()) {
                let mut scene = Frame::blank(area.size()).unwrap();
                scene.copy_area(screen, area, area.origin(), dim);
                let painted = Instant::now();
                painter.paint(&mut scene, area.origin(), &chrome);
                chrome_time += painted.elapsed();
            }

            total += started.elapsed();
        }

        (total / 2, chrome_time / 2)
    }

    const FULL_HD: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    const HOVER_START: Point = Point { x: 300, y: 300 };

    #[derive(Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
    struct HoverTimes {
        total: Duration,
        blank: Duration,
        copy: Duration,
        chrome: Duration,
        loupe: Duration,
        pieces: usize,
    }

    #[test]
    #[ignore]
    fn hovering_with_the_loupe_repaints_quickly() {
        for (dpi, bounds) in [(96, FULL_HD), (LARGE_DPI, LARGE_SCREEN)] {
            let scale = Scale::from_dpi(dpi);
            let fonts = Rc::new(Fonts::new(TEXT_FACE).unwrap());
            let text = ChromeText { measure: fonts.clone(), texts: texts(Language::default()) };
            let mut session = CaptureSession::new(bounds, scale, fonts.clone(), text);
            let painter = ChromePainter::new(fonts, scale, Theme::Dark);
            let screen = Frame::blank(bounds.size()).unwrap();
            session.move_to(HOVER_START, Modifiers::default());
            session.take_dirty();
            let times = (0..ROUNDS).map(|_| hover_round(&painter, &mut session, &screen)).min().unwrap();

            println!("per move at {dpi} dpi: {times:?}");
        }
    }

    fn hover_round(painter: &ChromePainter, session: &mut CaptureSession, screen: &Frame) -> HoverTimes {
        let path = (1..=MOVES as i32).chain((0..MOVES as i32).rev());
        let mut times = HoverTimes::default();

        for step in path {
            let started = Instant::now();
            session.move_to(Point { x: HOVER_START.x + 3 * step, y: HOVER_START.y + 2 * step }, Modifiers::default());
            let loupe = session.loupe().unwrap();
            let pieces = Rect::joined_when_compact(&update_region(&session.take_dirty()));
            times.pieces += pieces.len();

            for area in pieces {
                let clock = Instant::now();
                let mut scene = Frame::blank(area.size()).unwrap();
                times.blank += clock.elapsed();
                let clock = Instant::now();
                scene.copy_area(screen, area, area.origin(), dim);
                times.copy += clock.elapsed();
                let clock = Instant::now();

                if let Some(chrome) = session.chrome() {
                    painter.paint(&mut scene, area.origin(), &chrome);
                }

                times.chrome += clock.elapsed();
                let clock = Instant::now();
                painter.paint_loupe(&mut scene, area.origin(), &loupe, screen);
                times.loupe += clock.elapsed();
            }

            times.total += started.elapsed();
        }

        let moves = 2 * MOVES;

        HoverTimes {
            total: times.total / moves,
            blank: times.blank / moves,
            copy: times.copy / moves,
            chrome: times.chrome / moves,
            loupe: times.loupe / moves,
            pieces: times.pieces / moves as usize,
        }
    }

    #[test]
    fn an_icon_is_a_centered_square_inside_its_button() {
        let button = Rect { left: 0, top: 0, right: 20, bottom: 30 };

        assert_eq!(centered_square(button, 12), Rect { left: 4, top: 9, right: 16, bottom: 21 });
    }
}
