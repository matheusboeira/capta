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
            CaptureAction, Control, GLYPH_GAP, GLYPH_SIZE, Glyph, Look, Piece, SMALL_TEXT, SideTab, TITLE_TEXT,
            TextStyle, capture_of,
        },
        ports::TextMeasure,
        settings_page::{slider_knob, slider_track},
        welcome_page::BIG_KEY_TEXT,
    },
    domain::{
        geometry::{Point, Rect, Scale, Size},
        image::Image,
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

const WHITE: Color = Color { red: 0xFF, green: 0xFF, blue: 0xFF };
const BLACK: Color = Color { red: 0x00, green: 0x00, blue: 0x00 };
const SKY: Color = Color { red: 0x60, green: 0xA5, blue: 0xFA };
const NAVY: Color = Color { red: 0x1E, green: 0x3A, blue: 0x8A };
const NIGHT: Color = Color { red: 0x0B, green: 0x1A, blue: 0x45 };
const EMPTY_ICON: Color = Color { red: 0x8A, green: 0x8A, blue: 0x8A };

pub struct Palette {
    pub background: Color,
    pub field: Color,
    pub text: Color,
    sidebar: Color,
    card: Color,
    card_edge: Tint,
    well: Color,
    button: Color,
    muted: Color,
    label: Color,
    segment: Color,
    chosen_segment_text: Color,
    segment_text: Color,
    warning: Color,
    key_side: Color,
    focus: Color,
    accent: Color,
    on_knob: Color,
    knob_ring: Color,
    switch_off_edge: Color,
    switch_off_knob: Color,
    active_tile: Color,
    floating: Tint,
    edge: Tint,
    track: Tint,
    field_line: Tint,
    key_edge: Tint,
    divider: Tint,
    hover: Tint,
    chosen_tab: Tint,
    hovered_tab: Tint,
    tab_text: [Color; 2],
}

const DARK: Palette = Palette {
    background: Color { red: 0x20, green: 0x20, blue: 0x20 },
    field: Color { red: 0x1C, green: 0x1C, blue: 0x1C },
    text: WHITE,
    sidebar: Color { red: 0x1B, green: 0x1B, blue: 0x1B },
    card: Color { red: 0x2B, green: 0x2B, blue: 0x2B },
    card_edge: Tint { color: WHITE, opacity: 0x0D },
    well: Color { red: 0x1C, green: 0x1C, blue: 0x1C },
    button: Color { red: 0x37, green: 0x37, blue: 0x37 },
    muted: Color { red: 0xA3, green: 0xA3, blue: 0xA3 },
    label: Color { red: 0xD4, green: 0xD4, blue: 0xD4 },
    segment: Color { red: 0x26, green: 0x37, blue: 0x52 },
    chosen_segment_text: Color { red: 0x93, green: 0xC5, blue: 0xFD },
    segment_text: Color { red: 0xF2, green: 0xF2, blue: 0xF2 },
    warning: Color { red: 0xFF, green: 0x99, blue: 0xA4 },
    key_side: Color { red: 0x4B, green: 0x4B, blue: 0x4B },
    focus: SKY,
    accent: SKY,
    on_knob: NIGHT,
    knob_ring: Color { red: 0x45, green: 0x45, blue: 0x45 },
    switch_off_edge: Color { red: 0x9C, green: 0xA3, blue: 0xAF },
    switch_off_knob: Color { red: 0xD4, green: 0xD4, blue: 0xD4 },
    active_tile: Color { red: 0x33, green: 0x33, blue: 0x33 },
    floating: Tint {
        color: Color { red: 0x18, green: 0x18, blue: 0x18 },
        opacity: 0xE6,
    },
    edge: Tint { color: WHITE, opacity: 0x14 },
    track: Tint { color: WHITE, opacity: 0x47 },
    field_line: Tint { color: WHITE, opacity: 0x73 },
    key_edge: Tint { color: WHITE, opacity: 0x2E },
    divider: Tint { color: WHITE, opacity: 0x14 },
    hover: Tint { color: WHITE, opacity: 0x14 },
    chosen_tab: Tint { color: WHITE, opacity: 0x12 },
    hovered_tab: Tint { color: WHITE, opacity: 0x0A },
    tab_text: [Color { red: 0xE0, green: 0xE0, blue: 0xE0 }, WHITE],
};

const LIGHT: Palette = Palette {
    background: Color { red: 0xF3, green: 0xF3, blue: 0xF3 },
    field: WHITE,
    text: Color { red: 0x1A, green: 0x1A, blue: 0x1A },
    sidebar: Color { red: 0xEB, green: 0xEB, blue: 0xEB },
    card: WHITE,
    card_edge: Tint { color: BLACK, opacity: 0x12 },
    well: Color { red: 0xEA, green: 0xEA, blue: 0xEA },
    button: Color { red: 0xFD, green: 0xFD, blue: 0xFD },
    muted: Color { red: 0x5D, green: 0x5D, blue: 0x5D },
    label: Color { red: 0x3D, green: 0x3D, blue: 0x3D },
    segment: Color { red: 0xD3, green: 0xE3, blue: 0xFF },
    chosen_segment_text: Color { red: 0x1D, green: 0x4E, blue: 0xD8 },
    segment_text: Color { red: 0x3D, green: 0x3D, blue: 0x3D },
    warning: Color { red: 0xC4, green: 0x2B, blue: 0x1C },
    key_side: Color { red: 0xCF, green: 0xCF, blue: 0xCF },
    focus: Color { red: 0x1D, green: 0x4E, blue: 0xD8 },
    accent: NAVY,
    on_knob: WHITE,
    knob_ring: WHITE,
    switch_off_edge: Color { red: 0x8A, green: 0x8A, blue: 0x8A },
    switch_off_knob: Color { red: 0x5D, green: 0x5D, blue: 0x5D },
    active_tile: Color { red: 0xF5, green: 0xF5, blue: 0xF5 },
    floating: Tint { color: WHITE, opacity: 0xE6 },
    edge: Tint { color: BLACK, opacity: 0x1F },
    track: Tint { color: BLACK, opacity: 0x40 },
    field_line: Tint { color: BLACK, opacity: 0x73 },
    key_edge: Tint { color: BLACK, opacity: 0x29 },
    divider: Tint { color: BLACK, opacity: 0x14 },
    hover: Tint { color: BLACK, opacity: 0x0A },
    chosen_tab: Tint { color: BLACK, opacity: 0x0D },
    hovered_tab: Tint { color: BLACK, opacity: 0x06 },
    tab_text: [Color { red: 0x3B, green: 0x3B, blue: 0x3B }, Color { red: 0x1A, green: 0x1A, blue: 0x1A }],
};

const PALETTES: [Palette; 2] = [DARK, LIGHT];
const TAB_ICONS: [Icon; 5] = [icons::SLIDERS, icons::VIEWFINDER, icons::KEYBOARD, icons::SAVE, icons::INFO];
const GLYPHS: [Icon; 5] = [icons::REFRESH, icons::FOLDER, icons::CHECK, icons::VIEWFINDER, icons::TRASH];
const ACTION_ICONS: [Icon; 5] = [icons::COPY, icons::PEN, icons::PIN, icons::FOLDER, icons::TRASH];
const ACTION_ICON_SIZE: i32 = 18;
const RESET_ICON_SIZE: i32 = 16;
const SEARCH_ICON_SIZE: i32 = 16;
const SEARCH_ICON_LEFT: i32 = 11;
const DANGER: [Color; 2] = [Color { red: 0xB3, green: 0x26, blue: 0x1E }, Color { red: 0xC4, green: 0x2B, blue: 0x1C }];
const TAB_PADDING: i32 = 10;
const TAB_ICON_SIZE: i32 = 18;
const TAB_ICON_GAP: i32 = 12;
const PILL: Size = Size { width: 3, height: 16 };
const CARD_RADIUS: f32 = 8.0;
const SWATCH_RADIUS: f32 = 3.0;
const VEIL_INSET: i32 = 1;
const VEIL_OPACITY: u8 = 0x99;
const CONTROL_RADIUS: f32 = 6.0;
const WELL_RADIUS: f32 = 8.0;
const KEY_RADIUS: f32 = 4.0;
const KEY_DEPTH: i32 = 2;
const FOCUS_RADIUS: f32 = 8.0;
const HAIRLINE: f32 = 1.0;
const FOCUS_WIDTH: f32 = 2.0;
const FOCUS_GAP: i32 = 3;
const FIELD_LINE: i32 = 1;
const KNOB_SIZE: i32 = 12;
const KNOB_INSET: i32 = 4;
const SLIDER_DOT_INSETS: [i32; 2] = [4, 3];
const HEADING_TEXT: i32 = 20;
const GROUP_TEXT: i32 = 13;
const GREETING_TEXT: i32 = 26;
const BIG_KEY_RADIUS: f32 = 8.0;
const BIG_KEY_DEPTH: i32 = 3;
const PRIMARY: Color = Color { red: 0x25, green: 0x63, blue: 0xEB };
const PRIMARY_EDGE: Color = Color { red: 0x3B, green: 0x82, blue: 0xF6 };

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
struct Lighting {
    is_hovered: bool,
    is_active: bool,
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
            };

            self.paint_piece(frame, piece, lighting);
        }

        let focused = highlight.focused.and_then(|control| pieces.iter().find(|piece| piece.control == Some(control)));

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
            Look::Well => self.fill(frame, area, WELL_RADIUS, Tint::opaque(palette.well)),
            Look::Divider => self.fill(frame, area, 0.0, palette.divider),
            Look::SideTab(side_tab) => self.paint_side_tab(frame, area, side_tab, is_hovered),
            Look::Text(text, style) => self.paint_text(frame, area, text, *style),
            Look::Segment(label, is_chosen) => self.paint_segment(frame, area, label, *is_chosen, is_hovered),
            Look::Switch(is_on) => self.paint_switch(frame, area, *is_on),
            Look::Slider(quality) => self.paint_slider(frame, area, *quality, is_hovered),
            Look::Button(label) => self.paint_button(frame, area, label, is_hovered),
            Look::GlyphButton(glyph, label) => self.paint_glyph_button(frame, area, (*glyph, label), is_hovered),
            Look::PrimaryButton(glyph, label) => {
                let colors = [[PRIMARY, PRIMARY_EDGE], [PRIMARY_EDGE; 2]][usize::from(is_hovered)];
                self.paint_filled_button(frame, area, (*glyph, label), colors)
            }
            Look::DangerButton(glyph, label) => {
                let colors = [DANGER, [DANGER[1]; 2]][usize::from(is_hovered)];
                self.paint_filled_button(frame, area, (*glyph, label), colors)
            }
            Look::Mark(glyph) => self.paint_glyph(frame, area, *glyph, palette.accent),
            Look::Key(label) => self.paint_key(frame, area, label),
            Look::BigKey(label) => self.paint_big_key(frame, area, label),
            Look::Prompt(label) => self.paint_prompt(frame, area, label),
            Look::Reset => self.paint_reset(frame, area, is_hovered),
            Look::Field => self.paint_field(frame, area),
            Look::SearchField => self.paint_search_field(frame, area),
            Look::Backdrop => self.fill(frame, area, 0.0, Tint::opaque(self.palette.background)),
            Look::ScrollThumb => self.fill(frame, area, area.width() as f32 / 2.0, self.palette.track),
            Look::ActionStrip(_) if lighting.is_active => self.fill(frame, area, 0.0, self.palette.floating),
            Look::ActionStrip(_) => {}
            Look::Tile => self.paint_tile(frame, area, lighting.is_active),
            Look::Thumbnail(index) => self.paint_thumbnail(frame, area, *index),
            Look::CaptureAction(action) => self.paint_capture_action(frame, area, *action, lighting),
            Look::EmptyIcon => self.paint_empty_icon(frame, area),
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

    fn paint_text(&self, frame: &Frame, area: Rect, text: &str, style: TextStyle) {
        let palette = self.palette;
        let (font, color, format) = match style {
            TextStyle::Greeting => {
                (self.heading_fonts.font(self.scale.px(GREETING_TEXT)), palette.text, DT_END_ELLIPSIS)
            }
            TextStyle::Lead => (self.fonts.font(self.scale.px(TITLE_TEXT)), palette.label, DT_END_ELLIPSIS),
            TextStyle::Heading => (self.heading_fonts.font(self.scale.px(HEADING_TEXT)), palette.text, DT_END_ELLIPSIS),
            TextStyle::Group => (self.heading_fonts.font(self.scale.px(GROUP_TEXT)), palette.label, DT_END_ELLIPSIS),
            TextStyle::Title => (self.fonts.font(self.scale.px(TITLE_TEXT)), palette.text, DT_END_ELLIPSIS),
            TextStyle::Small => (self.fonts.font(self.scale.px(SMALL_TEXT)), palette.text, DT_END_ELLIPSIS),
            TextStyle::Hint => (self.fonts.font(self.scale.px(SMALL_TEXT)), palette.muted, DT_END_ELLIPSIS),
            TextStyle::Warning => (self.fonts.font(self.scale.px(SMALL_TEXT)), palette.warning, DT_END_ELLIPSIS),
            TextStyle::Path => (self.fonts.font(self.scale.px(SMALL_TEXT)), palette.muted, DT_PATH_ELLIPSIS),
        };

        write(frame, Written { text, area, font, color: colorref(color), format });
    }

    fn paint_side_tab(&self, frame: &mut Frame, area: Rect, side_tab: &SideTab, is_hovered: bool) {
        match (side_tab.is_chosen, is_hovered) {
            (true, _) => self.paint_chosen_tab(frame, area),
            (false, true) => self.fill(frame, area, CONTROL_RADIUS, self.palette.hovered_tab),
            (false, false) => {}
        }

        let color = self.palette.tab_text[usize::from(side_tab.is_chosen)];
        let icon = self.tab_icon_area(area);
        ChromeCanvas::new(frame, Point::default()).icon(TAB_ICONS[side_tab.tab as usize], icon, Tint::opaque(color));
        let label = Rect {
            left: icon.right + self.scale.px(TAB_ICON_GAP),
            right: area.right - self.scale.px(TAB_PADDING),
            ..area
        };
        let font = self.fonts.font(self.scale.px(TITLE_TEXT));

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

    fn paint_chosen_tab(&self, frame: &mut Frame, area: Rect) {
        self.fill(frame, area, CONTROL_RADIUS, self.palette.chosen_tab);
        let pill = Size {
            width: self.scale.px(PILL.width),
            height: self.scale.px(PILL.height),
        };
        let corner = Point {
            x: area.left,
            y: area.top + (area.height() - pill.height) / 2,
        };
        self.fill(frame, Rect::sized(corner, pill), CIRCLE, Tint::opaque(self.palette.accent));
    }

    fn tab_icon_area(&self, area: Rect) -> Rect {
        let side = self.scale.px(TAB_ICON_SIZE);
        let corner = Point {
            x: area.left + self.scale.px(TAB_PADDING),
            y: area.top + (area.height() - side) / 2,
        };

        Rect::sized(corner, Size { width: side, height: side })
    }

    fn small_centered(&self, frame: &Frame, area: Rect, text: &str, color: Color) {
        let font = self.fonts.font(self.scale.px(SMALL_TEXT));
        write(frame, Written { text, area, font, color: colorref(color), format: DT_CENTER });
    }

    fn paint_segment(&self, frame: &mut Frame, area: Rect, label: &str, is_chosen: bool, is_hovered: bool) {
        let palette = self.palette;

        match (is_chosen, is_hovered) {
            (true, _) => self.fill(frame, area, CONTROL_RADIUS, Tint::opaque(palette.segment)),
            (false, true) => self.fill(frame, area, CONTROL_RADIUS, palette.hover),
            (false, false) => {}
        }

        let ink = [palette.segment_text, palette.chosen_segment_text][usize::from(is_chosen)];
        self.small_centered(frame, area, label, ink);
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

    fn paint_slider(&self, frame: &mut Frame, area: Rect, quality: u8, is_hovered: bool) {
        let track = slider_track(area, self.scale);
        let knob = slider_knob(area, quality, self.scale);
        let reached = Rect { right: (knob.left + knob.right) / 2, ..track };
        let accent = Tint::opaque(self.palette.accent);
        self.fill(frame, track, CIRCLE, self.palette.track);
        self.fill(frame, reached, CIRCLE, accent);
        self.fill(frame, knob, CIRCLE, Tint::opaque(self.palette.knob_ring));
        self.outline(frame, knob, CIRCLE, self.palette.edge);
        let dot = knob.deflated(self.scale.px(SLIDER_DOT_INSETS[usize::from(is_hovered)]));
        self.fill(frame, dot, CIRCLE, accent);
    }

    fn paint_button(&self, frame: &mut Frame, area: Rect, label: &str, is_hovered: bool) {
        self.paint_button_face(frame, area, is_hovered);
        self.small_centered(frame, area, label, self.palette.text);
    }

    fn paint_glyph_button(&self, frame: &mut Frame, area: Rect, face: (Glyph, &str), is_hovered: bool) {
        self.paint_button_face(frame, area, is_hovered);
        self.paint_glyph_and_words(frame, area, face, self.palette.text);
    }

    fn paint_filled_button(&self, frame: &mut Frame, area: Rect, face: (Glyph, &str), [fill, edge]: [Color; 2]) {
        self.fill(frame, area, CONTROL_RADIUS, Tint::opaque(fill));
        self.outline(frame, area, CONTROL_RADIUS, Tint::opaque(edge));
        self.paint_glyph_and_words(frame, area, face, WHITE);
    }

    fn paint_glyph_and_words(&self, frame: &mut Frame, area: Rect, face: (Glyph, &str), color: Color) {
        let (glyph, label) = face;
        let (side, gap) = (self.scale.px(GLYPH_SIZE), self.scale.px(GLYPH_GAP));
        let words = self.fonts.measure(label, self.scale.px(SMALL_TEXT)).width;
        let content = centered(area, Size { width: side + gap + words, height: side });
        let square = Rect { right: content.left + side, ..content };
        let words_area = Rect { left: square.right + gap, right: content.right, ..area };
        self.paint_glyph(frame, square, glyph, color);
        self.small_centered(frame, words_area, label, color);
    }

    fn paint_glyph(&self, frame: &mut Frame, area: Rect, glyph: Glyph, color: Color) {
        ChromeCanvas::new(frame, Point::default()).icon(GLYPHS[glyph as usize], area, Tint::opaque(color));
    }

    fn paint_button_face(&self, frame: &mut Frame, area: Rect, is_hovered: bool) {
        self.fill(frame, area, CONTROL_RADIUS, Tint::opaque(self.palette.button));

        if is_hovered {
            self.fill(frame, area, CONTROL_RADIUS, self.palette.hover);
        }

        self.outline(frame, area, CONTROL_RADIUS, self.palette.edge);
    }

    fn paint_key(&self, frame: &mut Frame, area: Rect, label: &str) {
        let face = Rect { bottom: area.bottom - self.scale.px(KEY_DEPTH), ..area };
        self.fill(frame, area, KEY_RADIUS, Tint::opaque(self.palette.key_side));
        self.fill(frame, face, KEY_RADIUS, Tint::opaque(self.palette.button));
        self.outline(frame, area, KEY_RADIUS, self.palette.key_edge);
        self.small_centered(frame, face, label, self.palette.text);
    }

    fn paint_big_key(&self, frame: &mut Frame, area: Rect, label: &str) {
        let palette = self.palette;
        let face = Rect { bottom: area.bottom - self.scale.px(BIG_KEY_DEPTH), ..area };
        self.fill(frame, area, BIG_KEY_RADIUS, Tint::opaque(palette.key_side));
        self.fill(frame, face, BIG_KEY_RADIUS, Tint::opaque(palette.button));
        self.outline(frame, area, BIG_KEY_RADIUS, palette.key_edge);
        let font = self.heading_fonts.font(self.scale.px(BIG_KEY_TEXT));
        let color = colorref(palette.text);
        write(frame, Written { text: label, area: face, font, color, format: DT_CENTER });
    }

    fn paint_prompt(&self, frame: &mut Frame, area: Rect, label: &str) {
        self.fill(frame, area, KEY_RADIUS, Tint::opaque(self.palette.field));
        self.outline(frame, area, KEY_RADIUS, Tint::opaque(self.palette.accent));
        self.small_centered(frame, area, label, self.palette.text);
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

    fn paint_tile(&self, frame: &mut Frame, area: Rect, is_active: bool) {
        let palette = self.palette;
        self.fill(frame, area, CARD_RADIUS, Tint::opaque([palette.card, palette.active_tile][usize::from(is_active)]));
        let edge = [palette.edge, Tint::opaque(palette.focus)][usize::from(is_active)];
        self.outline(frame, area, CARD_RADIUS, edge);
    }

    fn paint_thumbnail(&self, frame: &mut Frame, area: Rect, index: usize) {
        let radius = self.radius(CARD_RADIUS - HAIRLINE);
        let mut canvas = ChromeCanvas::new(frame, Point::default());
        canvas.fill_rounded_on_top(area, radius, Tint::opaque(self.palette.well));

        let Some(Some(picture)) = self.thumbnails.get(index) else {
            return;
        };

        let size = Size { width: picture.width, height: picture.height };
        canvas.picture_in(picture, centered(area, size).origin(), area, radius);
    }

    fn paint_capture_action(&self, frame: &mut Frame, area: Rect, action: CaptureAction, lighting: Lighting) {
        if !lighting.is_active {
            return;
        }

        if lighting.is_hovered {
            self.fill(frame, area, CONTROL_RADIUS, self.palette.hover);
        }

        let side = self.scale.px(ACTION_ICON_SIZE);
        let (icon, ink) = (centered(area, Size { width: side, height: side }), Tint::opaque(self.palette.text));
        ChromeCanvas::new(frame, Point::default()).icon(ACTION_ICONS[action as usize], icon, ink);
    }

    fn paint_search_field(&self, frame: &mut Frame, area: Rect) {
        self.fill(frame, area, WELL_RADIUS, Tint::opaque(self.palette.field));
        self.outline(frame, area, WELL_RADIUS, self.palette.key_edge);
        let side = self.scale.px(SEARCH_ICON_SIZE);
        let slot = Rect { left: area.left + self.scale.px(SEARCH_ICON_LEFT), ..area };
        let icon = centered(Rect { right: slot.left + side, ..slot }, Size { width: side, height: side });
        ChromeCanvas::new(frame, Point::default()).icon(icons::SEARCH, icon, Tint::opaque(self.palette.muted));
    }

    fn paint_empty_icon(&self, frame: &mut Frame, area: Rect) {
        ChromeCanvas::new(frame, Point::default()).icon(icons::RECENT, area, Tint::opaque(EMPTY_ICON));
    }

    fn paint_field(&self, frame: &mut Frame, area: Rect) {
        self.fill(frame, area, CONTROL_RADIUS, Tint::opaque(self.palette.field));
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
            page::{Filter, Tab},
            settings_page::{About, PageState, client_size, pieces},
        },
        domain::{
            release::UpdateStatus,
            settings::{DEFAULT_JPEG_QUALITY, Settings},
            texts::PORTUGUESE,
        },
        infrastructure::fonts::{CHROME_FACE, HEADING_FACE},
    };

    const DPIS: [i32; 3] = [96, 120, 144];
    pub const READABLE_CONTRAST: f32 = 4.5;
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
        let keycaps =
            [vec!["PrtSc".to_string()], vec!["Shift".into(), "PrtSc".into()], vec!["Alt".into(), "PrtSc".into()]];

        let state = PageState {
            tab,
            settings: &Settings::default(),
            starts_with_windows: false,
            folder: "C:\\Fotos",
            preview: "x.png",
            hotkeys: &keycaps,
            recording: None,
            refusal: None,
            update: UpdateStatus::Unknown,
            about: &About::default(),
        };

        pieces(&state, &PORTUGUESE, scale, fonts)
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
                for ink in [palette.text, palette.muted, palette.warning, palette.tab_text[0]] {
                    assert!(contrast(ink, surface) >= READABLE_CONTRAST, "{ink:?} on {surface:?}");
                }
            }

            let pairs = [
                (palette.label, palette.background),
                (palette.chosen_segment_text, palette.segment),
                (palette.segment_text, palette.well),
                (palette.muted, palette.well),
                (palette.text, palette.active_tile),
                (palette.muted, palette.active_tile),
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

    fn text_area(pieces: &[Piece], text: &str, style: TextStyle) -> Rect {
        let look = Look::Text(text.into(), style);

        pieces.iter().find(|piece| piece.look == look).map(|piece| piece.area).unwrap()
    }

    #[test]
    fn a_tile_size_and_time_stand_on_one_baseline() {
        let (fonts, heading_fonts) = (Fonts::new(CHROME_FACE).unwrap(), Fonts::new(HEADING_FACE).unwrap());
        let settings = Settings::default();
        let captures = [Capture {
            size: "1920 × 1080".into(),
            day: "Hoje".into(),
            time: "14:32".into(),
            is_copy: false,
            text: None,
        }];

        for dpi in DPIS {
            let scale = Scale::from_dpi(dpi);
            let painter = painter_for(scale, &fonts, &heading_fonts);
            let client = captures_page::client_size(scale);
            let frame = Frame::blank(client).unwrap();

            let shelf = Shelf {
                captures: &captures,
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
            let size = text_area(&pieces, "1920 × 1080", TextStyle::Small);
            let saved = text_area(&pieces, "Salva, 14:32", TextStyle::Hint);
            painter.paint_text(&frame, size, "1920 × 1080", TextStyle::Small);
            painter.paint_text(&frame, saved, "Salva, 14:32", TextStyle::Hint);
            let size_ink = ink_rows(&frame, size, [size.left, size.right]);
            let saved_ink = ink_rows(&frame, saved, [saved.left, saved.right]);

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
            let slider = pieces.iter().find(|piece| matches!(piece.look, Look::Slider(_))).unwrap().area;
            painter.paint_slider(&mut frame, slider, DEFAULT_JPEG_QUALITY, false);
            let (track, knob) = (slider_track(slider, scale), slider_knob(slider, DEFAULT_JPEG_QUALITY, scale));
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
