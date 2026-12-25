mod captures;

use windows::Win32::{
    Foundation::COLORREF,
    Graphics::Gdi::{
        DRAW_TEXT_FORMAT, DT_CENTER, DT_END_ELLIPSIS, DT_NOPREFIX, DT_PATH_ELLIPSIS, DT_SINGLELINE, DT_VCENTER, HFONT,
        SetBkMode, SetTextColor, TRANSPARENT,
    },
};

use crate::{
    application::{
        page::{
            BUTTON_TEXT, Control, GLYPH_GAP, GLYPH_SIZE, Glyph, Look, Piece, SMALL_KEY_TEXT, SMALL_TEXT, SOFT_TEXT,
            SideTab, TITLE_TEXT, TextStyle, capture_of,
        },
        ports::TextMeasure,
        settings_page::{slider_knob, slider_track},
        welcome_page::{BIG_KEY_TEXT, TRAY_CLOCK_TEXT},
    },
    domain::{
        geometry::{Point, Rect, Scale, Size},
        image::Image,
        settings::Slider,
        shapes::Color,
    },
    infrastructure::{
        chrome_canvas::{CIRCLE, ChromeCanvas, Tint},
        fonts::Fonts,
        frame::Frame,
        gdi::{colorref, draw_text, win_rect, with_selected},
        icons::{self, Icon},
        theme::Theme,
    },
};
use captures::{CapturesPalette, DARK_CAPTURES, LIGHT_CAPTURES};

const WHITE: Color = Color { red: 0xFF, green: 0xFF, blue: 0xFF };
const BLACK: Color = Color { red: 0x00, green: 0x00, blue: 0x00 };
const SKY: Color = Color { red: 0x60, green: 0xA5, blue: 0xFA };
const DARK_CARD_EDGE: Color = Color { red: 0x2B, green: 0x30, blue: 0x37 };
const DARK_KEY_EDGE: Color = Color { red: 0x45, green: 0x4C, blue: 0x55 };
const DARK_BIG_KEY_EDGE: Color = Color { red: 0x55, green: 0x5C, blue: 0x66 };
const DARK_KNOB_RING: Color = Color { red: 0xD4, green: 0xD4, blue: 0xD4 };
const LIGHT_KEY_SIDE: Color = Color { red: 0xCF, green: 0xCF, blue: 0xCF };

pub struct Palette {
    pub background: Color,
    pub field: Color,
    pub name_field: Color,
    pub text: Color,
    sidebar: Color,
    card: Color,
    card_edge: Tint,
    well: Color,
    button: Color,
    muted: Color,
    label: Color,
    chosen_segment_text: Color,
    segment_text: Color,
    warning: Color,
    progress: Color,
    dimmed: Color,
    ready_mark: Color,
    ready_text: Color,
    prompt: [Color; 3],
    tray_edge: Color,
    soft_danger: [Color; 3],
    key_side: Color,
    big_key_side: Color,
    focus: Color,
    accent: Color,
    on_knob: Color,
    knob_ring: Color,
    knob_edge: Tint,
    switch_off_edge: Color,
    switch_off_knob: Color,
    captures: CapturesPalette,
    edge: Tint,
    track: Tint,
    field_line: Tint,
    key_edge: Tint,
    big_key_edge: Tint,
    divider: Tint,
    hover: Tint,
    chosen_tab: Tint,
    hovered_tab: Tint,
    tab_text: [Color; 2],
}

const DARK: Palette = Palette {
    background: Color { red: 0x12, green: 0x14, blue: 0x17 },
    field: Color { red: 0x1E, green: 0x22, blue: 0x27 },
    name_field: Color { red: 0x18, green: 0x1B, blue: 0x20 },
    text: WHITE,
    sidebar: Color { red: 0x1A, green: 0x1D, blue: 0x21 },
    card: Color { red: 0x1C, green: 0x20, blue: 0x25 },
    card_edge: Tint::opaque(DARK_CARD_EDGE),
    well: Color { red: 0x12, green: 0x14, blue: 0x17 },
    button: Color { red: 0x2A, green: 0x2F, blue: 0x36 },
    muted: Color { red: 0xA2, green: 0xA9, blue: 0xB4 },
    label: Color { red: 0xD4, green: 0xD4, blue: 0xD4 },
    chosen_segment_text: Color { red: 0x93, green: 0xC5, blue: 0xFD },
    segment_text: Color { red: 0xF2, green: 0xF2, blue: 0xF2 },
    warning: Color { red: 0xFB, green: 0xBF, blue: 0x60 },
    progress: Color { red: 0xC6, green: 0xD6, blue: 0xEE },
    dimmed: Color { red: 0x8A, green: 0x91, blue: 0x9C },
    ready_mark: Color { red: 0x86, green: 0xEF, blue: 0xAC },
    ready_text: Color { red: 0xBB, green: 0xF7, blue: 0xD0 },
    prompt: [Color { red: 0x1C, green: 0x26, blue: 0x36 }, SKY, Color { red: 0xDC, green: 0xEB, blue: 0xFF }],
    tray_edge: Color { red: 0x2A, green: 0x2F, blue: 0x36 },
    soft_danger: [
        Color { red: 0x6E, green: 0x2D, blue: 0x2A },
        Color { red: 0x8F, green: 0x46, blue: 0x40 },
        Color { red: 0xFF, green: 0xE3, blue: 0xE0 },
    ],
    key_side: DARK_KEY_EDGE,
    big_key_side: DARK_BIG_KEY_EDGE,
    focus: SKY,
    accent: PRIMARY,
    on_knob: WHITE,
    knob_ring: DARK_KNOB_RING,
    knob_edge: Tint::opaque(DARK_KNOB_RING),
    switch_off_edge: Color { red: 0x9C, green: 0xA3, blue: 0xAF },
    switch_off_knob: Color { red: 0xD4, green: 0xD4, blue: 0xD4 },
    captures: DARK_CAPTURES,
    edge: Tint::opaque(Color { red: 0x3A, green: 0x40, blue: 0x48 }),
    track: Tint::opaque(Color { red: 0x66, green: 0x6D, blue: 0x78 }),
    field_line: Tint { color: WHITE, opacity: 0x00 },
    key_edge: Tint::opaque(DARK_KEY_EDGE),
    big_key_edge: Tint::opaque(DARK_BIG_KEY_EDGE),
    divider: Tint::opaque(DARK_CARD_EDGE),
    hover: Tint { color: WHITE, opacity: 0x14 },
    chosen_tab: Tint::opaque(Color { red: 0x28, green: 0x35, blue: 0x48 }),
    hovered_tab: Tint { color: WHITE, opacity: 0x0A },
    tab_text: [Color { red: 0xE0, green: 0xE0, blue: 0xE0 }, Color { red: 0x93, green: 0xC5, blue: 0xFD }],
};

const LIGHT: Palette = Palette {
    background: Color { red: 0xF3, green: 0xF3, blue: 0xF3 },
    field: WHITE,
    name_field: WHITE,
    text: Color { red: 0x1A, green: 0x1A, blue: 0x1A },
    sidebar: Color { red: 0xEB, green: 0xEB, blue: 0xEB },
    card: WHITE,
    card_edge: Tint { color: BLACK, opacity: 0x14 },
    well: Color { red: 0xEA, green: 0xEA, blue: 0xEA },
    button: Color { red: 0xFD, green: 0xFD, blue: 0xFD },
    muted: Color { red: 0x5D, green: 0x5D, blue: 0x5D },
    label: Color { red: 0x3D, green: 0x3D, blue: 0x3D },
    chosen_segment_text: Color { red: 0x1D, green: 0x4E, blue: 0xD8 },
    segment_text: Color { red: 0x3D, green: 0x3D, blue: 0x3D },
    warning: Color { red: 0x8A, green: 0x53, blue: 0x00 },
    progress: Color { red: 0x2B, green: 0x4A, blue: 0x7A },
    dimmed: Color { red: 0x8A, green: 0x8A, blue: 0x8A },
    ready_mark: Color { red: 0x15, green: 0x80, blue: 0x3D },
    ready_text: Color { red: 0x16, green: 0x65, blue: 0x34 },
    prompt: [Color { red: 0xEF, green: 0xF6, blue: 0xFF }, PRIMARY, Color { red: 0x1E, green: 0x3A, blue: 0x8A }],
    tray_edge: Color { red: 0xD9, green: 0xD9, blue: 0xD9 },
    soft_danger: [
        Color { red: 0xF9, green: 0xDE, blue: 0xDC },
        Color { red: 0xE3, green: 0xAF, blue: 0xAB },
        Color { red: 0x8C, green: 0x1D, blue: 0x18 },
    ],
    key_side: LIGHT_KEY_SIDE,
    big_key_side: LIGHT_KEY_SIDE,
    focus: Color { red: 0x1D, green: 0x4E, blue: 0xD8 },
    accent: PRIMARY,
    on_knob: WHITE,
    knob_ring: WHITE,
    knob_edge: Tint { color: BLACK, opacity: 0x14 },
    switch_off_edge: Color { red: 0x8A, green: 0x8A, blue: 0x8A },
    switch_off_knob: Color { red: 0x5D, green: 0x5D, blue: 0x5D },
    captures: LIGHT_CAPTURES,
    edge: Tint { color: BLACK, opacity: 0x14 },
    track: Tint { color: BLACK, opacity: 0x40 },
    field_line: Tint { color: BLACK, opacity: 0x73 },
    key_edge: Tint { color: BLACK, opacity: 0x29 },
    big_key_edge: Tint { color: BLACK, opacity: 0x29 },
    divider: Tint { color: BLACK, opacity: 0x14 },
    hover: Tint { color: BLACK, opacity: 0x0A },
    chosen_tab: Tint { color: PRIMARY, opacity: 0x1F },
    hovered_tab: Tint { color: BLACK, opacity: 0x06 },
    tab_text: [Color { red: 0x3B, green: 0x3B, blue: 0x3B }, Color { red: 0x1D, green: 0x4E, blue: 0xD8 }],
};

const PALETTES: [Palette; 2] = [DARK, LIGHT];
const TAB_ICONS: [Icon; 7] =
    [icons::SLIDERS, icons::VIEWFINDER, icons::RECORD, icons::COPY_TEXT, icons::KEYBOARD, icons::SAVE, icons::INFO];
const GLYPHS: [Icon; 8] = [
    icons::REFRESH,
    icons::FOLDER,
    icons::CHECK,
    icons::VIEWFINDER,
    icons::TRASH,
    icons::CHEVRON_UP,
    icons::SPEAKER,
    icons::UNDO,
];
const THIN_LINE: f32 = 1.6;
const RESET_ICON_SIZE: i32 = 16;
const SEARCH_ICON_SIZE: i32 = 16;
const SEARCH_ICON_LEFT: i32 = 13;
const SEARCH_FOCUS_WIDTH: f32 = 1.5;
const DANGER: [Color; 2] = [Color { red: 0xB3, green: 0x26, blue: 0x1E }, Color { red: 0xC4, green: 0x2B, blue: 0x1C }];
const TAB_PADDING: i32 = 12;
const TAB_ICON_SIZE: i32 = 17;
const TAB_ICON_GAP: i32 = 14;
const CARD_RADIUS: f32 = 8.0;
const TILE_RADIUS: f32 = 9.0;
const SWATCH_RADIUS: f32 = 3.0;
const VEIL_INSET: i32 = 1;
const VEIL_OPACITY: u8 = 0x8C;
const CONTROL_RADIUS: f32 = 6.0;
const KEY_RADIUS: f32 = 5.0;
const KEY_DEPTH: i32 = 2;
const FOCUS_RADIUS: f32 = 8.0;
const HAIRLINE: f32 = 1.0;
const FOCUS_WIDTH: f32 = 2.0;
const FOCUS_GAP: i32 = 3;
const FIELD_LINE: i32 = 1;
const KNOB_SIZE: i32 = 12;
const KNOB_INSET: i32 = 4;
const SLIDER_DOT_INSETS: [i32; 2] = [3, 2];
const HEADING_TEXT: i32 = 20;
const SUBHEADING_TEXT: f32 = 16.0;
const GROUP_TEXT: f32 = 12.5;
const NOTE_TEXT: f32 = 11.5;
const KEY_NAME_TEXT: f32 = 12.8;
const PROMPT_TEXT: f32 = 12.5;
const PROMPT_LINE: f32 = 1.5;
const TRAY_TEXT: f32 = 12.5;
const TRAY_ICON_SIZE: i32 = 18;
const TRAY_RING_GAP: i32 = 1;
const GREETING_TEXT: i32 = 26;
const BIG_KEY_RADIUS: f32 = 10.0;
const BIG_KEY_DEPTH: i32 = 2;
const PRIMARY: Color = Color { red: 0x25, green: 0x63, blue: 0xEB };
const PRIMARY_EDGE: Color = Color { red: 0x3B, green: 0x82, blue: 0xF6 };
const PRIMARY_LOOKS: [[Color; 2]; 2] = [[PRIMARY, PRIMARY_EDGE], [PRIMARY_EDGE; 2]];

pub struct Highlight {
    pub hovered: Option<Control>,
    pub focused: Option<Control>,
}

pub struct SettingsPainter<'a> {
    pub fonts: &'a Fonts,
    pub heading_fonts: &'a Fonts,
    pub scale: Scale,
    pub thumbnails: &'a [Option<Image>],
    pub palette: &'a Palette,
}

#[derive(Clone, Copy)]
struct Face<'a> {
    glyph: Option<Glyph>,
    label: &'a str,
    size: i32,
    ink: Color,
}

impl<'a> Face<'a> {
    fn plain(label: &'a str, ink: Color) -> Face<'a> {
        Face { glyph: None, label, size: BUTTON_TEXT, ink }
    }

    fn with(self, glyph: Glyph) -> Face<'a> {
        Face { glyph: Some(glyph), ..self }
    }

    fn large(self) -> Face<'a> {
        Face { size: TITLE_TEXT, ..self }
    }
}

#[derive(Clone, Copy)]
struct Lighting {
    is_hovered: bool,
    is_active: bool,
    lit: Option<Control>,
}

pub fn palette_for(theme: Theme) -> &'static Palette {
    &PALETTES[theme as usize]
}

impl SettingsPainter<'_> {
    pub fn paint(&self, frame: &mut Frame, pieces: &[Piece], highlight: &Highlight) {
        let whole = frame.bounds();
        ChromeCanvas::new(frame, Point::default()).fill_rounded(whole, 0.0, Tint::opaque(self.palette.background));
        unsafe { SetBkMode(frame.dc(), TRANSPARENT) };
        let focused_capture = highlight.focused.and_then(Control::capture);
        let active = highlight.hovered.and_then(Control::capture).or(focused_capture);

        for piece in pieces.iter().filter(|piece| piece.area.intersection(whole).is_some()) {
            let lighting = Lighting {
                is_hovered: piece.control.is_some() && piece.control == highlight.hovered,
                is_active: active.is_some() && capture_of(piece) == active,
                lit: highlight.hovered.or(highlight.focused),
            };

            self.paint_piece(frame, piece, lighting);
        }

        let ringed = highlight.focused.filter(|control| *control != Control::Search);
        let focused = ringed.and_then(|control| pieces.iter().find(|piece| piece.control == Some(control)));

        if let Some(piece) = focused {
            let ring = piece.area.inflated(self.scale.px(FOCUS_GAP));
            let mut canvas = ChromeCanvas::new(frame, Point::default());
            canvas.outline_rounded(
                ring,
                self.radius(FOCUS_RADIUS),
                Tint::opaque(self.palette.focus),
                self.radius(FOCUS_WIDTH),
            );
        }
    }

    fn radius(&self, logical: f32) -> f32 {
        self.scale.exact_px(logical)
    }

    fn paint_piece(&self, frame: &mut Frame, piece: &Piece, lighting: Lighting) {
        let (area, is_hovered, palette) = (piece.area, lighting.is_hovered, self.palette);

        match &piece.look {
            Look::Sidebar => self.fill(frame, area, 0.0, Tint::opaque(palette.sidebar)),
            Look::Card => self.paint_card(frame, area),
            Look::Well => self.fill(frame, area, CIRCLE, Tint::opaque(palette.well)),
            Look::Divider => self.fill(frame, area, 0.0, palette.divider),
            Look::SideTab(side_tab) => self.paint_side_tab(frame, area, side_tab, is_hovered),
            Look::Text(text, style) => self.paint_text(frame, area, text, *style),
            Look::Centered(text, style) => self.paint_centered(frame, area, text, *style),
            Look::Segment(label, is_chosen) => self.paint_segment(frame, area, label, *is_chosen, is_hovered),
            Look::Switch(is_on) => self.paint_switch(frame, area, *is_on),
            Look::Slider(value, kind) => self.paint_slider(frame, area, *value, *kind, is_hovered),
            Look::Button(label) => self.paint_button(frame, area, Face::plain(label, palette.text), is_hovered),
            Look::GlyphButton(glyph, label) => {
                self.paint_button(frame, area, Face::plain(label, palette.text).with(*glyph), is_hovered)
            }
            Look::LargeButton(label) => {
                self.paint_button(frame, area, Face::plain(label, palette.text).large(), is_hovered)
            }
            Look::PrimaryButton(glyph, label) => {
                let face = Face::plain(label, WHITE).with(*glyph);
                self.paint_filled_button(frame, area, face, PRIMARY_LOOKS[usize::from(is_hovered)])
            }
            Look::LargePrimaryButton(glyph, label) => {
                let face = Face::plain(label, WHITE).with(*glyph).large();
                self.paint_filled_button(frame, area, face, PRIMARY_LOOKS[usize::from(is_hovered)])
            }
            Look::DangerButton(glyph, label) => {
                let colors = [DANGER, [DANGER[1]; 2]][usize::from(is_hovered)];
                self.paint_filled_button(frame, area, Face::plain(label, WHITE).with(*glyph), colors)
            }
            Look::SoftDangerButton(label) => {
                let [fill, edge, ink] = palette.soft_danger;
                let colors = [[fill, edge], [edge; 2]][usize::from(is_hovered)];
                self.paint_filled_button(frame, area, Face::plain(label, ink), colors)
            }
            Look::Mark(glyph) => self.paint_mark(frame, area, *glyph, palette.focus),
            Look::ReadyMark => self.paint_mark(frame, area, Glyph::Check, palette.ready_mark),
            Look::TrayBox => self.paint_tray_box(frame, area),
            Look::TrayTile => self.paint_tray_tile(frame, area),
            Look::TraySign(glyph) => self.paint_glyph(frame, area, *glyph, palette.label),
            Look::Key(label) => self.paint_key(frame, area, label),
            Look::SmallKey(label) => self.paint_small_key(frame, area, label),
            Look::PressArea => {}
            Look::BigKey(label) => self.paint_big_key(frame, area, label),
            Look::Prompt(label) => self.paint_prompt(frame, area, label),
            Look::Reset => self.paint_reset(frame, area, is_hovered),
            Look::Field => self.paint_field(frame, area),
            Look::SearchField => self.paint_search_field(frame, area, lighting.lit == Some(Control::Search)),
            Look::Backdrop => self.fill(frame, area, 0.0, Tint::opaque(self.palette.background)),
            Look::ScrollThumb => self.fill(frame, area, area.width() as f32 / 2.0, self.palette.track),
            Look::ActionStrip(_) if lighting.is_active => self.paint_action_pill(frame, area),
            Look::ActionDivider(_) if lighting.is_active => self.paint_action_divider(frame, area),
            Look::ActionStrip(_) | Look::ActionDivider(_) => {}
            Look::Tile => self.paint_tile(frame, area, lighting.is_active),
            Look::TileLabel(label) => self.paint_tile_label(frame, area, label, lighting.lit),
            Look::Thumbnail(index) => self.paint_thumbnail(frame, area, *index),
            Look::CaptureAction(action) => self.paint_capture_action(frame, area, *action, lighting),
            Look::CopyDone => self.paint_copy_done(frame, area, lighting),
            Look::ClearSearch => self.paint_clear_search(frame, area, is_hovered),
            Look::Tip(control, words) if lighting.lit == Some(*control) => self.paint_tip(frame, area, words),
            Look::Tip(..) => {}
            Look::Notice => self.paint_notice(frame, area),
            Look::EmptyIcon(shelf) => self.paint_empty_icon(frame, area, *shelf),
            Look::Swatch(color) => self.fill(frame, area, SWATCH_RADIUS, Tint::opaque(*color)),
            Look::Veil => self.paint_veil(frame, area),
        }
    }

    fn fill(&self, frame: &mut Frame, area: Rect, radius: f32, tint: Tint) {
        ChromeCanvas::new(frame, Point::default()).fill_rounded(area, self.radius(radius), tint);
    }

    fn outline(&self, frame: &mut Frame, area: Rect, radius: f32, tint: Tint) {
        ChromeCanvas::new(frame, Point::default()).outline_rounded(area, self.radius(radius), tint, HAIRLINE);
    }

    fn paint_card(&self, frame: &mut Frame, area: Rect) {
        self.fill(frame, area, CARD_RADIUS, Tint::opaque(self.palette.card));
        self.outline(frame, area, CARD_RADIUS, self.palette.card_edge);
    }

    fn paint_veil(&self, frame: &mut Frame, card: Rect) {
        let inside = card.deflated(self.scale.px(VEIL_INSET));
        let veil = Tint { color: self.palette.card, opacity: VEIL_OPACITY };
        self.fill(frame, inside, CARD_RADIUS - VEIL_INSET as f32, veil);
    }

    fn paint_centered(&self, frame: &Frame, area: Rect, text: &str, style: TextStyle) {
        let written = self.written(area, text, style);

        write(frame, Written { format: written.format | DT_CENTER, ..written });
    }

    fn paint_text(&self, frame: &Frame, area: Rect, text: &str, style: TextStyle) {
        write(frame, self.written(area, text, style));
    }

    fn written<'a>(&self, area: Rect, text: &'a str, style: TextStyle) -> Written<'a> {
        let palette = self.palette;
        let (font, color) = match style {
            TextStyle::Greeting => (self.strong_font(GREETING_TEXT as f32), palette.text),
            TextStyle::Lead => (self.font(TITLE_TEXT as f32), palette.label),
            TextStyle::Heading => (self.strong_font(HEADING_TEXT as f32), palette.text),
            TextStyle::Subheading => (self.strong_font(SUBHEADING_TEXT), palette.text),
            TextStyle::Group => (self.strong_font(GROUP_TEXT), palette.label),
            TextStyle::Title => (self.font(TITLE_TEXT as f32), palette.text),
            TextStyle::Dimmed => (self.font(TITLE_TEXT as f32), palette.dimmed),
            TextStyle::Hint | TextStyle::Path => (self.font(SMALL_TEXT as f32), palette.muted),
            TextStyle::Soft => (self.font(SOFT_TEXT as f32), palette.muted),
            TextStyle::Warning => (self.font(SMALL_TEXT as f32), palette.warning),
            TextStyle::Progress => (self.font(SMALL_TEXT as f32), palette.progress),
            TextStyle::Note => (self.font(NOTE_TEXT), palette.muted),
            TextStyle::KeyName => (self.font(KEY_NAME_TEXT), palette.segment_text),
            TextStyle::Ready => (self.font(BUTTON_TEXT as f32), palette.ready_text),
            TextStyle::Aside => (self.font(TRAY_TEXT), palette.muted),
            TextStyle::Tray => (self.font(TRAY_TEXT), palette.label),
            TextStyle::Clock => (self.font(TRAY_CLOCK_TEXT), palette.text),
        };

        let format = [DT_END_ELLIPSIS, DT_PATH_ELLIPSIS][usize::from(style == TextStyle::Path)];

        Written { text, area, font, color: colorref(color), format }
    }

    fn font(&self, size: f32) -> HFONT {
        self.fonts.font(self.font_height(size))
    }

    fn strong_font(&self, size: f32) -> HFONT {
        self.heading_fonts.font(self.font_height(size))
    }

    fn font_height(&self, size: f32) -> i32 {
        self.scale.exact_px(size).round() as i32
    }

    fn paint_side_tab(&self, frame: &mut Frame, area: Rect, side_tab: &SideTab, is_hovered: bool) {
        match (side_tab.is_chosen, is_hovered) {
            (true, _) => self.fill(frame, area, CIRCLE, self.palette.chosen_tab),
            (false, true) => self.fill(frame, area, CIRCLE, self.palette.hovered_tab),
            (false, false) => {}
        }

        let color = self.palette.tab_text[usize::from(side_tab.is_chosen)];
        let icon = self.tab_icon_area(area);
        self.paint_icon(frame, icon, TAB_ICONS[side_tab.tab as usize], color);
        let label = Rect {
            left: icon.right + self.scale.px(TAB_ICON_GAP),
            right: area.right - self.scale.px(TAB_PADDING),
            ..area
        };
        let fonts = [self.fonts, self.heading_fonts][usize::from(side_tab.is_chosen)];
        let font = fonts.font(self.scale.px(TITLE_TEXT));

        write(
            frame,
            Written {
                text: &side_tab.label,
                area: label,
                font,
                color: colorref(color),
                format: DT_END_ELLIPSIS,
            },
        );
    }

    fn tab_icon_area(&self, area: Rect) -> Rect {
        let side = self.scale.px(TAB_ICON_SIZE);
        let corner = Point {
            x: area.left + self.scale.px(TAB_PADDING),
            y: area.top + (area.height() - side) / 2,
        };

        Rect::sized(corner, Size { width: side, height: side })
    }

    fn centered_words(&self, frame: &Frame, area: Rect, face: Face) {
        let font = self.font(face.size as f32);
        write(
            frame,
            Written {
                text: face.label,
                area,
                font,
                color: colorref(face.ink),
                format: DT_CENTER,
            },
        );
    }

    fn paint_segment(&self, frame: &mut Frame, area: Rect, label: &str, is_chosen: bool, is_hovered: bool) {
        let palette = self.palette;

        match (is_chosen, is_hovered) {
            (true, _) => {
                self.fill(frame, area, CIRCLE, Tint::opaque(palette.card));
                self.outline(frame, area, CIRCLE, palette.edge);
            }
            (false, true) => self.fill(frame, area, CIRCLE, palette.hover),
            (false, false) => {}
        }

        let ink = [palette.segment_text, palette.chosen_segment_text][usize::from(is_chosen)];
        let fonts = [self.fonts, self.heading_fonts][usize::from(is_chosen)];
        let font = fonts.font(self.font_height(BUTTON_TEXT as f32));
        write(
            frame,
            Written {
                text: label,
                area,
                font,
                color: colorref(ink),
                format: DT_CENTER,
            },
        );
    }

    fn paint_switch(&self, frame: &mut Frame, area: Rect, is_on: bool) {
        let knob_size = self.scale.px(KNOB_SIZE);
        let inset = self.scale.px(KNOB_INSET);
        let left = [area.left + inset, area.right - inset - knob_size][usize::from(is_on)];
        let knob = Rect::sized(
            Point { x: left, y: area.top + (area.height() - knob_size) / 2 },
            Size { width: knob_size, height: knob_size },
        );

        match is_on {
            true => self.fill(frame, area, CIRCLE, Tint::opaque(self.palette.accent)),
            false => self.outline(frame, area, CIRCLE, Tint::opaque(self.palette.switch_off_edge)),
        }

        let knob_color = [self.palette.switch_off_knob, self.palette.on_knob][usize::from(is_on)];
        self.fill(frame, knob, CIRCLE, Tint::opaque(knob_color));
    }

    fn paint_slider(&self, frame: &mut Frame, area: Rect, value: u8, kind: Slider, is_hovered: bool) {
        let track = slider_track(area, self.scale);
        let knob = slider_knob(area, value, kind, self.scale);
        let reached = Rect { right: (knob.left + knob.right) / 2, ..track };
        let accent = Tint::opaque(self.palette.accent);
        self.fill(frame, track, CIRCLE, self.palette.track);
        self.fill(frame, reached, CIRCLE, accent);
        self.fill(frame, knob, CIRCLE, Tint::opaque(self.palette.knob_ring));
        self.outline(frame, knob, CIRCLE, self.palette.knob_edge);
        let dot = knob.deflated(self.scale.px(SLIDER_DOT_INSETS[usize::from(is_hovered)]));
        self.fill(frame, dot, CIRCLE, accent);
    }

    fn paint_button(&self, frame: &mut Frame, area: Rect, face: Face, is_hovered: bool) {
        self.paint_button_face(frame, area, is_hovered);
        self.paint_face(frame, area, face);
    }

    fn paint_filled_button(&self, frame: &mut Frame, area: Rect, face: Face, [fill, edge]: [Color; 2]) {
        self.fill(frame, area, CIRCLE, Tint::opaque(fill));
        self.outline(frame, area, CIRCLE, Tint::opaque(edge));
        self.paint_face(frame, area, face);
    }

    fn paint_face(&self, frame: &mut Frame, area: Rect, face: Face) {
        let Some(glyph) = face.glyph else {
            self.centered_words(frame, area, face);
            return;
        };

        let (side, gap) = (self.scale.px(GLYPH_SIZE), self.scale.px(GLYPH_GAP));
        let words = self.fonts.measure(face.label, self.font_height(face.size as f32)).width;
        let content = centered(area, Size { width: side + gap + words, height: side });
        let square = Rect { right: content.left + side, ..content };
        let words_area = Rect { left: square.right + gap, right: content.right, ..area };
        self.paint_glyph(frame, square, glyph, face.ink);
        self.centered_words(frame, words_area, face);
    }

    fn paint_glyph(&self, frame: &mut Frame, area: Rect, glyph: Glyph, color: Color) {
        self.paint_icon(frame, area, GLYPHS[glyph as usize], color);
    }

    fn paint_icon(&self, frame: &mut Frame, area: Rect, icon: Icon, color: Color) {
        let line = THIN_LINE * area.width() as f32 / icons::GRID;
        ChromeCanvas::new(frame, Point::default()).icon_lined(icon, area, Tint::opaque(color), line);
    }

    fn paint_mark(&self, frame: &mut Frame, area: Rect, glyph: Glyph, color: Color) {
        ChromeCanvas::new(frame, Point::default()).icon(GLYPHS[glyph as usize], area, Tint::opaque(color));
    }

    fn paint_tray_box(&self, frame: &mut Frame, area: Rect) {
        self.fill(frame, area, CARD_RADIUS, Tint::opaque(self.palette.well));
        self.outline(frame, area, CARD_RADIUS, Tint::opaque(self.palette.tray_edge));
    }

    fn paint_tray_tile(&self, frame: &mut Frame, area: Rect) {
        let ring = area.inflated(self.scale.px(TRAY_RING_GAP));
        self.fill(frame, area, CONTROL_RADIUS, self.palette.chosen_tab);

        ChromeCanvas::new(frame, Point::default()).outline_rounded(
            ring,
            self.radius(CONTROL_RADIUS + TRAY_RING_GAP as f32),
            Tint::opaque(self.palette.focus),
            self.radius(PROMPT_LINE),
        );

        let side = self.scale.px(TRAY_ICON_SIZE);
        let icon = centered(area, Size { width: side, height: side });
        self.paint_mark(frame, icon, Glyph::Viewfinder, self.palette.tab_text[1]);
    }

    fn paint_button_face(&self, frame: &mut Frame, area: Rect, is_hovered: bool) {
        self.fill(frame, area, CIRCLE, Tint::opaque(self.palette.button));

        if is_hovered {
            self.fill(frame, area, CIRCLE, self.palette.hover);
        }

        self.outline(frame, area, CIRCLE, self.palette.edge);
    }

    fn paint_key(&self, frame: &mut Frame, area: Rect, label: &str) {
        let face = self.paint_key_shape(frame, area);
        self.centered_words(frame, face, Face { size: SMALL_TEXT, ..Face::plain(label, self.palette.text) });
    }

    fn paint_small_key(&self, frame: &mut Frame, area: Rect, label: &str) {
        let face = self.paint_key_shape(frame, area);
        let (font, color) = (self.font(SMALL_KEY_TEXT), colorref(self.palette.text));
        write(frame, Written { text: label, area: face, font, color, format: DT_CENTER });
    }

    fn paint_key_shape(&self, frame: &mut Frame, area: Rect) -> Rect {
        let face = Rect { bottom: area.bottom - self.scale.px(KEY_DEPTH), ..area };
        self.fill(frame, area, KEY_RADIUS, Tint::opaque(self.palette.key_side));
        self.fill(frame, face, KEY_RADIUS, Tint::opaque(self.palette.button));
        self.outline(frame, area, KEY_RADIUS, self.palette.key_edge);

        face
    }

    fn paint_big_key(&self, frame: &mut Frame, area: Rect, label: &str) {
        let palette = self.palette;
        let face = Rect { bottom: area.bottom - self.scale.px(BIG_KEY_DEPTH), ..area };
        self.fill(frame, area, BIG_KEY_RADIUS, Tint::opaque(palette.big_key_side));
        self.fill(frame, face, BIG_KEY_RADIUS, Tint::opaque(palette.button));
        self.outline(frame, area, BIG_KEY_RADIUS, palette.big_key_edge);
        let (font, color) = (self.strong_font(BIG_KEY_TEXT as f32), colorref(palette.text));
        write(frame, Written { text: label, area: face, font, color, format: DT_CENTER });
    }

    fn paint_prompt(&self, frame: &mut Frame, area: Rect, label: &str) {
        let [fill, edge, ink] = self.palette.prompt;
        self.fill(frame, area, CONTROL_RADIUS, Tint::opaque(fill));

        ChromeCanvas::new(frame, Point::default()).outline_rounded(
            area,
            self.radius(CONTROL_RADIUS),
            Tint::opaque(edge),
            self.radius(PROMPT_LINE),
        );

        let (font, color) = (self.font(PROMPT_TEXT), colorref(ink));
        write(frame, Written { text: label, area, font, color, format: DT_CENTER });
    }

    fn paint_reset(&self, frame: &mut Frame, area: Rect, is_hovered: bool) {
        if is_hovered {
            self.fill(frame, area, CONTROL_RADIUS, self.palette.hover);
        }

        let side = self.scale.px(RESET_ICON_SIZE);
        let ink = Tint::opaque([self.palette.muted, self.palette.text][usize::from(is_hovered)]);
        ChromeCanvas::new(frame, Point::default()).icon(
            icons::UNDO,
            centered(area, Size { width: side, height: side }),
            ink,
        );
    }

    fn paint_search_field(&self, frame: &mut Frame, area: Rect, is_focused: bool) {
        let resting = (self.palette.captures.strip_edge, HAIRLINE);
        let (edge, width) = [resting, (self.palette.focus, self.radius(SEARCH_FOCUS_WIDTH))][usize::from(is_focused)];
        self.fill(frame, area, CIRCLE, Tint::opaque(self.palette.field));
        ChromeCanvas::new(frame, Point::default()).outline_rounded(area, CIRCLE, Tint::opaque(edge), width);
        let side = self.scale.px(SEARCH_ICON_SIZE);
        let slot = Rect { left: area.left + self.scale.px(SEARCH_ICON_LEFT), ..area };
        let icon = centered(Rect { right: slot.left + side, ..slot }, Size { width: side, height: side });
        ChromeCanvas::new(frame, Point::default()).icon(icons::SEARCH, icon, Tint::opaque(self.palette.muted));
    }

    fn paint_field(&self, frame: &mut Frame, area: Rect) {
        self.fill(frame, area, CONTROL_RADIUS, Tint::opaque(self.palette.name_field));
        self.outline(frame, area, CONTROL_RADIUS, self.palette.edge);
        let line = Rect {
            top: area.bottom - self.scale.px(FIELD_LINE),
            ..area.inflated(-self.scale.px(1))
        };
        self.fill(frame, line, 0.0, self.palette.field_line);
    }
}

fn centered(area: Rect, size: Size) -> Rect {
    let corner = Point {
        x: area.left + (area.width() - size.width) / 2,
        y: area.top + (area.height() - size.height) / 2,
    };

    Rect::sized(corner, size)
}

struct Written<'a> {
    text: &'a str,
    area: Rect,
    font: HFONT,
    color: COLORREF,
    format: DRAW_TEXT_FORMAT,
}

fn write(frame: &Frame, written: Written) {
    let dc = frame.dc();
    let mut bounds = win_rect(written.area);
    let format = written.format | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
    unsafe { SetTextColor(dc, written.color) };
    with_selected(dc, written.font.into(), || draw_text(dc, written.text, &mut bounds, format));
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{
        application::{
            captures_page::{self, Capture, Shelf},
            page::{Filter, TABS, Tab},
            settings_page::{About, HotkeyWarning, PageState, client_size, pieces},
            update::{Installation, UpdateFailure},
        },
        domain::{
            reader_parts::{PartStatus, READER_PARTS},
            release::{UpdateStatus, Version},
            settings::{DEFAULT_JPEG_QUALITY, Settings, Slider, Startup, Switch},
            texts::{ENGLISH, PLACEHOLDER, PORTUGUESE, Texts},
        },
        infrastructure::fonts::{CHROME_FACE, HEADING_FACE},
    };

    pub const READABLE_CONTRAST: f32 = 4.5;

    const DPIS: [i32; 3] = [96, 120, 144];
    const CENTERING_TOLERANCE: i32 = 1;
    const COLOR_BITS: u32 = 0x00FF_FFFF;

    struct Ink {
        top: i32,
        bottom: i32,
    }

    impl Ink {
        fn middle_twice(&self) -> i32 {
            self.top + self.bottom
        }
    }

    fn page(scale: Scale, fonts: &Fonts) -> Vec<Piece> {
        page_of(Tab::General, scale, fonts)
    }

    fn page_of(tab: Tab, scale: Scale, fonts: &Fonts) -> Vec<Piece> {
        page_with(tab, scale, fonts, &PORTUGUESE, |_| {})
    }

    fn longest(state: &mut PageState, texts: &Texts) {
        let warning = texts.taken_by_a_program.replace(PLACEHOLDER, "Ctrl + Shift + F12");
        let warnings = || Some(HotkeyWarning { text: warning.clone(), is_by_windows: false });
        state.startup = Startup::TurnedOffByWindows;
        state.asking = Some(Switch::KeepsDrawings);
        state.taken = [warnings(), None, warnings(), warnings()];
        state.recording = Some(1);
        state.wants_a_modifier = true;
        state.installation = Installation::Failed(UpdateFailure::Replacement);
        state.reader = &[PartStatus::Missing; READER_PARTS.len()];
    }

    fn size_of(style: TextStyle) -> f32 {
        match style {
            TextStyle::Title | TextStyle::Dimmed => TITLE_TEXT as f32,
            TextStyle::Group => GROUP_TEXT,
            TextStyle::KeyName => KEY_NAME_TEXT,
            TextStyle::Note => NOTE_TEXT,
            TextStyle::Ready => BUTTON_TEXT as f32,
            TextStyle::Heading => HEADING_TEXT as f32,
            _ => SMALL_TEXT as f32,
        }
    }

    fn cut_texts(pieces: &[Piece], scale: Scale, [plain, strong]: [&Fonts; 2]) -> Vec<String> {
        let is_cut = |text: &str, size: f32, fonts: &Fonts, room: i32| {
            fonts.measure(text, scale.exact_px(size).round() as i32).width > room
        };

        let cut = |piece: &Piece| match &piece.look {
            Look::Text(_, TextStyle::Path) => None,
            Look::Text(text, style) => {
                let fonts = [plain, strong][usize::from(matches!(style, TextStyle::Group | TextStyle::Heading))];
                is_cut(text, size_of(*style), fonts, piece.area.width()).then(|| text.clone())
            }
            Look::Button(label) | Look::SoftDangerButton(label) | Look::Prompt(label) | Look::Segment(label, false) => {
                is_cut(label, BUTTON_TEXT as f32, plain, piece.area.width()).then(|| label.clone())
            }
            Look::Segment(label, true) => {
                is_cut(label, BUTTON_TEXT as f32, strong, piece.area.width()).then(|| label.clone())
            }
            _ => None,
        };

        pieces.iter().filter_map(cut).collect()
    }

    #[test]
    fn no_text_of_the_settings_is_cut_and_every_tab_fits_the_window_in_both_languages() {
        let (fonts, strong) = (Fonts::new(CHROME_FACE).unwrap(), Fonts::new(HEADING_FACE).unwrap());

        for dpi in DPIS {
            for texts in [&PORTUGUESE, &ENGLISH] {
                for tab in TABS {
                    let scale = Scale::from_dpi(dpi);
                    let usual = page_with(tab, scale, &fonts, texts, |_| {});
                    let long = page_with(tab, scale, &fonts, texts, |state| longest(state, texts));
                    let waiting = page_with(tab, scale, &fonts, texts, |state| {
                        state.installation = Installation::Waiting(Version::parse("10.10.10").unwrap());
                    });
                    let nothing: [String; 0] = [];

                    assert_eq!(cut_texts(&usual, scale, [&fonts, &strong]), nothing, "{dpi}");
                    assert_eq!(cut_texts(&long, scale, [&fonts, &strong]), nothing, "{dpi}");
                    assert_eq!(cut_texts(&waiting, scale, [&fonts, &strong]), nothing, "{dpi}");
                    assert!(long.iter().all(|piece| piece.area.bottom <= client_size(scale).height));
                }
            }
        }
    }

    fn page_with(
        tab: Tab,
        scale: Scale,
        fonts: &Fonts,
        texts: &Texts,
        change: impl FnOnce(&mut PageState),
    ) -> Vec<Piece> {
        let keycaps = [&["PrtSc"][..], &["Shift", "PrtSc"], &["Alt", "PrtSc"], &["Ctrl", "Shift", "G"]]
            .map(|names| names.iter().map(|name| name.to_string()).collect());

        let mut state = PageState {
            tab,
            settings: &Settings::default(),
            startup: Startup::Off,
            asking: None,
            kept_copies: 0,
            folder: "C:\\Fotos",
            video_folder: "C:\\Videos",
            preview: "x.png",
            hotkeys: &keycaps,
            recording: None,
            wants_a_modifier: false,
            taken: Default::default(),
            update: UpdateStatus::Unknown,
            installation: Installation::Idle,
            about: &About::default(),
            reader: &[PartStatus::Installed; READER_PARTS.len()],
        };

        change(&mut state);
        pieces(&state, texts, scale, fonts)
    }

    fn ink_rows(frame: &Frame, area: Rect, columns: [i32; 2]) -> Ink {
        let inked =
            |y: i32| (columns[0]..columns[1]).any(|x| frame.pixel(Point { x, y }).unwrap_or(0) & COLOR_BITS > 0);
        let rows: Vec<i32> = (area.top..area.bottom).filter(|y| inked(*y)).collect();

        Ink { top: rows[0], bottom: rows[rows.len() - 1] }
    }

    fn luminance(color: Color) -> f32 {
        let linear = |channel: u8| {
            let value = f32::from(channel) / 255.0;
            [value / 12.92, ((value + 0.055) / 1.055).powf(2.4)][usize::from(value > 0.04045)]
        };

        0.2126 * linear(color.red) + 0.7152 * linear(color.green) + 0.0722 * linear(color.blue)
    }

    pub fn contrast(ink: Color, surface: Color) -> f32 {
        let (ink, surface) = (luminance(ink), luminance(surface));

        (ink.max(surface) + 0.05) / (ink.min(surface) + 0.05)
    }

    #[test]
    fn every_palette_keeps_its_text_readable() {
        for palette in &PALETTES {
            for surface in [palette.background, palette.sidebar, palette.card, palette.field, palette.button] {
                for ink in [palette.text, palette.muted, palette.warning, palette.progress, palette.tab_text[0]] {
                    assert!(contrast(ink, surface) >= READABLE_CONTRAST, "{ink:?} on {surface:?}");
                }
            }

            let pairs = [
                (palette.label, palette.background),
                (palette.chosen_segment_text, palette.card),
                (palette.tab_text[1], palette.sidebar),
                (palette.segment_text, palette.well),
                (palette.muted, palette.well),
                (palette.label, palette.well),
                (palette.ready_text, palette.card),
                (palette.prompt[2], palette.prompt[0]),
                (palette.soft_danger[2], palette.soft_danger[0]),
                (palette.soft_danger[2], palette.soft_danger[1]),
                (WHITE, DANGER[0]),
                (WHITE, DANGER[1]),
            ];

            for (ink, surface) in pairs {
                assert!(contrast(ink, surface) >= READABLE_CONTRAST, "{ink:?} on {surface:?}");
            }
        }
    }

    fn painter_for<'a>(scale: Scale, fonts: &'a Fonts, heading_fonts: &'a Fonts) -> SettingsPainter<'a> {
        SettingsPainter { fonts, heading_fonts, scale, thumbnails: &[], palette: &DARK }
    }

    #[test]
    fn a_tile_size_and_time_stand_on_one_baseline() {
        let (fonts, heading_fonts) = (Fonts::new(CHROME_FACE).unwrap(), Fonts::new(HEADING_FACE).unwrap());
        let settings = Settings::default();
        let captures = [Capture {
            name: None,
            size: "1920 × 1080".into(),
            day: "Hoje".into(),
            time: "14:32".into(),
            is_copy: false,
            text: None,
            is_leaving: false,
        }];

        for dpi in DPIS {
            let scale = Scale::from_dpi(dpi);
            let painter = painter_for(scale, &fonts, &heading_fonts);
            let client = captures_page::client_size(scale);
            let mut frame = Frame::blank(client).unwrap();

            let shelf = Shelf {
                captures: &captures,
                copied: None,
                keycaps: &[],
                settings: &settings,
                filter: Filter::All,
                query: "",
                client,
                scroll: 0,
                is_confirming: false,
                is_typing: false,
                scale,
            };

            let pieces = shelf.pieces(&PORTUGUESE, &fonts);
            let tile = pieces.iter().find(|piece| matches!(piece.look, Look::TileLabel(_))).unwrap();
            let (Look::TileLabel(label), area) = (&tile.look, tile.area) else {
                continue;
            };
            painter.paint_tile_label(&mut frame, area, label, None);
            let size_ink = ink_rows(&frame, area, [area.left, area.center().x]);
            let saved_ink = ink_rows(&frame, area, [area.center().x, area.right]);

            assert!(
                (size_ink.bottom - saved_ink.bottom).abs() <= CENTERING_TOLERANCE,
                "{dpi}: {} vs {}",
                size_ink.bottom,
                saved_ink.bottom
            );
        }
    }

    #[test]
    fn the_slider_knob_sits_on_the_middle_of_its_track() {
        let (fonts, heading_fonts) = (Fonts::new(CHROME_FACE).unwrap(), Fonts::new(HEADING_FACE).unwrap());

        for dpi in DPIS {
            let scale = Scale::from_dpi(dpi);
            let painter = painter_for(scale, &fonts, &heading_fonts);
            let mut frame = Frame::blank(client_size(scale)).unwrap();
            let pieces = page_of(Tab::Saving, scale, &fonts);
            let slider = pieces.iter().find(|piece| matches!(piece.look, Look::Slider(..))).unwrap().area;
            painter.paint_slider(&mut frame, slider, DEFAULT_JPEG_QUALITY, Slider::JpegQuality, false);
            let (track, knob) =
                (slider_track(slider, scale), slider_knob(slider, DEFAULT_JPEG_QUALITY, Slider::JpegQuality, scale));
            let quarter = track.left + track.width() / 4;
            let track_ink = ink_rows(&frame, slider, [quarter, quarter + 1]);
            let knob_ink = ink_rows(&frame, slider, [knob.left, knob.right]);

            assert!(
                (track_ink.middle_twice() - knob_ink.middle_twice()).abs() <= 2 * CENTERING_TOLERANCE,
                "{dpi}: {} vs {}",
                track_ink.middle_twice(),
                knob_ink.middle_twice()
            );
        }
    }

    #[test]
    fn each_sidebar_icon_and_name_share_the_middle_of_their_row() {
        let (fonts, heading_fonts) = (Fonts::new(CHROME_FACE).unwrap(), Fonts::new(HEADING_FACE).unwrap());

        for dpi in DPIS {
            let scale = Scale::from_dpi(dpi);
            let painter = painter_for(scale, &fonts, &heading_fonts);
            let mut frame = Frame::blank(client_size(scale)).unwrap();

            for piece in page(scale, &fonts) {
                let Look::SideTab(side_tab) = &piece.look else {
                    continue;
                };

                let plain = SideTab { is_chosen: false, ..side_tab.clone() };
                painter.paint_side_tab(&mut frame, piece.area, &plain, false);
                let icon_area = painter.tab_icon_area(piece.area);
                let icon = ink_rows(&frame, piece.area, [icon_area.left, icon_area.right]);
                let name = ink_rows(&frame, piece.area, [icon_area.right + 1, piece.area.right]);
                let row_middle_twice = piece.area.top + piece.area.bottom - 1;

                assert!((icon.middle_twice() - row_middle_twice).abs() <= 2 * CENTERING_TOLERANCE, "{dpi}: icon");
                assert!(
                    (name.middle_twice() - icon.middle_twice()).abs() <= 2 * CENTERING_TOLERANCE,
                    "{dpi}: {} {}..{} vs {}..{}",
                    plain.label,
                    name.top,
                    name.bottom,
                    icon.top,
                    icon.bottom
                );
            }
        }
    }
}
