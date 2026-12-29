mod backdrops;
mod cuts;
mod joins;
mod panels;
mod text_card;

pub use text_card::CardFonts;

use std::{cell::RefCell, rc::Rc};

use windows::{
    Win32::{
        Foundation::{COLORREF, RECT},
        Graphics::Gdi::{
            DRAW_TEXT_FORMAT, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
            DrawFocusRect, GetClipBox, HDC, HFONT, RestoreDC, SaveDC, SetBkColor, SetBkMode, SetTextColor,
            SetViewportOrgEx, TRANSPARENT,
        },
    },
    core::Result,
};

use self::panels::{PanelPalette, panel_palette};
use super::floating_window::Surface;
use crate::{
    application::{
        caption::{CaptionAction, CaptionButton, TitleBar, ZOOM},
        chrome::{Chrome, Guide, Label, Loupe, OptionsTitle, ToolbarChrome, ToolbarItem, TypingChrome},
        code_chip::{ChipKind, CodeChip},
        color_panel::{ColorChrome, PickButton, Shades},
        copied_card::{CARD_ACTIONS, CardAction, CopiedCard},
        notice::{KeepButton, Notice, NoticeLook, Sign},
        pill::PillButtons,
        ports::TextMeasure,
        recording::RecordPhase,
        scrolling::{Phase, Preview},
        session::Ending,
        size_form::{FieldBox, FormChrome, SizeBadge},
        video_card::{BADGE_TEXT, RowLook, VideoAction, VideoCard},
    },
    domain::{
        assembly::Seam,
        geometry::{Point, Rect, Scale, Size},
        image::Image,
        settings::ColorFormat,
        shapes::{Backing, Color, EXTRAS, PALETTE, Stroke, Tool},
        toolbar::{BarLook, Button, others_like},
    },
    infrastructure::{
        chrome_canvas::{CIRCLE, ChromeCanvas, Dashes, Tint},
        dark_theme,
        fonts::Fonts,
        frame::Frame,
        gdi::{colorref, draw_text, from_win_rect, win_rect, with_selected},
        icons::{self, GRID, Icon, STROKE_WIDTH},
        light_theme,
        soft_shadow::SoftShadow,
        theme::Theme,
    },
};

const ACCENT: Color = Color { red: 0x3B, green: 0x82, blue: 0xF6 };
const PICKING: Color = Color { red: 0xF9, green: 0x73, blue: 0x16 };
const FAINT_PICKING: Tint = Tint { color: PICKING, opacity: 0x99 };
const PANEL: Color = dark_theme::SURFACE;
const WHITE: Color = Color { red: 0xFF, green: 0xFF, blue: 0xFF };
const BLACK: Color = Color { red: 0x00, green: 0x00, blue: 0x00 };
const PRIMARY: Color = Color { red: 0x25, green: 0x63, blue: 0xEB };
const EDGE: Tint = Tint { color: WHITE, opacity: 0x0A };
const KEY_RADIUS: f32 = 4.0;
const LABEL_RADIUS: f32 = 6.0;
const SHADOW_STEPS: i32 = 6;
const SHADOW: Tint = Tint { color: BLACK, opacity: 0x36 };
const SHADOW_DROP: i32 = 2;
const NO_SHADOW: Tint = Tint { color: BLACK, opacity: 0 };
const PANEL_SHADOW: SoftShadow = SoftShadow { drop: 6, blur: 18, opacity: 0.2 };
const REPORT_MARK: Color = Color { red: 0x22, green: 0xA5, blue: 0x59 };
const HAIRLINE: f32 = 1.0;
const TRACE_WIDTH: i32 = 10;
const TRACE_HEIGHT: i32 = 2;
const MORE_MARK: i32 = 6;
const MORE_MARK_CORNER: Point = Point { x: 2, y: 3 };
const LOST_COLOR_DISTANCE: u32 = 0x60;
const HANDLE_EDGE: f32 = 1.5;
const PULL_HANDLE_RING: f32 = 2.5;
const GRIP_DOT: i32 = 8;
const GRIP_PILL_LENGTH: i32 = 16;
const GRIP_PILL_THICKNESS: i32 = 6;
const GRIP_RING: i32 = 1;
const GRIP_CORNERS: usize = 4;
const GRIP_RINGS: [(f32, Tint); 4] = [
    (2.5, Tint { color: BLACK, opacity: 0x1E }),
    (1.75, Tint { color: BLACK, opacity: 0x22 }),
    (1.0, Tint::opaque(WHITE)),
    (0.0, Tint::opaque(ACCENT)),
];
const SELECTION_SHADOW: Tint = Tint { color: BLACK, opacity: 0x99 };
const SELECTION_LINE: i32 = 1;
const SELECTION_SHADOW_PIXELS: i32 = 1;
const DETECTED_DASH: f32 = 2.0;
const DETECTED_LINE: i32 = 2;
const DETECTED_FILL_OPACITY: u8 = 0x0A;
const OUTLINE_RADIUS: f32 = 4.0;
const PRIVATE: Color = PALETTE[4];
const PRIVATE_OUTLINE_WIDTH: f32 = 1.6;
const PRIVATE_DASH: f32 = 4.0;
const PRIVATE_RADIUS: f32 = 6.0;
const PICKED_OUTLINE_WIDTH: f32 = 2.0;
const GUIDE_WIDTH: f32 = 1.5;
const GUIDE_DASH: f32 = 5.0;
const GUIDE_SHADOW: Tint = Tint { color: BLACK, opacity: 0x80 };
const HOVERED_OUTLINE_WIDTH: f32 = 1.0;
const ICON_SIZE: i32 = 18;
const CARD_TITLE: i32 = 13;
const CARD_TEXT: i32 = 12;
const CARD_RADIUS: f32 = 13.0;
const WELL_RADIUS: f32 = 9.0;
const PICTURE_RADIUS: f32 = 3.0;
const COUNTDOWN_RING: f32 = 25.0;
const COUNTDOWN_WIDTH: f32 = 1.6;
const CARD_CLOSE_ICON: i32 = 12;
const CARD_ICONS: [Icon; 4] = [icons::PEN, icons::PIN, icons::SAVE, icons::CLOSE];
const EXTRA_ICONS: [Icon; EXTRAS.len()] =
    [icons::TWO_HEADS, icons::FILLED, icons::ROUNDED, icons::SQUARE_ENDS, icons::ROUND];
const GLASS_ICONS: [Icon; 2] = [icons::RECTANGLE, icons::ROUND];
const RAINBOW_INSET: f32 = 5.5;
const RAINBOW_GAP: f32 = 1.25;
const COLOR_PANEL_RADIUS: f32 = 10.0;
const COLOR_MARK_SIZE: f32 = 10.0;
const MARK_LINE: f32 = 1.5;
const THUMB_LINE: f32 = 2.0;
const LOUPE_RADIUS: f32 = 8.0;
const ONE_PIXEL: Size = Size { width: 1, height: 1 };
const LOUPE_LINE: i32 = 1;
const LOUPE_LINE_SHARE: u32 = 55;
const LOUPE_SWATCH: i32 = 12;
const LOUPE_SWATCH_RADIUS: f32 = 3.0;
const LOUPE_SWATCH_GAP: i32 = 6;
const CLOSE_HOVER: Color = Color { red: 0xC4, green: 0x2B, blue: 0x1C };
const BADGE: Tint = Tint { color: BLACK, opacity: 0x99 };
const BADGE_RADIUS: f32 = 6.0;
const ROW_ICON: i32 = 15;
const ROW_ICON_GAP: i32 = 7;
const MAIN_FILLS: [Color; 2] = [PRIMARY, ACCENT];
const CANCEL_ICON: i32 = 10;
const CHIP_RADIUS: f32 = 18.0;
const CHIP_QUIET_FILLS: [Tint; 2] = [Tint { color: WHITE, opacity: 0x1F }, Tint { color: WHITE, opacity: 0x33 }];
const CHIP_ICON: Color = PALE_SKY;
const CHIP_EDGE: Tint = Tint { color: WHITE, opacity: 0x1F };
const DOUBT: Color = Color { red: 0xFB, green: 0xBF, blue: 0x24 };
const DOUBT_EDGE: Tint = Tint { color: DOUBT, opacity: 0x8C };
const CAPTION_ICON_SIZE: i32 = 16;
const WINDOW_ICON_SIZE: i32 = 14;
const ZOOM_ICON_SIZE: i32 = 13;
const PILL_ICON_SIZE: i32 = 15;
const ICON_LINE: f32 = 1.6;
const CHECK_LINE: f32 = 2.2;
const CAPTION_LINE: f32 = 1.07;
const CAPTION_PILL: Size = Size { width: 30, height: 28 };
const PRIMARY_HEIGHT: i32 = 26;
const ROUND_HEIGHT: i32 = 28;
const ZOOM_PILL_HEIGHT: i32 = 21;
const ZOOM_PILL_INSET: i32 = 2;
const ZOOM_GROUP_HEIGHT: i32 = 25;
const TIP_RADIUS: f32 = 8.0;
const SKY: Color = Color { red: 0x60, green: 0xA5, blue: 0xFA };
const PALE_SKY: Color = dark_theme::CHOSEN_TEXT;
const DEEP_BLUE: Color = light_theme::CHOSEN_TEXT;
const FORM_RADIUS: f32 = 12.0;
const BOX_RADIUS: f32 = 6.0;
const TRACK_RADIUS: f32 = 7.0;
const SEGMENT_RADIUS: f32 = 5.0;
const CHEVRON_ICON: i32 = 12;
const LOCK_ICON: i32 = 14;
const PICK_ICON: i32 = 15;
const CHEVRON_INSET: i32 = 2;
const BADGE_ICON: Color = dark_theme::LABEL;
const BADGE_HOVER: Color = dark_theme::HOVERED;
const BADGE_DIVIDER: Tint = Tint { color: WHITE, opacity: 0x1A };
const FIELD_FILL: Tint = Tint { color: WHITE, opacity: 0x0F };
const TRACK_FILL: Tint = Tint { color: WHITE, opacity: 0x0D };
const CHOSEN_TEXT_FILL: Tint = Tint { color: ACCENT, opacity: 0x66 };
const CHOSEN_TEXT_INSET: i32 = 6;
const CHOSEN_TEXT_MARGIN: i32 = 2;

struct TitleColors {
    icon: Color,
    title: Color,
    info: Color,
    button: Color,
    zoom: Color,
}

#[derive(Clone, Copy)]
struct DialLook {
    name: Color,
    value: Color,
    track: Color,
    filled: Color,
    knob: Color,
}

struct NotePalette {
    fill: Color,
    edge: Color,
    text: Color,
    done: Color,
    sign: Color,
    pill_edge: Color,
    divider: Color,
    tip: Color,
    tip_edge: Color,
    shadow: SoftShadow,
}

struct FloatingPalette {
    surface: Color,
    quiet: Color,
    edge: Color,
    divider: Color,
    hover: Color,
    icon: Color,
    fills: [Tint; 2],
    more: Color,
    shadow: SoftShadow,
}

struct WindowPalette {
    bar: Color,
    edge: Tint,
    border: Color,
    divider: Color,
    hover: Color,
    chosen_icon: Color,
    titles: [TitleColors; 2],
    frame: Color,
    rail: Color,
    surface: Color,
    text: Color,
    quiet_button: Tint,
    shadow: Tint,
    groove: Color,
    raised: Color,
    chips: [Color; 2],
    dial: Color,
    slab: Color,
    slab_key: Color,
    panel_line: Color,
    link: Color,
    resting: DialLook,
    desk: u32,
    floating: FloatingPalette,
    note: NotePalette,
    column: ToolbarPalette,
    card: CardPalette,
}

struct CardPalette {
    edge: Tint,
    well: Tint,
    ring: Color,
    quiet: [Tint; 2],
    quiet_edge: Tint,
    done: Color,
}

const DARK_CARD: CardPalette = CardPalette {
    edge: Tint::opaque(dark_theme::LINE),
    well: Tint::opaque(dark_theme::SURFACE),
    ring: dark_theme::LINE,
    quiet: [Tint::opaque(dark_theme::RAISED), Tint::opaque(dark_theme::EDGE)],
    quiet_edge: Tint::opaque(dark_theme::EDGE),
    done: rgb(0x86EFAC),
};

const LIGHT_CARD: CardPalette = CardPalette {
    edge: Tint { color: BLACK, opacity: 0x17 },
    well: Tint { color: BLACK, opacity: 0x0A },
    ring: light_theme::LINE,
    quiet: [Tint { color: BLACK, opacity: 0x0F }, Tint { color: BLACK, opacity: 0x18 }],
    quiet_edge: Tint { color: BLACK, opacity: 0x17 },
    done: REPORT_MARK,
};

const NOTE_SHADOW: SoftShadow = SoftShadow { drop: 8, blur: 26, opacity: 0.45 };

const DARK_NOTE: NotePalette = NotePalette {
    fill: dark_theme::SURFACE,
    edge: dark_theme::LINE,
    text: dark_theme::TEXT,
    done: rgb(0x86EFAC),
    sign: PALE_SKY,
    pill_edge: dark_theme::EDGE,
    divider: dark_theme::EDGE,
    tip: dark_theme::SURFACE,
    tip_edge: dark_theme::EDGE,
    shadow: NOTE_SHADOW,
};

const LIGHT_NOTE: NotePalette = NotePalette {
    fill: light_theme::SURFACE,
    edge: light_theme::LINE,
    text: light_theme::TEXT,
    done: REPORT_MARK,
    sign: PRIMARY,
    pill_edge: light_theme::LINE,
    divider: light_theme::LINE,
    tip: dark_theme::SURFACE,
    tip_edge: dark_theme::EDGE,
    shadow: SoftShadow { opacity: 0.2, ..NOTE_SHADOW },
};

const DARK_WINDOW: WindowPalette = WindowPalette {
    bar: dark_theme::GROUND,
    edge: Tint { color: WHITE, opacity: 0x14 },
    border: dark_theme::RAISED,
    divider: dark_theme::LINE,
    hover: dark_theme::HOVERED,
    chosen_icon: PALE_SKY,
    titles: [
        TitleColors {
            icon: dark_theme::DISABLED,
            title: dark_theme::DISABLED,
            info: dark_theme::DISABLED,
            button: dark_theme::DISABLED,
            zoom: dark_theme::DISABLED,
        },
        TitleColors {
            icon: SKY,
            title: dark_theme::TEXT,
            info: dark_theme::MUTED,
            button: dark_theme::LABEL,
            zoom: dark_theme::LABEL,
        },
    ],
    frame: ACCENT,
    rail: dark_theme::GROUND,
    surface: dark_theme::SURFACE,
    text: dark_theme::TEXT,
    quiet_button: Tint { color: WHITE, opacity: 0x1A },
    shadow: Tint { color: BLACK, opacity: 0x4D },
    groove: dark_theme::WELL,
    raised: dark_theme::LIFTED,
    chips: [dark_theme::SURFACE, dark_theme::RAISED],
    dial: dark_theme::LIFTED,
    slab: dark_theme::RAISED,
    slab_key: dark_theme::LABEL,
    panel_line: dark_theme::LINE,
    link: dark_theme::LABEL,
    resting: DialLook {
        name: dark_theme::DIMMED,
        value: dark_theme::DISABLED,
        track: dark_theme::RAISED,
        filled: dark_theme::RAISED_HOVERED,
        knob: dark_theme::KEY_EDGE,
    },
    desk: dark_theme::DESK.opaque(),
    floating: FloatingPalette {
        surface: PANEL,
        quiet: HINT,
        edge: dark_theme::EDGE,
        divider: dark_theme::EDGE,
        hover: dark_theme::HOVERED,
        icon: dark_theme::TEXT,
        fills: CHIP_QUIET_FILLS,
        more: PALE_SKY,
        shadow: SoftShadow { opacity: 0.45, ..PANEL_SHADOW },
    },
    note: DARK_NOTE,
    column: ToolbarPalette {
        panel: dark_theme::GROUND,
        edge: dark_theme::GROUND,
        divider: dark_theme::LINE,
        seam: dark_theme::LINE,
        hover: dark_theme::HOVERED,
        icon: dark_theme::LABEL,
        chosen: dark_theme::CHOSEN,
        chosen_hover: dark_theme::CHOSEN_HOVERED,
        chosen_icon: PALE_SKY,
        ring: PALE_SKY,
        name: dark_theme::MUTED,
        disabled: dark_theme::DISABLED,
        key: dark_theme::RAISED,
        swatch_edge: Tint::opaque(dark_theme::DISABLED),
        ..DARK_TOOLBAR
    },
    card: DARK_CARD,
};

const LIGHT_WINDOW: WindowPalette = WindowPalette {
    bar: light_theme::GROUND,
    edge: Tint { color: BLACK, opacity: 0x17 },
    border: light_theme::LINE,
    divider: light_theme::LINE,
    hover: light_theme::HOVERED,
    chosen_icon: DEEP_BLUE,
    titles: [
        TitleColors {
            icon: light_theme::DISABLED,
            title: light_theme::DISABLED,
            info: light_theme::DISABLED,
            button: light_theme::DISABLED,
            zoom: light_theme::DISABLED,
        },
        TitleColors {
            icon: PRIMARY,
            title: light_theme::TEXT,
            info: light_theme::QUIET,
            button: light_theme::LABEL,
            zoom: light_theme::LABEL,
        },
    ],
    frame: PRIMARY,
    rail: light_theme::GROUND,
    surface: light_theme::SURFACE,
    text: light_theme::TEXT,
    quiet_button: Tint { color: BLACK, opacity: 0x0F },
    shadow: Tint { color: BLACK, opacity: 0x22 },
    groove: light_theme::WELL,
    raised: light_theme::SURFACE,
    chips: [PANEL, dark_theme::RAISED],
    dial: light_theme::KEY_EDGE,
    slab: light_theme::RAISED,
    slab_key: light_theme::MUTED,
    panel_line: light_theme::LINE,
    link: light_theme::LABEL,
    resting: DialLook {
        name: light_theme::DIMMED,
        value: light_theme::DISABLED,
        track: light_theme::LINE,
        filled: light_theme::KEY_EDGE,
        knob: light_theme::DISABLED,
    },
    desk: light_theme::DESK.opaque(),
    floating: FloatingPalette {
        surface: light_theme::SURFACE,
        quiet: light_theme::QUIET,
        edge: light_theme::LINE,
        divider: light_theme::LINE,
        hover: light_theme::HOVERED,
        icon: light_theme::LABEL,
        fills: [Tint { color: BLACK, opacity: 0x0F }, Tint { color: BLACK, opacity: 0x1C }],
        more: light_theme::CHOSEN_TEXT,
        shadow: PANEL_SHADOW,
    },
    note: LIGHT_NOTE,
    column: ToolbarPalette {
        panel: light_theme::GROUND,
        edge: light_theme::GROUND,
        divider: light_theme::LINE,
        seam: light_theme::LINE,
        hover: light_theme::HOVERED,
        icon: light_theme::LABEL,
        chosen: light_theme::CHOSEN,
        chosen_hover: light_theme::CHOSEN_HOVERED,
        chosen_icon: DEEP_BLUE,
        ring: DEEP_BLUE,
        ..LIGHT_TOOLBAR
    },
    card: LIGHT_CARD,
};

const WINDOWS: [WindowPalette; 2] = [DARK_WINDOW, LIGHT_WINDOW];

const PIN_KIND_ICONS: [Icon; 2] = [icons::PIN, icons::SCROLL];
const SEAM_ICONS: [Option<Icon>; 3] = [None, Some(icons::TEAR), Some(icons::DASHED)];
const PIECE_OPACITIES: [u8; 2] = [0x8C, 0xFF];
const PREVIEW_RADIUS: f32 = 10.0;
const NEWEST_FRAME_LINE: f32 = 1.5;
const SCROLL_BAR: Tint = Tint { color: PANEL, opacity: 0xB0 };
const LIGHT_EDGE: Tint = Tint { color: WHITE, opacity: 0x80 };
const LIGHT_EDGE_WIDTH: i32 = 1;
const MAP_FRAME_WIDTH: f32 = 2.0;
const MAP_FRAME_RADIUS: f32 = 3.0;
const MARK_EDGE: f32 = 1.5;
const ROLLING: Color = Color { red: 0xEF, green: 0x44, blue: 0x44 };
const BY_HAND: Color = Color { red: 0xFB, green: 0xBF, blue: 0x24 };
const HINT: Color = dark_theme::MUTED;
const STARTING: Color = Color { red: 0x8A, green: 0x8A, blue: 0x8A };
const DARK_AMBER: Color = Color { red: 0xB4, green: 0x53, blue: 0x09 };
const SCROLL_RINGS: [Color; 4] = [ACCENT, ROLLING, ROLLING, ROLLING];
const RECORD_RINGS: [Color; 3] = [ACCENT, STARTING, ROLLING];

struct ToolbarPalette {
    panel: Color,
    edge: Color,
    divider: Color,
    seam: Color,
    hover: Color,
    icon: Color,
    chosen: Color,
    chosen_hover: Color,
    chosen_icon: Color,
    ring: Color,
    disabled: Color,
    name: Color,
    key: Color,
    key_text: Color,
    delete: Color,
    swatch_edge: Tint,
}

const DARK_TOOLBAR: ToolbarPalette = ToolbarPalette {
    panel: PANEL,
    edge: dark_theme::EDGE,
    divider: dark_theme::EDGE,
    seam: dark_theme::LINE,
    hover: dark_theme::HOVERED,
    icon: dark_theme::TEXT,
    chosen: dark_theme::CHOSEN,
    chosen_hover: dark_theme::CHOSEN_HOVERED,
    chosen_icon: dark_theme::CHOSEN_TEXT,
    ring: WHITE,
    disabled: dark_theme::DISABLED,
    name: dark_theme::MUTED,
    key: dark_theme::RAISED,
    key_text: dark_theme::LABEL,
    delete: dark_theme::DELETING,
    swatch_edge: Tint { color: WHITE, opacity: 0x4D },
};

const LIGHT_TOOLBAR: ToolbarPalette = ToolbarPalette {
    panel: light_theme::FLOATING,
    edge: light_theme::EDGE,
    divider: light_theme::EDGE,
    seam: light_theme::LINE,
    hover: light_theme::HOVERED,
    icon: light_theme::TEXT,
    chosen: light_theme::CHOSEN,
    chosen_hover: light_theme::CHOSEN_HOVERED,
    chosen_icon: light_theme::CHOSEN_TEXT,
    ring: light_theme::TEXT,
    disabled: light_theme::DISABLED,
    name: light_theme::MUTED,
    key: light_theme::RAISED,
    key_text: light_theme::LABEL,
    delete: light_theme::DELETING,
    swatch_edge: Tint { color: BLACK, opacity: 0x33 },
};

pub const fn rgb(hex: u32) -> Color {
    Color {
        red: (hex >> 16) as u8,
        green: (hex >> 8) as u8,
        blue: hex as u8,
    }
}

const TOOLBARS: [ToolbarPalette; 2] = [DARK_TOOLBAR, LIGHT_TOOLBAR];

pub struct ChromePainter {
    fonts: Rc<Fonts>,
    name_fonts: Rc<Fonts>,
    scale: Scale,
    toolbar: &'static ToolbarPalette,
    window: &'static WindowPalette,
    panel: &'static PanelPalette,
    drawn_toolbar: RefCell<Option<DrawnToolbar>>,
    color_format: ColorFormat,
}

struct BarPainter<'a> {
    scale: Scale,
    fonts: &'a Fonts,
    colors: &'static ToolbarPalette,
    shape: &'static BarShape,
}

struct BarShape {
    panel_radius: f32,
    fill_radius: f32,
    button_inset: i32,
    option_inset: i32,
    icon: i32,
    small_icon: i32,
    icon_line: f32,
    swatch: f32,
    rainbow: f32,
    ring_gap: f32,
    ring_width: f32,
    size_dots: [f32; 3],
    has_size_edges: bool,
    trace_bottom: i32,
    foot: i32,
    has_more_marks: bool,
    is_ringed: fn(Button) -> bool,
}

const FLOATING: BarShape = BarShape {
    panel_radius: 14.0,
    fill_radius: CIRCLE,
    button_inset: 2,
    option_inset: 1,
    icon: ICON_SIZE,
    small_icon: ICON_SIZE,
    icon_line: STROKE_WIDTH,
    swatch: 14.0,
    rainbow: 15.5,
    ring_gap: 3.5,
    ring_width: 1.5,
    size_dots: [4.0, 7.0, 10.0],
    has_size_edges: true,
    trace_bottom: 3,
    foot: 0,
    has_more_marks: false,
    is_ringed: |button| matches!(button, Button::Color(_) | Button::AnyColor | Button::Size(_)),
};

const COLUMN: BarShape = BarShape {
    panel_radius: 0.0,
    fill_radius: 8.0,
    button_inset: 0,
    option_inset: 0,
    icon: 18,
    small_icon: 15,
    icon_line: ICON_LINE,
    swatch: 17.0,
    rainbow: 17.0,
    ring_gap: 3.5,
    ring_width: 1.5,
    size_dots: [5.0, 8.0, 11.0],
    has_size_edges: false,
    trace_bottom: 1,
    foot: 3,
    has_more_marks: true,
    is_ringed: |button| matches!(button, Button::Color(_) | Button::AnyColor),
};

struct DrawnToolbar {
    look: ToolbarChrome,
    picture: Frame,
}

impl ChromePainter {
    pub fn new(fonts: Rc<Fonts>, scale: Scale, theme: Theme) -> ChromePainter {
        ChromePainter {
            name_fonts: Rc::clone(&fonts),
            fonts,
            scale,
            toolbar: &TOOLBARS[theme as usize],
            window: &WINDOWS[theme as usize],
            panel: panel_palette(theme),
            drawn_toolbar: RefCell::new(None),
            color_format: ColorFormat::default(),
        }
    }

    pub fn draw_at(&mut self, scale: Scale) {
        if scale != self.scale {
            self.scale = scale;
            self.drawn_toolbar.take();
        }
    }

    pub fn writing_colors_as(self, color_format: ColorFormat) -> ChromePainter {
        ChromePainter { color_format, ..self }
    }

    pub fn writing_names_with(self, name_fonts: Rc<Fonts>) -> ChromePainter {
        ChromePainter { name_fonts, ..self }
    }

    pub fn paint(&self, scene: &mut Frame, origin: Point, chrome: &Chrome) {
        let dc = scene.dc();
        with_viewport(dc, origin, || self.paint_parts(dc, &mut ChromeCanvas::new(scene, origin), chrome));
    }

    pub fn paint_loupe(&self, scene: &mut Frame, origin: Point, loupe: &Loupe, screen: &Frame) {
        let radius = self.scale.exact_px(LOUPE_RADIUS);
        let frame = (loupe.view.left - loupe.panel.left) as f32;
        let picked = screen.pixel(loupe.pixel).unwrap_or_default();
        ChromeCanvas::new(scene, origin).fill_rounded(loupe.panel, radius, Tint::opaque(PANEL));
        let corners = self.corners_of_the_frame(scene, origin, loupe.view);
        scene.magnify(screen, loupe.source, loupe.view, origin);

        for (at, pixel) in corners {
            repaint_visible(scene, origin, Rect::sized(at, ONE_PIXEL), |_| pixel);
        }

        self.mark_the_middle(scene, origin, loupe, picked);

        let mut canvas = ChromeCanvas::new(scene, origin);
        canvas.outline_rounded(loupe.panel, radius, Tint::opaque(dark_theme::EDGE), frame);
        self.paint_picked_color(scene, origin, loupe, Color::from_bgra(picked));
    }

    fn corners_of_the_frame(&self, scene: &Frame, origin: Point, view: Rect) -> Vec<(Point, u32)> {
        let side = self.scale.px(LOUPE_LINE);
        let columns = (view.left..view.left + side).chain(view.right - side..view.right);
        let points = columns.flat_map(|x| (view.top..view.top + side).map(move |y| Point { x, y }));
        let to_scene = Point { x: -origin.x, y: -origin.y };

        points.filter_map(|at| Some((at, scene.pixel(at.translated(to_scene))?))).collect()
    }

    fn code_fonts(&self) -> &Fonts {
        [&self.name_fonts, &self.fonts][usize::from(self.color_format == ColorFormat::Hsl)]
    }

    fn mark_the_middle(&self, scene: &mut Frame, origin: Point, loupe: &Loupe, picked: u32) {
        let (cell, line) = (loupe.picked_cell, self.scale.px(LOUPE_LINE));
        let inset = (cell.width() - line) / 2;
        let row = Rect {
            top: cell.top + inset,
            bottom: cell.top + inset + line,
            ..loupe.view
        };
        let column = Rect {
            left: cell.left + inset,
            right: cell.left + inset + line,
            ..loupe.view
        };
        let rings = [(cell.inflated(2 * line), PANEL.opaque()), (cell.inflated(line), WHITE.opaque()), (cell, picked)];

        for area in [row, column] {
            repaint_visible(scene, origin, area, crossed);
        }

        for (area, pixel) in rings {
            repaint_visible(scene, origin, area, |_| pixel);
        }
    }

    fn paint_picked_color(&self, scene: &mut Frame, origin: Point, loupe: &Loupe, picked: Color) {
        let code = self.color_format.write(picked);
        let (side, gap) = (self.scale.px(LOUPE_SWATCH), self.scale.px(LOUPE_SWATCH_GAP));
        let fonts = self.code_fonts();
        let width = side + gap + fonts.measure(&code, loupe.code_height).width;
        let group = centered(loupe.code, Size { width, height: side });
        let swatch = Rect { right: group.left + side, ..group };
        let (radius, edge) = (self.scale.exact_px(LOUPE_SWATCH_RADIUS), self.scale.px(LOUPE_LINE));

        let mut canvas = ChromeCanvas::new(scene, origin);
        canvas.fill_rounded(swatch, radius, Tint::opaque(dark_theme::DISABLED));
        canvas.fill_rounded(swatch.inflated(-edge), radius - edge as f32, Tint::opaque(picked));

        let dc = scene.dc();
        let words = Rect { left: swatch.right + gap, ..loupe.code };

        with_viewport(dc, origin, || {
            write_left(dc, &code, words, fonts.font(loupe.code_height), colorref(WHITE));
            write_centered(
                dc,
                &loupe.position.text,
                loupe.position.area,
                self.font_of(&loupe.position),
                colorref(dark_theme::MUTED),
            );
        });
    }

    pub fn paint_colors(&self, scene: &mut Frame, origin: Point, colors: &ColorChrome) {
        let dc = scene.dc();
        with_viewport(dc, origin, || self.paint_color_panel(dc, &mut ChromeCanvas::new(scene, origin), colors));
    }

    pub fn desk(&self) -> u32 {
        self.window.desk
    }

    pub fn paint_notice(&self, scene: &mut Frame, origin: Point, notice: &Notice) {
        match notice.look {
            NoticeLook::Plain => {
                self.paint_notice_pill(scene, origin, notice.area);
                self.write_notice(scene, origin, &notice.words, notice.area);
            }
            NoticeLook::Floating => self.paint_floating_notice(scene, origin, notice),
        }
    }

    fn paint_floating_notice(&self, scene: &mut Frame, origin: Point, notice: &Notice) {
        let (colors, dc) = (&self.window.note, scene.dc());
        let shade = shade_around(notice.area, CIRCLE, colors.shadow.scaled(self.scale));
        let mut canvas = ChromeCanvas::new(scene, origin);
        shade.iter().for_each(|(shade, corner)| canvas.blend(shade, *corner));
        canvas.fill_rounded(notice.area, CIRCLE, Tint::opaque(colors.fill));
        canvas.outline_rounded(notice.area, CIRCLE, Tint::opaque(colors.edge), self.scale.exact_px(HAIRLINE));

        if let Some((sign, area)) = notice.sign {
            let (icon, color, line) = match sign {
                Sign::Done => (icons::CHECK, colors.done, CHECK_LINE),
                Sign::Pen => (icons::PEN, colors.sign, ICON_LINE),
                Sign::Strip => (icons::STRIP, colors.sign, ICON_LINE),
            };
            paint_lined(&mut canvas, (icon, line), area, Tint::opaque(color));
        }

        with_viewport(dc, origin, || {
            self.write_left_of(dc, &notice.words, colors.text);
            notice.button.iter().for_each(|button| self.paint_keep_button(dc, &mut canvas, button));
        });
    }

    fn paint_keep_button(&self, dc: HDC, canvas: &mut ChromeCanvas, button: &KeepButton) {
        self.fill_primary(canvas, button.area, button.is_hovered);
        let icon = [icons::COPY, icons::SAVE][usize::from(button.ending == Ending::Save)];
        paint_lined(canvas, (icon, ICON_LINE), button.icon, Tint::opaque(WHITE));
        self.write_left_of(dc, &button.words, WHITE);
    }

    fn fill_primary(&self, canvas: &mut ChromeCanvas, area: Rect, is_hovered: bool) {
        canvas.fill_rounded(area, CIRCLE, Tint::opaque([PRIMARY, ACCENT][usize::from(is_hovered)]));
        canvas.outline_rounded(area, CIRCLE, Tint::opaque(ACCENT), self.scale.exact_px(HAIRLINE));
    }

    fn write_left_of(&self, dc: HDC, label: &Label, color: Color) {
        write_left(dc, &label.text, label.area, self.font_of(label), colorref(color));
    }

    fn paint_notice_pill(&self, scene: &mut Frame, origin: Point, area: Rect) {
        let mut canvas = ChromeCanvas::new(scene, origin);
        self.cast_shadow(&mut canvas, area, CIRCLE);
        canvas.fill_rounded(area.inflated(LIGHT_EDGE_WIDTH), CIRCLE, self.window.edge);
        canvas.fill_rounded(area, CIRCLE, Tint::opaque(self.window.floating.surface));
    }

    fn write_notice(&self, scene: &Frame, origin: Point, notice: &Label, area: Rect) {
        let dc = scene.dc();
        let font = self.fonts.font(notice.text_height);

        with_viewport(dc, origin, || write_centered(dc, &notice.text, area, font, colorref(self.window.text)));
    }

    fn cast_shadow(&self, canvas: &mut ChromeCanvas, area: Rect, radius: f32) {
        let below = area.translated(Point { x: 0, y: self.scale.px(SHADOW_DROP) });
        let covered = area.deflated(radius.min(area.width().max(area.height()) as f32).ceil() as i32 + 1);
        let hidden = covered.intersection(below).unwrap_or_default();
        let steps = self.scale.px(SHADOW_STEPS);
        let tint = SHADOW.split_over(steps);

        for step in 1..=steps {
            canvas.fill_around(below.inflated(step), radius + step as f32, tint, hidden);
        }
    }

    pub fn paint_scroll_bar(&self, scene: &mut Frame, origin: Point, bar: Rect) {
        let mut canvas = ChromeCanvas::new(scene, origin);
        fill_with_light_edge(&mut canvas, bar, bar.width().min(bar.height()) as f32 / 2.0, SCROLL_BAR);
    }

    pub fn paint_window_bar(&self, scene: &mut Frame, origin: Point, bar: &TitleBar) {
        let dc = scene.dc();
        let mut canvas = ChromeCanvas::new(scene, origin);

        with_viewport(dc, origin, || self.paint_title_bar(dc, &mut canvas, bar));
    }

    fn paint_title_bar(&self, dc: HDC, canvas: &mut ChromeCanvas, bar: &TitleBar) {
        canvas.fill_rounded(bar.area, 0.0, Tint::opaque(self.window.bar));
        let colors = &self.window.titles[usize::from(bar.is_active)];
        canvas.icon(PIN_KIND_ICONS[bar.kind.index()], bar.icon, Tint::opaque(colors.icon));
        let labels = [(&bar.title, colors.title), (&bar.info, colors.info)];
        let shown = labels.into_iter().filter_map(|(label, color)| label.as_ref().map(|label| (label, color)));

        for (label, color) in shown {
            write_left(dc, &label.text, label.area, self.fonts.font(label.text_height), colorref(color));
        }

        for divider in &bar.dividers {
            canvas.fill_rounded(*divider, 0.0, Tint::opaque(self.window.divider));
        }

        self.paint_zoom_group(canvas, &bar.buttons);

        for button in &bar.buttons {
            self.paint_caption_button(dc, canvas, button, colors);
        }

        if let Some(tip) = &bar.tip {
            self.write_editor_tip(dc, canvas, tip);
        }
    }

    pub fn paint_pill(&self, scene: &mut Frame, pill: &PillButtons) {
        let mut canvas = ChromeCanvas::new(scene, pill.panel.origin());
        let colors = &self.window.note;
        canvas.fill_rounded(pill.panel, CIRCLE, Tint::opaque(colors.fill));
        canvas.outline_rounded(pill.panel, CIRCLE, Tint::opaque(colors.pill_edge), self.scale.exact_px(HAIRLINE));
        canvas.fill_rounded(pill.divider, 0.0, Tint::opaque(colors.divider));
        pill.buttons.iter().for_each(|button| self.paint_pill_button(&mut canvas, button));
    }

    pub fn pill_surface(&self, pill: Rect) -> Surface {
        Surface {
            area: pill,
            radius: pill.height() as f32 / 2.0,
            shadow: NO_SHADOW,
            scale: self.scale,
        }
    }

    pub fn notice_surface(&self, notice: Rect) -> Surface {
        Surface { shadow: self.window.shadow, ..self.pill_surface(notice) }
    }

    pub fn tip_surface(&self, tip: Rect) -> Surface {
        Surface {
            radius: self.scale.exact_px(TIP_RADIUS),
            ..self.pill_surface(tip)
        }
    }

    pub fn shade_of(&self, panel: Rect, radius: f32) -> Result<(Frame, Point)> {
        shade_around(panel, radius, self.window.floating.shadow.scaled(self.scale))
    }

    fn paint_pill_button(&self, canvas: &mut ChromeCanvas, button: &CaptionButton) {
        let colors = &self.window.floating;

        let (background, icon_color) = match (button.action, button.is_hovered) {
            (CaptionAction::Close, true) => (Some(CLOSE_HOVER), WHITE),
            (_, true) => (Some(colors.hover), colors.icon),
            (_, false) => (None, colors.icon),
        };

        background.iter().for_each(|color| canvas.fill_rounded(button.area, CIRCLE, Tint::opaque(*color)));

        self.paint_caption_icon(canvas, button, (PILL_ICON_SIZE, icon_color));
    }

    fn paint_zoom_group(&self, canvas: &mut ChromeCanvas, buttons: &[CaptionButton]) {
        let zoom = buttons.iter().filter(|button| ZOOM.contains(&button.action)).map(|button| button.area);

        let Some(group) = zoom.reduce(|one, other| one.union(other)) else {
            return;
        };

        let size = Size {
            width: group.width(),
            height: self.scale.px(ZOOM_GROUP_HEIGHT),
        };
        let edge = Tint::opaque(self.window.divider);

        canvas.outline_rounded(centered(group, size), CIRCLE, edge, self.scale.exact_px(HAIRLINE));
    }

    fn caption_fill(&self, button: &CaptionButton) -> Rect {
        let is_window_button = matches!(
            button.action,
            CaptionAction::Minimize | CaptionAction::Maximize | CaptionAction::Restore | CaptionAction::Close
        );

        if is_window_button {
            return button.area;
        }

        let (width, height) = match (button.is_primary, &button.text) {
            (true, Some(_)) => (button.area.width(), PRIMARY_HEIGHT),
            (true, None) => (button.area.width(), ROUND_HEIGHT),
            _ if ZOOM.contains(&button.action) => {
                (button.area.width() - 2 * self.scale.px(ZOOM_PILL_INSET), ZOOM_PILL_HEIGHT)
            }
            _ => (self.scale.px(CAPTION_PILL.width).min(button.area.width()), CAPTION_PILL.height),
        };

        centered(button.area, Size { width, height: self.scale.px(height) })
    }

    fn paint_caption_button(&self, dc: HDC, canvas: &mut ChromeCanvas, button: &CaptionButton, colors: &TitleColors) {
        let still = [colors.button, colors.zoom][usize::from(ZOOM.contains(&button.action))];

        let (background, color) = match (button.action, button.is_hovered) {
            _ if button.is_primary => (None, WHITE),
            (CaptionAction::Close, true) => (Some(CLOSE_HOVER), WHITE),
            (_, true) => (Some(self.window.hover), colors.title),
            (_, false) => (None, still),
        };

        if button.is_primary {
            self.fill_primary(canvas, self.caption_fill(button), button.is_hovered);
        }

        if let Some(background) = background {
            let area = self.caption_fill(button);
            let radius = [CIRCLE, 0.0][usize::from(area == button.area)];
            canvas.fill_rounded(area, radius, Tint::opaque(background));
        }

        if let Some(text) = &button.text {
            write_centered(dc, &text.text, text.area, self.fonts.font(text.text_height), colorref(color));
        }

        self.paint_caption_icon(canvas, button, (caption_icon_size(button), color));
    }

    fn paint_caption_icon(&self, canvas: &mut ChromeCanvas, button: &CaptionButton, (size, color): (i32, Color)) {
        let done = [self.window.note.done, WHITE][usize::from(button.is_primary)];

        let shown = match button.is_done {
            true => Some((icons::CHECK, done, CHECK_LINE)),
            false => caption_icon(button.action).map(|icon| (icon, color, ICON_LINE)),
        };

        if let Some((icon, color, line)) = shown {
            let area = centered_square(button.area, self.scale.px(size));
            paint_lined(canvas, (icon, line), area, Tint::opaque(color));
        }
    }

    pub fn paint_rail(&self, scene: &mut Frame, origin: Point, rail: Rect) {
        let edge = Rect { right: rail.left + HAIRLINE as i32, ..rail };
        let mut canvas = ChromeCanvas::new(scene, origin);
        canvas.fill_rounded(rail, 0.0, Tint::opaque(self.window.rail));
        canvas.fill_rounded(edge, 0.0, Tint::opaque(self.window.panel_line));
    }

    pub fn paint_map_page(&self, scene: &mut Frame, origin: Point, page: Rect) {
        let edge = self.scale.exact_px(HAIRLINE);
        ChromeCanvas::new(scene, origin).outline_rounded(page.inflated(LIGHT_EDGE_WIDTH), 0.0, self.window.edge, edge);
    }

    pub fn paint_shown_part(&self, scene: &mut Frame, origin: Point, part: Option<Rect>) {
        let Some(part) = part else {
            return;
        };

        let (radius, frame) = (self.scale.exact_px(MAP_FRAME_RADIUS), self.window.frame);
        let mut canvas = ChromeCanvas::new(scene, origin);
        canvas.outline_rounded(part, radius, Tint::opaque(frame), self.scale.exact_px(MAP_FRAME_WIDTH));
    }

    pub fn paint_mark(&self, scene: &mut Frame, origin: Point, dot: Rect, color: Option<Color>) {
        let diameter = dot.width() as f32;
        let mut canvas = ChromeCanvas::new(scene, origin);
        canvas.fill_circle(dot, diameter + 2.0 * self.scale.exact_px(MARK_EDGE), Tint::opaque(self.window.rail));
        canvas.fill_circle(dot, diameter, Tint::opaque(color.unwrap_or(WHITE)));
    }

    pub fn floating_shadow(&self) -> Tint {
        self.window.shadow
    }

    pub fn card_radius(&self) -> f32 {
        self.scale.exact_px(CARD_RADIUS)
    }

    pub fn preview_radius(&self) -> f32 {
        self.scale.exact_px(PREVIEW_RADIUS)
    }

    pub fn paint_scroll_preview(&self, scene: &mut Frame, preview: &Preview, picture_at: Point) {
        let whole = Rect::sized(Point::default(), scene.size());
        let mut canvas = ChromeCanvas::new(scene, Point::default());
        let radius = self.preview_radius();
        canvas.fill_rounded(whole, radius, Tint::opaque(self.window.surface));
        canvas.outline_rounded(whole, radius, self.window.edge, self.scale.exact_px(HAIRLINE));
        canvas.picture(&preview.picture, picture_at, 0.0);
        let newest = preview.current.translated(picture_at);
        canvas.outline_rounded(
            newest,
            0.0,
            Tint::opaque(self.window.chosen_icon),
            self.scale.exact_px(NEWEST_FRAME_LINE),
        );
    }

    pub fn paint_copied_card(&self, scene: &mut Frame, card: &CopiedCard, preview: &Image) {
        let dc = scene.dc();
        let whole = Rect::sized(Point::default(), card.size());
        let mut canvas = ChromeCanvas::new(scene, Point::default());
        self.paint_card_body(&mut canvas, whole, card.preview());
        self.paint_card_picture(&mut canvas, card.picture(), preview);
        CARD_ACTIONS.into_iter().for_each(|action| self.paint_card_button(&mut canvas, card, action));
        self.paint_countdown(&mut canvas, card.button(CardAction::Close), card.time_left());

        with_viewport(dc, Point::default(), || self.write_card_labels(dc, &card.labels()));
    }

    pub fn paint_video_card(&self, scene: &mut Frame, card: &VideoCard, preview: &Image) {
        let dc = scene.dc();
        let whole = Rect::sized(Point::default(), card.size());
        let mut canvas = ChromeCanvas::new(scene, Point::default());
        self.paint_card_body(&mut canvas, whole, card.preview());
        self.paint_card_picture(&mut canvas, card.picture(), preview);
        canvas.fill_rounded(card.badge(), self.scale.exact_px(BADGE_RADIUS), BADGE);
        card.icon_buttons()
            .into_iter()
            .for_each(|(action, area)| self.paint_video_icon(&mut canvas, card, action, area));
        self.paint_video_progress(&mut canvas, card);
        let rows = card.row_buttons();
        let placed: Vec<RowPlacement> =
            rows.iter().map(|(action, area)| self.place_row(card, *action, *area)).collect();
        placed.iter().for_each(|row| self.paint_video_row(&mut canvas, card, row));
        card.check_mark().iter().for_each(|mark| {
            canvas.icon(icons::CHECK, *mark, Tint::opaque(self.window.card.done));
        });

        with_viewport(dc, Point::default(), || {
            self.write_card_labels(dc, &card.labels());
            let badge_font = self.fonts.font(self.scale.px(BADGE_TEXT));
            write_centered(dc, &card.clock(), card.badge(), badge_font, colorref(WHITE));
            let font = self.fonts.font(self.scale.px(CARD_TITLE));

            if let Some((bar, _)) = card.progress() {
                write_centered(dc, &card.progress_text(), bar, font, colorref(self.window.text));
            }

            for row in placed.iter().filter(|row| !row.label.is_empty()) {
                let ink = self.row_ink(card, row.action);
                write_left(dc, row.label, row.text, font, colorref(ink));
            }
        });
    }

    fn paint_card_body(&self, canvas: &mut ChromeCanvas, whole: Rect, well: Rect) {
        let colors = &self.window.card;
        canvas.fill_rounded(whole, 0.0, Tint::opaque(self.window.surface));
        canvas.outline_rounded(whole, self.card_radius(), colors.edge, self.scale.exact_px(HAIRLINE));
        canvas.fill_rounded(well, self.scale.exact_px(WELL_RADIUS), colors.well);
    }

    fn paint_card_picture(&self, canvas: &mut ChromeCanvas, area: Rect, preview: &Image) {
        let radius = self.scale.exact_px(PICTURE_RADIUS);
        canvas.picture(preview, area.origin(), radius);
        canvas.outline_rounded(area, radius, self.window.edge, self.scale.exact_px(HAIRLINE));
    }

    fn write_card_labels(&self, dc: HDC, labels: &[(String, Rect); 2]) {
        let looks = [(CARD_TITLE, self.window.text), (CARD_TEXT, self.window.titles[1].info)];

        for ((text, area), (size, color)) in labels.iter().zip(looks) {
            write_shortened(dc, text, *area, self.fonts.font(self.scale.px(size)), colorref(color));
        }
    }

    fn paint_video_icon(&self, canvas: &mut ChromeCanvas, card: &VideoCard, action: VideoAction, area: Rect) {
        let colors = &self.window.titles[1];
        let is_hovered = card.hovered() == Some(action);

        let (background, ink) = match (action, is_hovered) {
            (VideoAction::Close, true) => (Some(CLOSE_HOVER), WHITE),
            (_, true) => (Some(self.window.hover), colors.title),
            (_, false) => (None, colors.button),
        };

        background.iter().for_each(|color| canvas.fill_rounded(area, CIRCLE, Tint::opaque(*color)));
        let (icon, side) = match action {
            VideoAction::Close => (icons::CLOSE, CARD_CLOSE_ICON),
            _ => (icons::FOLDER, CAPTION_ICON_SIZE),
        };
        canvas.icon_lined(
            icon,
            centered_square(area, self.scale.px(side)),
            Tint::opaque(ink),
            self.scale.exact_px(CAPTION_LINE),
        );

        if action == VideoAction::Close {
            self.paint_countdown(canvas, area, card.time_left());
        }
    }

    fn paint_video_progress(&self, canvas: &mut ChromeCanvas, card: &VideoCard) {
        let Some((bar, done)) = card.progress() else {
            return;
        };

        canvas.fill_rounded(bar, CIRCLE, self.window.card.quiet[0]);
        let filled = Rect {
            right: bar.left + (bar.width() as f32 * done).round() as i32,
            ..bar
        };

        if filled.width() > 0 {
            canvas.fill_rounded(filled, CIRCLE, Tint::opaque(ACCENT));
        }
    }

    fn place_row(&self, card: &VideoCard, action: VideoAction, area: Rect) -> RowPlacement {
        let label = card.row_label(action);
        let icon = match action {
            VideoAction::Edit => Some((icons::PEN, self.scale.px(ROW_ICON))),
            VideoAction::CopyOriginal => Some((icons::COPY, self.scale.px(ROW_ICON))),
            VideoAction::Retry => Some((icons::REFRESH, self.scale.px(ROW_ICON))),
            VideoAction::Cancel => Some((icons::CLOSE, self.scale.px(CANCEL_ICON))),
            _ => None,
        };
        let text_width = [self.fonts.measure(label, self.scale.px(CARD_TITLE)).width, 0][usize::from(label.is_empty())];
        let gap = [0, self.scale.px(ROW_ICON_GAP)][usize::from(icon.is_some() && !label.is_empty())];
        let icon_width = icon.map_or(0, |(_, side)| side);
        let left = area.center().x - (icon_width + gap + text_width) / 2;
        let icon_area = icon.map(|(icon, side)| {
            (icon, Rect::sized(Point { x: left, y: area.center().y - side / 2 }, Size { width: side, height: side }))
        });

        RowPlacement {
            action,
            area,
            label,
            icon: icon_area,
            text: Rect { left: left + icon_width + gap, right: area.right, ..area },
        }
    }

    fn paint_video_row(&self, canvas: &mut ChromeCanvas, card: &VideoCard, row: &RowPlacement) {
        let hovered = usize::from(card.hovered() == Some(row.action));
        let colors = &self.window.card;

        let (fill, edge) = match card.row_look(row.action) {
            RowLook::Primary => (Tint::opaque(MAIN_FILLS[hovered]), Tint::opaque(ACCENT)),
            RowLook::Quiet => (colors.quiet[hovered], colors.quiet_edge),
            RowLook::Dimmed => (colors.quiet[0], colors.quiet_edge),
        };

        canvas.fill_rounded(row.area, CIRCLE, fill);
        canvas.outline_rounded(row.area, CIRCLE, edge, self.scale.exact_px(HAIRLINE));

        if let Some((icon, area)) = row.icon {
            let ink = self.row_ink(card, row.action);
            canvas.icon_lined(icon, area, Tint::opaque(ink), self.scale.exact_px(CAPTION_LINE));
        }
    }

    fn row_ink(&self, card: &VideoCard, action: VideoAction) -> Color {
        match card.row_look(action) {
            RowLook::Primary => WHITE,
            RowLook::Quiet => self.window.text,
            RowLook::Dimmed => self.window.titles[1].info,
        }
    }

    fn paint_card_button(&self, canvas: &mut ChromeCanvas, card: &CopiedCard, action: CardAction) {
        let (area, colors) = (card.button(action), &self.window.titles[1]);
        let is_hovered = card.hovered() == Some(action);

        let (background, ink) = match (action, is_hovered) {
            (CardAction::Close, true) => (Some(CLOSE_HOVER), WHITE),
            (_, true) => (Some(self.window.hover), colors.title),
            (_, false) => (None, colors.button),
        };

        background.iter().for_each(|color| canvas.fill_rounded(area, CIRCLE, Tint::opaque(*color)));
        let side = [CAPTION_ICON_SIZE, CARD_CLOSE_ICON][usize::from(action == CardAction::Close)];
        let icon_area = centered_square(area, self.scale.px(side));
        canvas.icon_lined(CARD_ICONS[action as usize], icon_area, Tint::opaque(ink), self.scale.exact_px(CAPTION_LINE));
    }

    fn paint_countdown(&self, canvas: &mut ChromeCanvas, close: Rect, time_left: f32) {
        let (ring, width) = (self.scale.exact_px(COUNTDOWN_RING), self.scale.exact_px(COUNTDOWN_WIDTH));
        canvas.outline_circle(close, ring, Tint::opaque(self.window.card.ring), width);
        canvas.outline_arc(close, ring, time_left, Tint::opaque(ACCENT), width);
    }

    fn paint_parts(&self, dc: HDC, canvas: &mut ChromeCanvas, chrome: &Chrome) {
        self.paint_outlines(canvas, chrome);

        if let Some(selection) = chrome.outlined {
            self.paint_selection_line(canvas, selection);
        }

        if let Some(selection) = chrome.grips {
            self.paint_grips(canvas, selection);
        }

        if let Some(cut) = &chrome.cut {
            self.paint_cuts(dc, canvas, cut);
        }

        match (&chrome.size_badge, &chrome.label) {
            (Some(badge), _) => self.paint_size_badge(dc, canvas, badge),
            (None, Some(label)) => self.paint_label(dc, canvas, label),
            (None, None) => {}
        }

        if let Some(typing) = &chrome.typing {
            self.paint_typing(dc, canvas, typing);
        }

        if let Some(toolbar) = &chrome.toolbar {
            self.paint_toolbar(canvas, toolbar);
        }

        if let Some(form) = &chrome.size_form {
            self.paint_size_form(dc, canvas, form);
        }

        if let Some(colors) = &chrome.color_panel {
            self.paint_color_panel(dc, canvas, colors);
        }

        if let Some(chip) = &chrome.code_chip {
            self.paint_code_chip(dc, canvas, chip);
        }

        if let Some(tip) = &chrome.tip {
            match chrome.look {
                BarLook::Column => self.write_editor_tip(dc, canvas, tip),
                BarLook::Floating => self.paint_label(dc, canvas, tip),
            }
        }

        if let Some(guide) = &chrome.guide {
            self.paint_label(dc, canvas, &guide.label);
        }
    }

    fn paint_outlines(&self, canvas: &mut ChromeCanvas, chrome: &Chrome) {
        let radius = self.scale.exact_px(OUTLINE_RADIUS);

        for area in [chrome.window_outline, chrome.measured_outline].into_iter().flatten() {
            self.paint_detected_line(canvas, area, ACCENT);
        }

        if let Some(area) = chrome.marquee {
            self.paint_detected_line(canvas, area, PICKING);
        }

        if let Some(guide) = &chrome.guide {
            self.paint_guide_line(canvas, guide);
        }

        if let Some(area) = chrome.hovered_outline {
            canvas.outline_rounded(area, radius, FAINT_PICKING, self.scale.exact_px(HOVERED_OUTLINE_WIDTH));
        }

        for area in &chrome.gathered_outlines {
            canvas.outline_rounded(*area, radius, FAINT_PICKING, self.scale.exact_px(HOVERED_OUTLINE_WIDTH));
        }

        if let Some(area) = chrome.gathered_frame {
            canvas.outline_rounded(area, radius, Tint::opaque(PICKING), self.scale.exact_px(PICKED_OUTLINE_WIDTH));
        }

        if let Some(area) = chrome.picked_outline {
            canvas.outline_rounded(area, radius, Tint::opaque(PICKING), self.scale.exact_px(PICKED_OUTLINE_WIDTH));
        }

        for handle in &chrome.picked_handles {
            self.paint_handle(canvas, *handle);
        }

        if let Some(handle) = chrome.pull_handle {
            self.paint_pull_handle(canvas, handle);
        }

        for area in &chrome.found_outlines {
            let dashes = Dashes {
                width: self.scale.exact_px(PRIVATE_OUTLINE_WIDTH),
                length: self.scale.exact_px(PRIVATE_DASH),
            };

            canvas.outline_dashed(*area, self.scale.exact_px(PRIVATE_RADIUS), Tint::opaque(PRIVATE), dashes);
        }
    }

    fn paint_typing(&self, dc: HDC, canvas: &mut ChromeCanvas, typing: &TypingChrome) {
        if let Some(caret) = typing.caret {
            canvas.fill_rounded(caret, 0.0, Tint::opaque(typing.ink));
        }

        unsafe {
            SetTextColor(dc, colorref(BLACK));
            SetBkColor(dc, colorref(WHITE));
            let _ = DrawFocusRect(dc, &win_rect(typing.frame));
        }

        self.paint_handle(canvas, typing.grip);
    }

    fn paint_code_chip(&self, dc: HDC, canvas: &mut ChromeCanvas, chip: &CodeChip) {
        let radius = self.scale.exact_px(CHIP_RADIUS);

        let (icon, ink, edge) = match chip.kind {
            ChipKind::Link => (icons::LINK, CHIP_ICON, CHIP_EDGE),
            ChipKind::Payment => (icons::PAYMENT, CHIP_ICON, CHIP_EDGE),
            ChipKind::Text => (icons::TEXT, CHIP_ICON, CHIP_EDGE),
            ChipKind::Doubtful => (icons::WARNING, DOUBT, DOUBT_EDGE),
        };

        self.cast_shadow(canvas, chip.panel, CIRCLE);
        canvas.fill_rounded(chip.panel, radius, Tint::opaque(PANEL));
        canvas.outline_rounded(chip.panel, radius, edge, self.scale.exact_px(HAIRLINE));
        canvas.icon_lined(icon, chip.icon, Tint::opaque(ink), self.scale.exact_px(CAPTION_LINE));

        for button in &chip.buttons {
            let state = usize::from(button.is_hovered);
            let fill = [CHIP_QUIET_FILLS[state], Tint::opaque(MAIN_FILLS[state])][usize::from(button.is_primary)];
            canvas.fill_rounded(button.label.area, CIRCLE, fill);
        }

        let plain = [(Some(&chip.rest), HINT), (chip.doubt.as_ref(), DOUBT)];
        let words = plain.into_iter().filter_map(|(label, color)| label.map(|label| (label, color)));
        let written = chip.buttons.iter().map(|button| (&button.label, WHITE)).chain(words);
        let name = &chip.name;
        write_centered(dc, &name.text, name.area, self.name_fonts.font(name.text_height), colorref(WHITE));

        for (label, color) in written {
            write_centered(dc, &label.text, label.area, self.fonts.font(label.text_height), colorref(color));
        }
    }

    fn paint_guide_line(&self, canvas: &mut ChromeCanvas, guide: &Guide) {
        let (width, length) = (self.scale.exact_px(GUIDE_WIDTH), self.scale.exact_px(GUIDE_DASH));
        let shadow = Dashes { width: width + 2.0 * HAIRLINE, length };
        canvas.line_dashed(guide.from, guide.to, GUIDE_SHADOW, shadow);
        canvas.line_dashed(guide.from, guide.to, Tint::opaque(ACCENT), Dashes { width, length });
    }

    fn paint_selection_line(&self, canvas: &mut ChromeCanvas, area: Rect) {
        let (line, shadow) = (self.scale.px(SELECTION_LINE), SELECTION_SHADOW_PIXELS);
        canvas.outline_rounded(area.inflated(line + shadow), 0.0, SELECTION_SHADOW, (line + shadow) as f32);
        canvas.outline_rounded(area.inflated(line), 0.0, Tint::opaque(ACCENT), line as f32);
    }

    fn paint_detected_line(&self, canvas: &mut ChromeCanvas, area: Rect, color: Color) {
        let line = self.scale.px(DETECTED_LINE);
        canvas.fill_rounded(area, 0.0, Tint { color, opacity: DETECTED_FILL_OPACITY });

        let dashes = Dashes {
            width: line as f32,
            length: self.scale.exact_px(DETECTED_DASH),
        };

        canvas.outline_dashed(area.inflated(line / 2), 0.0, Tint::opaque(color), dashes);
    }

    fn paint_grips(&self, canvas: &mut ChromeCanvas, selection: Rect) {
        let line = self.scale.px(SELECTION_LINE);
        let line_parity = |size: i32| size + (size - line).rem_euclid(2);
        let [dot, length, thickness] =
            [GRIP_DOT, GRIP_PILL_LENGTH, GRIP_PILL_THICKNESS].map(|size| self.scale.px(size));
        let pieces = grip_pieces(selection, line, [line_parity(dot), length, line_parity(thickness)]);
        let (dots, pills) = pieces.split_at(GRIP_CORNERS);
        let ring = self.scale.px(GRIP_RING);

        for pill in pills {
            canvas.fill_rounded(pill.inflated(ring), CIRCLE, Tint::opaque(ACCENT));
            canvas.fill_rounded(*pill, CIRCLE, Tint::opaque(WHITE));
        }

        for (around, tint) in GRIP_RINGS {
            let diameter = self.scale.exact_px(GRIP_DOT as f32 + 2.0 * around);
            dots.iter().for_each(|dot| canvas.fill_circle(*dot, diameter, tint));
        }
    }

    fn paint_handle(&self, canvas: &mut ChromeCanvas, handle: Rect) {
        canvas.fill_rounded(handle, CIRCLE, Tint::opaque(WHITE));
        canvas.outline_rounded(handle, CIRCLE, Tint::opaque(PICKING), self.scale.exact_px(HANDLE_EDGE));
    }

    fn paint_pull_handle(&self, canvas: &mut ChromeCanvas, handle: Rect) {
        let ring = self.scale.exact_px(PULL_HANDLE_RING).round() as i32;
        canvas.fill_rounded(handle, CIRCLE, Tint::opaque(WHITE));
        canvas.fill_rounded(handle.inflated(-ring), CIRCLE, Tint::opaque(PICKING));
    }

    pub fn paint_tip(&self, scene: &mut Frame, label: &Label) {
        let dc = scene.dc();
        let mut canvas = ChromeCanvas::new(scene, Point::default());
        with_viewport(dc, Point::default(), || self.paint_label(dc, &mut canvas, label));
    }

    pub fn paint_editor_tip(&self, scene: &mut Frame, label: &Label) {
        let dc = scene.dc();
        let mut canvas = ChromeCanvas::new(scene, Point::default());
        with_viewport(dc, Point::default(), || self.write_editor_tip(dc, &mut canvas, label));
    }

    fn write_editor_tip(&self, dc: HDC, canvas: &mut ChromeCanvas, label: &Label) {
        let (radius, colors) = (self.scale.exact_px(TIP_RADIUS), &self.window.note);
        canvas.fill_rounded(label.area, radius, Tint::opaque(colors.tip));
        canvas.outline_rounded(label.area, radius, Tint::opaque(colors.tip_edge), self.scale.exact_px(HAIRLINE));
        write_centered(dc, &label.text, label.area, self.font_of(label), colorref(DARK_NOTE.text));
    }

    pub fn tip_radius(&self) -> f32 {
        self.scale.exact_px(LABEL_RADIUS)
    }

    fn paint_label(&self, dc: HDC, canvas: &mut ChromeCanvas, label: &Label) {
        self.paint_note(canvas, label.area);
        write_centered(dc, &label.text, label.area, self.fonts.font(label.text_height), colorref(WHITE));
    }

    fn paint_note(&self, canvas: &mut ChromeCanvas, area: Rect) {
        let radius = self.scale.exact_px(LABEL_RADIUS);
        canvas.fill_rounded(area, radius, Tint::opaque(PANEL));
        canvas.outline_rounded(area, radius, EDGE, self.scale.exact_px(HAIRLINE));
    }

    fn paint_size_badge(&self, dc: HDC, canvas: &mut ChromeCanvas, badge: &SizeBadge) {
        let area = badge.label.area;

        if !canvas.touches(area) {
            return;
        }

        let radius = self.scale.exact_px(LABEL_RADIUS);
        let font = self.fonts.font(badge.label.text_height);
        canvas.fill_rounded(area, radius, Tint::opaque(PANEL));

        if badge.is_lit {
            let lit = badge.chevron.deflated(self.scale.px(CHEVRON_INSET));
            canvas.fill_rounded(lit, self.scale.exact_px(KEY_RADIUS), Tint::opaque(BADGE_HOVER));
        }

        let edge = if badge.is_confirmed { Tint::opaque(ACCENT) } else { EDGE };
        canvas.outline_rounded(area, radius, edge, self.scale.exact_px(HAIRLINE));
        badge.dividers.iter().for_each(|divider| canvas.fill_rounded(*divider, 0.0, BADGE_DIVIDER));

        if let Some(check) = badge.check {
            canvas.icon(icons::CHECK, check, Tint::opaque(REPORT_MARK));
        }

        write_left(dc, &badge.label.text, badge.text_area, font, colorref(WHITE));

        if let Some(chip) = &badge.chip {
            canvas.icon(icons::LOCK, chip.icon, Tint::opaque(PALE_SKY));
            write_left(dc, &chip.text.text, chip.text.area, font, colorref(PALE_SKY));
        }

        let lock_fill = match (badge.is_locked, badge.is_lock_lit) {
            (true, _) => Some(ACCENT),
            (false, true) => Some(BADGE_HOVER),
            (false, false) => None,
        };

        if let Some(fill) = lock_fill {
            let lit = badge.lock.deflated(self.scale.px(CHEVRON_INSET));
            canvas.fill_rounded(lit, self.scale.exact_px(KEY_RADIUS), Tint::opaque(fill));
        }

        let (lock, lock_tint) = [(icons::UNLOCK, BADGE_ICON), (icons::LOCK, WHITE)][usize::from(badge.is_locked)];
        canvas.icon(lock, centered_square(badge.lock, self.scale.px(LOCK_ICON)), Tint::opaque(lock_tint));

        let chevron = [icons::CHEVRON_DOWN, icons::CHEVRON_UP][usize::from(badge.is_open)];
        canvas.icon(chevron, centered_square(badge.chevron, self.scale.px(CHEVRON_ICON)), Tint::opaque(BADGE_ICON));
    }

    fn paint_size_form(&self, dc: HDC, canvas: &mut ChromeCanvas, form: &FormChrome) {
        if !canvas.touches(form.panel.inflated(self.scale.px(SHADOW_STEPS + SHADOW_DROP))) {
            return;
        }

        let px = |radius| self.scale.exact_px(radius);
        self.cast_shadow(canvas, form.panel, px(FORM_RADIUS));
        canvas.fill_rounded(form.panel, px(FORM_RADIUS), Tint::opaque(PANEL));
        canvas.outline_rounded(form.panel, px(FORM_RADIUS), EDGE, px(HAIRLINE));
        let write =
            |label: &Label, color: Color| write_left(dc, &label.text, label.area, self.font_of(label), colorref(color));
        let center = |label: &Label, color: Color| {
            write_centered(dc, &label.text, label.area, self.font_of(label), colorref(color))
        };

        form.captions.iter().for_each(|caption| write(caption, HINT));

        form.fields.iter().for_each(|field| self.paint_field(dc, canvas, field, (FIELD_FILL, WHITE)));

        center(&form.times, HINT);
        let apply_fill = MAIN_FILLS[usize::from(form.apply.is_hovered)];
        canvas.fill_rounded(form.apply.area, px(BOX_RADIUS), Tint::opaque(apply_fill));
        center(&form.apply.text, WHITE);

        canvas.fill_rounded(form.track, px(TRACK_RADIUS), TRACK_FILL);

        for ratio in &form.ratios {
            let fill = match (ratio.is_chosen, ratio.is_hovered) {
                (true, _) => Some(ACCENT),
                (false, true) => Some(BADGE_HOVER),
                (false, false) => None,
            };

            if let Some(fill) = fill {
                canvas.fill_rounded(ratio.area, px(SEGMENT_RADIUS), Tint::opaque(fill));
            }

            center(&ratio.text, WHITE);
        }

        for preset in &form.presets {
            if preset.is_hovered {
                canvas.fill_rounded(preset.area, px(BOX_RADIUS), Tint::opaque(BADGE_HOVER));
            }

            write(&preset.size, WHITE);
            write(&preset.note, HINT);
        }

        canvas.fill_rounded(form.divider, 0.0, BADGE_DIVIDER);
    }

    fn paint_field(&self, dc: HDC, canvas: &mut ChromeCanvas, field: &FieldBox, (fill, ink): (Tint, Color)) {
        let px = |radius| self.scale.exact_px(radius);
        canvas.fill_rounded(field.area, px(BOX_RADIUS), fill);

        if field.is_focused {
            canvas.outline_rounded(field.area, px(BOX_RADIUS), Tint::opaque(ACCENT), px(HAIRLINE));
        }

        if field.is_focused && field.is_fresh && !field.text.text.is_empty() {
            let chosen = Rect {
                left: field.text.area.left - self.scale.px(CHOSEN_TEXT_MARGIN),
                top: field.area.top + self.scale.px(CHOSEN_TEXT_INSET),
                right: field.text.area.right + self.scale.px(CHOSEN_TEXT_MARGIN),
                bottom: field.area.bottom - self.scale.px(CHOSEN_TEXT_INSET),
            };
            canvas.fill_rounded(chosen, px(KEY_RADIUS) / 2.0, CHOSEN_TEXT_FILL);
        }

        write_left(dc, &field.text.text, field.text.area, self.font_of(&field.text), colorref(ink));

        if let Some(caret) = field.caret {
            canvas.fill_rounded(caret, 0.0, Tint::opaque(ink));
        }
    }

    fn paint_color_panel(&self, dc: HDC, canvas: &mut ChromeCanvas, panel: &ColorChrome) {
        if !canvas.touches(panel.panel.inflated(self.scale.px(SHADOW_STEPS + SHADOW_DROP))) {
            return;
        }

        let px = |size| self.scale.exact_px(size);
        let colors = self.bar_painter(panel.look).colors;
        self.cast_shadow(canvas, panel.panel, px(COLOR_PANEL_RADIUS));
        canvas.fill_rounded(panel.panel, px(COLOR_PANEL_RADIUS), Tint::opaque(colors.panel));
        canvas.outline_rounded(panel.panel, px(COLOR_PANEL_RADIUS), Tint::opaque(colors.divider), px(HAIRLINE));
        self.paint_shades(canvas, &panel.shades, BOX_RADIUS);

        canvas.fill_rounded(panel.sample, px(BOX_RADIUS), Tint::opaque(panel.color));
        canvas.outline_rounded(panel.sample, px(BOX_RADIUS), colors.swatch_edge, px(HAIRLINE));
        canvas.outline_rounded(panel.code.area.inflated(1), px(BOX_RADIUS), colors.swatch_edge, px(HAIRLINE));
        self.paint_field(dc, canvas, &panel.code, (Tint::opaque(colors.key), colors.icon));
        self.paint_pick(canvas, panel.pick, colors);

        for line in &panel.hint {
            write_left(dc, &line.text, line.area, self.font_of(line), colorref(colors.name));
        }
    }

    fn paint_shades(&self, canvas: &mut ChromeCanvas, shades: &Shades, radius: f32) {
        let px = |size| self.scale.exact_px(size);
        canvas.fill_shades_of(shades.square, px(radius), shades.pure);
        canvas.fill_hues(shades.hue, CIRCLE);

        let marks =
            [(shades.square_mark, px(COLOR_MARK_SIZE), MARK_LINE), (shades.hue_mark, shades.thumb as f32, THUMB_LINE)];

        for (at, diameter, line) in marks {
            let spot = Rect::sized(at, Size { width: 1, height: 1 });
            canvas.outline_circle(spot, diameter + 2.0 * px(HAIRLINE), Tint::opaque(BLACK), px(HAIRLINE));
            canvas.outline_circle(spot, diameter, Tint::opaque(WHITE), px(line));
        }
    }

    fn paint_pick(&self, canvas: &mut ChromeCanvas, pick: PickButton, colors: &ToolbarPalette) {
        let radius = self.scale.exact_px(BOX_RADIUS);

        let (fill, ink) = match (pick.is_on, pick.is_hovered) {
            (true, _) => (PRIMARY, WHITE),
            (false, true) => (colors.hover, self.window.text),
            (false, false) => (colors.key, self.window.text),
        };

        canvas.fill_rounded(pick.area, radius, Tint::opaque(fill));
        canvas.outline_rounded(pick.area, radius, colors.swatch_edge, self.scale.exact_px(HAIRLINE));
        canvas.icon(icons::PIPETTE, centered_square(pick.area, self.scale.px(PICK_ICON)), Tint::opaque(ink));
    }

    fn font_of(&self, label: &Label) -> HFONT {
        self.fonts.font(label.text_height)
    }

    fn paint_toolbar(&self, canvas: &mut ChromeCanvas, toolbar: &ToolbarChrome) {
        if !canvas.touches(toolbar.panel) {
            return;
        }

        let origin = toolbar.panel.origin();
        let look = toolbar.translated(origin.opposite());
        let mut drawn = self.drawn_toolbar.borrow_mut();

        if drawn.as_ref().is_none_or(|drawn| drawn.look != look) {
            *drawn = self.draw_toolbar(&look).ok().map(|picture| DrawnToolbar { look, picture });
        }

        if let Some(drawn) = drawn.as_ref() {
            canvas.blend(&drawn.picture, origin);
        }
    }

    fn draw_toolbar(&self, toolbar: &ToolbarChrome) -> Result<Frame> {
        let mut picture = Frame::blank(toolbar.panel.size())?;
        let dc = picture.dc();
        let mut canvas = ChromeCanvas::new(&mut picture, Point::default());
        let bar = self.bar_painter(toolbar.look);
        with_viewport(dc, Point::default(), || bar.paint_bar(dc, &mut canvas, toolbar));
        written_areas(toolbar).for_each(|area| picture.make_opaque(area));

        Ok(picture)
    }

    fn bar_painter(&self, look: BarLook) -> BarPainter<'_> {
        let (colors, shape) = [(self.toolbar, &FLOATING), (&self.window.column, &COLUMN)][look as usize];

        BarPainter { scale: self.scale, fonts: &self.fonts, colors, shape }
    }
}

impl BarPainter<'_> {
    fn paint_bar(&self, dc: HDC, canvas: &mut ChromeCanvas, toolbar: &ToolbarChrome) {
        let radius = self.scale.exact_px(self.shape.panel_radius);
        canvas.fill_rounded(toolbar.panel, radius, Tint::opaque(self.colors.panel));
        canvas.outline_rounded(toolbar.panel, radius, Tint::opaque(self.colors.edge), self.scale.exact_px(HAIRLINE));

        for divider in &toolbar.dividers {
            let is_seam = divider.width() > divider.height();
            let color = [self.colors.divider, self.colors.seam][usize::from(is_seam)];
            canvas.fill_rounded(*divider, 0.0, Tint::opaque(color));
        }

        if let Some(title) = &toolbar.title {
            self.paint_title(dc, canvas, title);
        }

        for item in &toolbar.items {
            self.paint_item(dc, canvas, item);
        }
    }

    fn paint_title(&self, dc: HDC, canvas: &mut ChromeCanvas, title: &OptionsTitle) {
        let OptionsTitle { name, key } = title;
        write_left(dc, &name.text, name.area, self.fonts.font(name.text_height), colorref(self.colors.name));

        if let Some(key) = key {
            canvas.fill_rounded(key.area, self.scale.exact_px(KEY_RADIUS), Tint::opaque(self.colors.key));
            write_centered(dc, &key.text, key.area, self.fonts.font(key.text_height), colorref(self.colors.key_text));
        }
    }

    fn paint_item(&self, dc: HDC, canvas: &mut ChromeCanvas, item: &ToolbarItem) {
        if let Some(fill) = self.background_of(item) {
            canvas.fill_rounded(self.fill_area(item), self.scale.exact_px(self.shape.fill_radius), Tint::opaque(fill));
        }

        match item.button {
            Button::Color(index) => self.paint_swatch(canvas, item, index),
            Button::AnyColor => self.paint_rainbow(canvas, item),
            Button::Size(index) => self.paint_size(canvas, item, index),
            _ => self.paint_button(dc, canvas, item),
        }
    }

    fn fill_area(&self, item: &ToolbarItem) -> Rect {
        let inset = match item.button {
            Button::Variant(_)
            | Button::Backing(_)
            | Button::Extra(_)
            | Button::Color(_)
            | Button::AnyColor
            | Button::Size(_)
            | Button::Zoom(_)
            | Button::Round(_)
            | Button::FindData
            | Button::HideData
            | Button::Duplicate
            | Button::Delete => self.shape.option_inset,
            _ => self.shape.button_inset,
        };

        item.area.deflated(self.scale.px(inset))
    }

    fn paint_button(&self, dc: HDC, canvas: &mut ChromeCanvas, item: &ToolbarItem) {
        let color = self.icon_color(item);

        if let Some(text) = &item.text {
            write_lines(dc, &text.words, item.area, self.fonts.font(text.height), colorref(color));
            return;
        }

        let icon_area = self.icon_area(item);

        if let Some(icon) = icon(item.button) {
            paint_lined(canvas, (icon, self.shape.icon_line), icon_area, Tint::opaque(color));
        }

        if item.button == Button::Seam(Seam::Bare) {
            for (piece, opacity) in icons::PIECES.into_iter().zip(PIECE_OPACITIES) {
                canvas.icon_filled(piece, icon_area, Tint { color, opacity });
            }
        }

        if let Some(mark) = item.color {
            self.paint_trace(canvas, item.area, mark);
        }

        if self.shape.has_more_marks && has_others_like(item.button) {
            self.paint_more_mark(canvas, item.area);
        }
    }

    fn icon_area(&self, item: &ToolbarItem) -> Rect {
        let foot = self.scale.px(self.shape.foot);

        let (size, area) = match item.button {
            Button::Tool(_) | Button::Backdrop | Button::Join => {
                (self.shape.icon, Rect { bottom: item.area.bottom - foot, ..item.area })
            }
            Button::Seam(_) => (self.shape.icon, item.area),
            Button::Undo | Button::Redo => (self.shape.icon.min(self.shape.small_icon + 1), item.area),
            _ => (self.shape.small_icon, item.area),
        };

        centered_square(area, self.scale.px(size))
    }

    fn paint_more_mark(&self, canvas: &mut ChromeCanvas, button: Rect) {
        canvas.icon_filled(icons::CORNER, more_mark_in(button, self.scale), Tint::opaque(self.colors.name));
    }

    fn paint_trace(&self, canvas: &mut ChromeCanvas, button: Rect, color: Color) {
        let width = self.scale.px(TRACE_WIDTH);
        let bottom = button.bottom - self.scale.px(self.shape.trace_bottom);
        let left = button.left + (button.width() - width) / 2;
        let height = self.scale.px(TRACE_HEIGHT);
        let trace = Rect { left, top: bottom - height, right: left + width, bottom };
        canvas.fill_rounded(trace, CIRCLE, Tint::opaque(color));

        if distance(color, self.colors.panel) < LOST_COLOR_DISTANCE {
            canvas.outline_rounded(trace, CIRCLE, self.colors.swatch_edge, self.scale.exact_px(HAIRLINE));
        }
    }

    fn paint_swatch(&self, canvas: &mut ChromeCanvas, item: &ToolbarItem, index: usize) {
        if let Some(color) = PALETTE.get(index) {
            self.paint_dot(canvas, item, self.shape.swatch, *color);
        }
    }

    fn paint_size(&self, canvas: &mut ChromeCanvas, item: &ToolbarItem, index: usize) {
        if let Some(diameter) = self.shape.size_dots.get(index) {
            let color = item.color.unwrap_or(self.colors.icon);
            let is_lost = distance(color, self.colors.panel) < LOST_COLOR_DISTANCE;

            match self.shape.has_size_edges || is_lost {
                true => self.paint_dot(canvas, item, *diameter, color),
                false => canvas.fill_circle(item.area, self.scale.exact_px(*diameter), Tint::opaque(color)),
            }
        }
    }

    fn paint_dot(&self, canvas: &mut ChromeCanvas, item: &ToolbarItem, diameter: f32, color: Color) {
        let dot = self.scale.exact_px(diameter);
        canvas.fill_circle(item.area, dot, Tint::opaque(color));
        canvas.outline_circle(item.area, dot, self.colors.swatch_edge, self.scale.exact_px(HAIRLINE));
        self.paint_ring(canvas, item, diameter);
    }

    fn paint_rainbow(&self, canvas: &mut ChromeCanvas, item: &ToolbarItem) {
        let px = |size| self.scale.exact_px(size);
        let own = self.shape.swatch - RAINBOW_INSET;
        canvas.fill_rainbow(item.area, px(self.shape.rainbow));
        canvas.fill_circle(item.area, px(own + 2.0 * RAINBOW_GAP), Tint::opaque(self.colors.panel));
        canvas.fill_circle(item.area, px(own), Tint::opaque(item.color.unwrap_or(self.colors.icon)));
        self.paint_ring(canvas, item, self.shape.swatch);
    }

    fn paint_ring(&self, canvas: &mut ChromeCanvas, item: &ToolbarItem, diameter: f32) {
        if item.is_active && (self.shape.is_ringed)(item.button) {
            let ring = self.scale.exact_px(diameter + 2.0 * self.shape.ring_gap);
            let width = self.scale.exact_px(self.shape.ring_width);
            canvas.outline_circle(item.area, ring, Tint::opaque(self.colors.ring), width);
        }
    }

    fn background_of(&self, item: &ToolbarItem) -> Option<Color> {
        let is_hovered = item.is_hovered && item.is_enabled;
        let is_dot = (self.shape.is_ringed)(item.button);

        let [resting, hovered] = match (item.button, item.is_active && !is_dot) {
            (Button::Copy, _) => MAIN_FILLS.map(Some),
            (Button::FindData, _) if !item.is_enabled => [self.colors.key; 2].map(Some),
            (Button::FindData | Button::HideData, _) => [PRIMARY, ACCENT].map(Some),
            (_, true) => [self.colors.chosen, self.colors.chosen_hover].map(Some),
            (_, false) => [None, Some(self.colors.hover)],
        };

        if is_hovered { hovered } else { resting }
    }

    fn icon_color(&self, item: &ToolbarItem) -> Color {
        match (item.button, item.is_enabled, item.is_active) {
            (Button::FindData, false, _) => self.colors.key_text,
            (Button::Copy | Button::FindData | Button::HideData, ..) => WHITE,
            (_, false, _) => self.colors.disabled,
            (Button::Delete, ..) if item.is_hovered => self.colors.delete,
            (_, true, true) => self.colors.chosen_icon,
            (_, true, false) => self.colors.icon,
        }
    }
}

fn written_areas(toolbar: &ToolbarChrome) -> impl Iterator<Item = Rect> {
    let title = toolbar.title.iter().flat_map(|title| [Some(&title.name), title.key.as_ref()]);
    let items = toolbar.items.iter().filter(|item| item.text.is_some());

    title.flatten().map(|label| label.area).chain(items.map(|item| item.area))
}

fn distance(one: Color, other: Color) -> u32 {
    let channels = [(one.red, other.red), (one.green, other.green), (one.blue, other.blue)];

    channels.into_iter().map(|(one, other)| u32::from(one.abs_diff(other))).sum()
}

fn icon(button: Button) -> Option<Icon> {
    match button {
        Button::Tool(tool) | Button::Variant(tool) => Some(tool_icon(tool)),
        Button::Color(_) | Button::AnyColor | Button::Size(_) | Button::Zoom(_) => None,
        Button::FindData | Button::HideData => None,
        Button::Round(is_round) => Some(GLASS_ICONS[usize::from(is_round)]),
        Button::Backdrop => Some(icons::BACKDROP),
        Button::Join => Some(icons::JOIN),
        Button::Seam(seam) => SEAM_ICONS[seam as usize],
        Button::Backing(Backing::Outline) => Some(icons::HOLLOW_TEXT),
        Button::Backing(_) => Some(icons::TEXT_ON_PLATE),
        Button::Extra(extra) => Some(EXTRA_ICONS[extra as usize]),
        Button::Delete => Some(icons::TRASH),
        Button::Undo => Some(icons::UNDO),
        Button::Duplicate => Some(icons::DUPLICATE),
        Button::Redo => Some(icons::REDO),
        Button::Copy => Some(icons::COPY),
        Button::CopyText => Some(icons::COPY_TEXT),
        Button::Save => Some(icons::SAVE),
        Button::Pin => Some(icons::PIN),
        Button::Scroll => Some(icons::SCROLL),
        Button::Record => Some(icons::RECORD),
        Button::Close => Some(icons::CLOSE),
        Button::ExactSize => Some(icons::CHEVRON_DOWN),
        Button::AreaLock(is_locked) => Some([icons::UNLOCK, icons::LOCK][usize::from(is_locked)]),
    }
}

pub fn more_mark_in(button: Rect, scale: Scale) -> Rect {
    let side = scale.px(MORE_MARK);
    let corner = Point {
        x: button.right - scale.px(MORE_MARK_CORNER.x) - side,
        y: button.bottom - scale.px(MORE_MARK_CORNER.y) - side,
    };

    Rect::sized(corner, Size { width: side, height: side })
}

pub fn tool_icon(tool: Tool) -> Icon {
    match tool {
        Tool::Stroke(Stroke::Pen) => icons::PEN,
        Tool::Stroke(Stroke::Line) => icons::LINE,
        Tool::Stroke(Stroke::Arrow) => icons::ARROW,
        Tool::Stroke(Stroke::Rectangle) => icons::RECTANGLE,
        Tool::Stroke(Stroke::Ellipse) => icons::ELLIPSE,
        Tool::Stroke(Stroke::Marker) => icons::MARKER,
        Tool::Stroke(Stroke::Pixelate) => icons::PIXELATE,
        Tool::Stroke(Stroke::Spotlight) => icons::SPOTLIGHT,
        Tool::Stroke(Stroke::Blur) => icons::BLUR,
        Tool::Stroke(Stroke::Magnifier) => icons::MAGNIFIER,
        Tool::Text => icons::TEXT,
        Tool::Badge => icons::BADGE,
        Tool::Measure => icons::LINE,
        Tool::Select => icons::POINTER,
        Tool::Strip => icons::STRIP,
    }
}

fn has_others_like(button: Button) -> bool {
    matches!(button, Button::Tool(tool) if others_like(tool).next().is_some())
}

fn paint_lined(canvas: &mut ChromeCanvas, (icon, line): (Icon, f32), area: Rect, tint: Tint) {
    canvas.icon_lined(icon, area, tint, line * area.width() as f32 / GRID);
}

fn shade_around(panel: Rect, radius: f32, shadow: SoftShadow) -> Result<(Frame, Point)> {
    let around = panel.inflated(shadow.room());
    let mut shade = Frame::blank(around.size())?;
    shadow.lay_on_blank(
        &mut shade,
        panel.translated(around.origin().opposite()),
        radius.min(panel.height() as f32 / 2.0),
    );

    Ok((shade, around.origin()))
}

fn caption_icon_size(button: &CaptionButton) -> i32 {
    match button.action {
        CaptionAction::ZoomOut | CaptionAction::ZoomIn => ZOOM_ICON_SIZE,
        CaptionAction::Minimize | CaptionAction::Maximize | CaptionAction::Restore | CaptionAction::Close => {
            WINDOW_ICON_SIZE
        }
        _ if button.is_primary => PILL_ICON_SIZE,
        _ => CAPTION_ICON_SIZE,
    }
}

fn caption_icon(action: CaptionAction) -> Option<Icon> {
    match action {
        CaptionAction::ActualSize | CaptionAction::Finish => None,
        CaptionAction::ZoomOut | CaptionAction::Minimize => Some(icons::MINUS),
        CaptionAction::ZoomIn => Some(icons::PLUS),
        CaptionAction::Draw => Some(icons::PEN),
        CaptionAction::CopyText => Some(icons::COPY_TEXT),
        CaptionAction::Pin => Some(icons::PIN),
        CaptionAction::Save => Some(icons::SAVE),
        CaptionAction::Copy => Some(icons::COPY),
        CaptionAction::More => Some(icons::MORE),
        CaptionAction::Maximize => Some(icons::MAXIMIZE),
        CaptionAction::Restore => Some(icons::RESTORE),
        CaptionAction::Close => Some(icons::CLOSE),
    }
}

pub fn scroll_ring(phase: Phase) -> COLORREF {
    colorref(SCROLL_RINGS[phase as usize])
}

pub fn record_ring(phase: RecordPhase) -> u32 {
    RECORD_RINGS[phase as usize].opaque()
}

pub fn window_edge(theme: Theme) -> COLORREF {
    colorref(WINDOWS[theme as usize].border)
}

pub fn desk(theme: Theme) -> u32 {
    WINDOWS[theme as usize].desk
}

fn fill_with_light_edge(canvas: &mut ChromeCanvas, area: Rect, radius: f32, tint: Tint) {
    let edge = LIGHT_EDGE_WIDTH as f32;
    canvas.fill_rounded(area.inflated(LIGHT_EDGE_WIDTH), radius + edge, LIGHT_EDGE);
    canvas.fill_rounded(area, radius, tint);
}

struct RowPlacement {
    action: VideoAction,
    area: Rect,
    label: &'static str,
    icon: Option<(Icon, Rect)>,
    text: Rect,
}

pub fn centered_square(area: Rect, side: i32) -> Rect {
    centered(area, Size { width: side, height: side })
}

pub fn centered(area: Rect, size: Size) -> Rect {
    let left = area.left + (area.width() - size.width) / 2;
    let top = area.top + (area.height() - size.height) / 2;

    Rect::sized(Point { x: left, y: top }, size)
}

pub fn with_viewport(dc: HDC, origin: Point, paint: impl FnOnce()) {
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

fn repaint_visible(scene: &mut Frame, origin: Point, area: Rect, repainted: impl Fn(u32) -> u32 + Sync) {
    if let Some(visible) = area.intersection(scene.bounds().translated(origin)) {
        scene.repaint(visible, origin, |_, pixel| repainted(pixel));
    }
}

fn crossed(pixel: u32) -> u32 {
    let line = Color::from_bgra(pixel).contrasting().opaque().to_le_bytes();
    let under = pixel.to_le_bytes();

    let mixed = std::array::from_fn(|channel| {
        let sum = u32::from(line[channel]) * LOUPE_LINE_SHARE + u32::from(under[channel]) * (100 - LOUPE_LINE_SHARE);

        (sum / 100) as u8
    });

    u32::from_le_bytes(mixed)
}

pub fn write_centered(dc: HDC, text: &str, area: Rect, font: HFONT, color: COLORREF) {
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

fn write_lines(dc: HDC, text: &str, area: Rect, font: HFONT, color: COLORREF) {
    let lines: Vec<&str> = text.lines().collect();
    let band = area.height() / lines.len().max(1) as i32;

    for (index, line) in lines.iter().enumerate() {
        let top = area.top + index as i32 * band;
        write_centered(dc, line, Rect { top, bottom: top + band, ..area }, font, color);
    }
}

pub fn write_left(dc: HDC, text: &str, area: Rect, font: HFONT, color: COLORREF) {
    write_line(dc, text, area, (font, color, DT_LEFT));
}

fn write_shortened(dc: HDC, text: &str, area: Rect, font: HFONT, color: COLORREF) {
    write_line(dc, text, area, (font, color, DT_LEFT | DT_END_ELLIPSIS));
}

fn write_line(dc: HDC, text: &str, area: Rect, (font, color, side): (HFONT, COLORREF, DRAW_TEXT_FORMAT)) {
    let mut bounds = win_rect(area);
    let format = side | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
    unsafe { SetTextColor(dc, color) };
    with_selected(dc, font.into(), || draw_text(dc, text, &mut bounds, format));
}

#[cfg(test)]
pub mod tests {
    use std::{
        path::PathBuf,
        time::{Duration, Instant},
    };

    use windows::Win32::{
        Foundation::POINT,
        Graphics::Gdi::{CombineRgn, CreateRectRgn, DeleteObject, GetViewportOrgEx, RGN_OR},
    };

    use super::*;
    use crate::{
        application::{
            backdrop_panel::{BackdropLook, BackdropPanel},
            bar::Bar,
            chrome::{ChromeText, ItemText},
            code_chip::ChipLook,
            color_panel::{ColorLook, ColorPanel},
            join_panel::{JoinLook, JoinPanel},
            loupe::loupe_at,
            pin::PinKind,
            ports::TextMeasure,
            private_spots::DataSearch,
            session::CaptureSession,
            video_card::{RecordedVideo, Standing, VideoCopy},
        },
        domain::{
            backdrop::{Backdrop, DIALS, OWN},
            code_content::CodeContent,
            geometry::Size,
            input::Modifiers,
            joint::{Joint, Piece},
            settings::Language,
            spine::{Spine, spine_width},
            texts::texts,
        },
        infrastructure::{
            fonts::{CHROME_FACE, HEADING_FACE, TEXT_FACE},
            frame::{dim, tests::pixel_at},
            gdi::region_areas,
        },
        interface::{
            floating_window::{floating_scene, shadow_room},
            settings_painter::tests::{READABLE_CONTRAST, contrast},
        },
    };

    const DESK: u32 = 0xFF8A_B0C4;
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
    fn the_ring_around_a_recording_is_blue_then_gray_while_starting_then_red() {
        use crate::application::recording::RecordPhase;

        let rings = [RecordPhase::Ready, RecordPhase::Starting, RecordPhase::Recording].map(record_ring);

        assert_eq!(rings, [ACCENT, STARTING, ROLLING].map(Color::opaque));
    }

    #[test]
    fn a_shadow_looks_the_same_with_its_hidden_middle_left_out() {
        let size = Size { width: 300, height: 240 };
        let area = Rect { left: 60, top: 50, right: 240, bottom: 190 };
        let painter = painter();
        let steps = painter.scale.px(SHADOW_STEPS);

        for radius in [0.0, 3.0, 12.0, CIRCLE] {
            let mut frames = [Frame::blank(size).unwrap(), Frame::blank(size).unwrap()];
            frames.iter_mut().for_each(|frame| frame.fill(Rect::sized(Point::default(), size), Point::default(), DESK));
            let [mut whole, mut hollow] = frames.each_mut().map(|frame| ChromeCanvas::new(frame, Point::default()));
            let below = area.translated(Point { x: 0, y: painter.scale.px(SHADOW_DROP) });

            for step in 1..=steps {
                whole.fill_rounded(below.inflated(step), radius + step as f32, SHADOW.split_over(steps));
            }

            painter.cast_shadow(&mut hollow, area, radius);
            [whole, hollow].iter_mut().for_each(|canvas| canvas.fill_rounded(area, radius, Tint::opaque(WHITE)));

            assert!(frames[0].pixels() == frames[1].pixels(), "{radius}");
        }
    }

    #[test]
    fn a_shadow_is_as_dark_at_every_scale() {
        let area = Rect { left: 60, top: 60, right: 260, bottom: 160 };
        let below = Point { x: 160, y: 160 };
        let share_at = |frame: &Frame, at: Point| (pixel_at(frame, at) >> 24) * 100 / 0xFF;

        for scale in [96, 120, 144, 168, 192].map(Scale::from_dpi) {
            let [dark, light] = [Theme::Dark, Theme::Light]
                .map(|theme| ChromePainter::new(Rc::new(Fonts::new(TEXT_FACE).unwrap()), scale, theme));

            let floating = [&dark, &light].map(|painter| {
                let shadow = painter.floating_shadow();
                let surface = Surface { area, radius: painter.card_radius(), shadow, scale };
                let corner = area.origin().opposite().translated(shadow_room(scale));

                share_at(&floating_scene(&surface, |_| ()).unwrap(), below.translated(corner))
            });

            let mut overlay = Frame::blank(area.inflated(60).size()).unwrap();
            dark.cast_shadow(&mut ChromeCanvas::new(&mut overlay, Point::default()), area, 12.0);

            assert!((29..=33).contains(&floating[0]), "{scale:?} {floating:?}");
            assert!((11..=16).contains(&floating[1]), "{scale:?} {floating:?}");
            assert!((19..=23).contains(&share_at(&overlay, below)), "{scale:?} {}", share_at(&overlay, below));
        }
    }

    #[test]
    fn the_trash_turns_red_only_under_the_pointer() {
        let painter = painter();
        let trash = item(Button::Delete, Rect { left: 0, top: 0, right: 30, bottom: 30 });
        let hovered = ToolbarItem { is_hovered: true, ..trash.clone() };
        let bar = painter.bar_painter(BarLook::Floating);

        assert_eq!(bar.icon_color(&trash), DARK_TOOLBAR.icon);
        assert_eq!(bar.icon_color(&hovered), DARK_TOOLBAR.delete);
    }

    #[test]
    fn the_words_of_the_color_panel_fit_in_their_places_in_both_languages() {
        let fonts = Fonts::new(CHROME_FACE).unwrap();

        for (dpi, language) in [96, 120, 144, 168, 192]
            .into_iter()
            .flat_map(|dpi| [Language::Portuguese, Language::English].map(|one| (dpi, one)))
        {
            let texts = texts(language);
            let picking = [texts.color_picking, texts.color_picked];
            let look = ColorLook { scale: Scale::from_dpi(dpi), measure: &fonts, texts, picking };
            let mut colors = ColorPanel::default();
            colors.open(WHITE);
            let chrome = look.chrome(Rect::sized(Point::default(), look.size()), &colors, (BarLook::Floating, true));
            let width_of = |text: &str, height: i32| fonts.measure(text, height).width;
            let hints = [[texts.color_repaints, texts.color_for_the_next], picking, texts.video_editor.color_picking];
            let widest = hints
                .iter()
                .flatten()
                .flat_map(|hint| hint.lines())
                .map(|line| width_of(line, chrome.hint[0].text_height));
            let code = width_of("#DDDDDD", chrome.code.text.text_height);

            assert!(widest.max().unwrap() <= chrome.hint[0].area.width(), "{dpi} {language:?}");
            assert!(chrome.code.text.area.left + code < chrome.code.area.right, "{dpi} {language:?}");
        }
    }

    #[test]
    fn the_words_of_the_background_panel_fit_in_their_places_in_both_languages() {
        let fonts = Fonts::new(CHROME_FACE).unwrap();
        let widest = DIALS.into_iter().fold(Backdrop::default(), |backdrop, dial| backdrop.with_share(dial, 1.0));

        for (dpi, language) in [96, 120, 144, 168, 192]
            .into_iter()
            .flat_map(|dpi| [Language::Portuguese, Language::English].map(|one| (dpi, one)))
        {
            let texts = texts(language);
            let colors = ColorLook {
                scale: Scale::from_dpi(dpi),
                measure: &fonts,
                texts,
                picking: [""; 2],
            };
            let look = BackdropLook { colors, card: Size { width: 3840, height: 2160 } };
            let panel = Rect::sized(Point::default(), look.size());
            let chrome = look.chrome(panel, &BackdropPanel::default(), Some(widest.with_swatch(OWN)));
            let width_of = |text: &str, label: &Label| fonts.measure(text, label.text_height).width;
            let (format, formats) = chrome.format.unwrap();
            let items = chrome.kinds.items.iter().chain(&formats.items);
            let said = texts.backdrop_names.as_flattened().iter().chain(&texts.backdrop_ends);
            let said = said.chain([&texts.backdrop_picking]).copied();
            let line = &chrome.words[0];
            let ready = look.chrome(panel, &BackdropPanel::default(), Some(widest));
            let beside_the_reset = &ready.words[0];
            let mut ready_names = texts.backdrop_names.iter().flat_map(|names| &names[..OWN]);

            assert!(
                ready_names.all(|text| width_of(text, beside_the_reset) <= beside_the_reset.area.width()),
                "{dpi} {language:?}"
            );
            assert!(items.into_iter().all(|item| width_of(&item.text.text, &item.text) + 2 <= item.text.area.width()));
            assert!(said.into_iter().all(|text| width_of(text, line) <= line.area.width()), "{dpi} {language:?}");
            assert!(width_of(&format.text, &format) <= format.area.width(), "{dpi} {language:?}");
            let with_nothing = look.chrome(panel, &BackdropPanel::default(), None).words;
            assert_eq!(with_nothing.len(), 2);
            assert!(with_nothing.iter().all(|said| width_of(&said.text, said) <= said.area.width()));

            for dial in &chrome.dials {
                assert!(width_of(&dial.name.text, &dial.name) < dial.name.area.width(), "{dpi} {language:?}");
                assert!(dial.value.area.left > dial.name.area.right, "{dpi} {language:?} {}", dial.value.text);
            }
        }
    }

    #[test]
    fn the_words_of_the_join_panel_fit_in_their_places_in_both_languages() {
        let fonts = Fonts::new(CHROME_FACE).unwrap();
        let piece = Piece {
            source: 0,
            tile: 0,
            from: Rect { left: 0, top: 0, right: 100, bottom: 50 },
        };
        let joints = [Joint::of(piece), Joint::of(piece).with(Piece { source: 1, tile: 1, ..piece })];

        for (dpi, language) in [96, 120, 144, 168, 192]
            .into_iter()
            .flat_map(|dpi| [Language::Portuguese, Language::English].map(|one| (dpi, one)))
        {
            let colors = ColorLook {
                scale: Scale::from_dpi(dpi),
                measure: &fonts,
                texts: texts(language),
                picking: [""; 2],
            };
            let look = JoinLook { colors };
            let panel = Rect::sized(Point::default(), look.size());

            for joint in &joints {
                let chrome = look.chrome(panel, &JoinPanel::default(), joint);
                let ways = chrome.ways.items.iter().map(|way| &way.text);
                let said = [&chrome.title, &chrome.paste.text, &chrome.even.name, &chrome.gap.name];
                let said = ways.chain(said).chain(&chrome.count).chain(&chrome.note);

                for label in said {
                    let width = fonts.measure(&label.text, label.text_height).width;
                    assert!(width <= label.area.width(), "{dpi} {language:?} {}: {width}", label.text);
                }
            }
        }
    }

    #[test]
    fn the_words_about_private_data_fit_in_the_column_of_the_editors() {
        let fonts = Rc::new(Fonts::new(CHROME_FACE).unwrap());
        let searches = [DataSearch::Ready, DataSearch::Reading, DataSearch::Found(1), DataSearch::Found(88)];

        for (dpi, language) in [96, 120, 144, 192]
            .into_iter()
            .flat_map(|dpi| [Language::Portuguese, Language::English].map(|one| (dpi, one)))
        {
            let scale = Scale::from_dpi(dpi);
            let text = ChromeText { measure: fonts.clone(), texts: texts(language) };
            let bar = Bar::new(scale, &text).at(Box::new(Spine::new(scale)));

            for text in searches.map(|search| bar.text_about_data(search).unwrap()) {
                let widest = text.words.lines().map(|line| fonts.measure(line, text.height).width).max().unwrap();

                assert!(widest <= spine_width(scale) - scale.px(2), "{dpi}: {} is {widest} wide", text.words);
            }
        }
    }

    #[test]
    fn the_loupe_rings_the_pixel_shows_its_color_and_keeps_both_lines_of_words_in_the_middle() {
        const SCENE: Rect = Rect { left: 0, top: 0, right: 420, bottom: 420 };
        const PICKED: u32 = 0xFF3B82F6;
        let at = Point { x: 40, y: 40 };

        for dpi in [96, 120, 144, 192] {
            let scale = Scale::from_dpi(dpi);
            let mut screen = Frame::blank(SCENE.size()).unwrap();
            screen.fill(SCENE, Point::default(), WHITE.opaque());
            screen.fill(Rect::sized(at, Size { width: 1, height: 1 }), Point::default(), PICKED);
            let mut scene = Frame::blank(SCENE.size()).unwrap();
            let [plain, strong] = [CHROME_FACE, HEADING_FACE].map(|face| Rc::new(Fonts::new(face).unwrap()));
            let loupe = loupe_at(at, scale, SCENE);
            let painter = ChromePainter::new(plain, scale, Theme::Dark).writing_names_with(strong);
            painter.paint_loupe(&mut scene, Point::default(), &loupe, &screen);

            let (cell, line) = (loupe.picked_cell, scale.px(LOUPE_LINE));
            let row = cell.top + (cell.height() - line) / 2;
            let beside = |steps: i32| scene.pixel(Point { x: cell.left - steps, y: row }).unwrap();
            assert_eq!([beside(-1), beside(line), beside(2 * line)], [PICKED, WHITE.opaque(), PANEL.opaque()], "{dpi}");
            assert_eq!(beside(cell.width()), crossed(WHITE.opaque()), "{dpi}");

            for left in [loupe.view.left, loupe.view.right - 1] {
                let corner = scene.pixel(Point { x: left, y: loupe.view.top }).unwrap();
                assert!(corner & 0xFF <= dark_theme::EDGE.opaque() & 0xFF, "{dpi}: {corner:x} past the round corner");
            }

            for row in [loupe.code, loupe.position.area] {
                let inked = |at: &Point| scene.pixel(*at).unwrap() != PANEL.opaque();
                let points = (row.top..row.bottom).flat_map(|y| (row.left..row.right).map(move |x| Point { x, y }));
                let ink: Vec<Point> = points.filter(inked).collect();
                let (left, right) = (ink.iter().map(|at| at.x).min(), ink.iter().map(|at| at.x + 1).max());
                let lean = left.unwrap() - row.left - (row.right - right.unwrap());
                assert!(lean.abs() <= 3, "{dpi}: {lean} px to a side");
            }
        }
    }

    #[test]
    fn the_widest_color_of_each_format_fits_on_the_loupe_line() {
        let [plain, strong] = [CHROME_FACE, HEADING_FACE].map(|face| Rc::new(Fonts::new(face).unwrap()));
        let screen = Rect::sized(Point::default(), Size { width: 1920, height: 1080 });
        let widest = [(ColorFormat::Rgb, "rgb(255, 255, 255)"), (ColorFormat::Hsl, "hsl(280, 100%, 100%)")];

        for (dpi, (format, code)) in [96, 120, 144, 192].into_iter().flat_map(|dpi| widest.map(|code| (dpi, code))) {
            let scale = Scale::from_dpi(dpi);
            let loupe = loupe_at(Point { x: 500, y: 500 }, scale, screen);
            let painter = ChromePainter::new(Rc::clone(&plain), scale, Theme::Dark).writing_names_with(strong.clone());
            let room = loupe.code.width() - scale.px(LOUPE_SWATCH) - scale.px(LOUPE_SWATCH_GAP);
            let width = painter.writing_colors_as(format).code_fonts().measure(code, loupe.code_height).width;

            println!("{dpi}: {code} is {width} wide of {room}");
            assert!(width <= room, "{dpi}: {code} is {width} wide of {room}");
        }
    }

    #[test]
    fn what_the_card_of_a_recording_says_of_its_buttons_fits_beside_them() {
        let fonts = Fonts::new(CHROME_FACE).unwrap();
        let size = Size { width: 1920, height: 1080 };
        let looks = [96, 120, 144, 192]
            .map(Scale::from_dpi)
            .into_iter()
            .flat_map(|scale| [Language::Portuguese, Language::English].map(|language| (scale, texts(language))));

        for (scale, texts) in looks {
            let video = RecordedVideo {
                path: PathBuf::default(),
                size,
                length: Duration::from_secs(42),
                bytes: 888_800_000,
                smaller_bytes: 488_800_000,
                smaller_share: 55,
                standing: Standing::Copied,
            };
            let mut card = VideoCard::new(video, size, scale, texts, scale.px(26));

            for (_, button) in card.row_buttons() {
                card.point_at(Some(button.center()));

                for ((words, line), size) in card.labels().into_iter().zip([CARD_TITLE, CARD_TEXT]) {
                    let width = fonts.measure(&words, scale.px(size)).width;

                    assert!(width <= line.width(), "{words} is {width} wide in {}", line.width());
                }
            }
        }
    }

    #[test]
    fn the_name_of_each_button_of_the_recording_card_fits_in_it() {
        let size = Size { width: 1920, height: 1080 };

        for texts in [Language::Portuguese, Language::English].map(texts) {
            for scale in [96, 120, 144, 192].map(Scale::from_dpi) {
                let video = RecordedVideo {
                    path: PathBuf::default(),
                    size,
                    length: Duration::from_secs(42),
                    bytes: 1,
                    smaller_bytes: 1,
                    smaller_share: 55,
                    standing: Standing::Copied,
                };
                let painter = ChromePainter::new(Rc::new(Fonts::new(CHROME_FACE).unwrap()), scale, Theme::Dark);
                let mut card = VideoCard::new(video, size, scale, texts, scale.px(26));
                let ready = card.row_buttons();
                card.start_making(VideoCopy::Gif);
                card.made(PathBuf::default(), 1, true);

                for (action, area) in ready.into_iter().chain(card.row_buttons()) {
                    let row = painter.place_row(&card, action, area);
                    let start = row.icon.map_or(row.text.left, |(_, icon)| icon.left);

                    assert!(start - area.left >= scale.px(8), "{}", row.label);
                }
            }
        }
    }

    fn painter() -> ChromePainter {
        let fonts = Rc::new(Fonts::new(TEXT_FACE).unwrap());

        ChromePainter::new(fonts, Scale::from_dpi(96), Theme::Dark)
    }

    fn chrome_with(items: Vec<ToolbarItem>) -> Chrome {
        let toolbar = items.iter().map(|item| item.area).reduce(Rect::union).map(|panel| ToolbarChrome {
            look: BarLook::Floating,
            panel,
            title: None,
            items,
            dividers: Vec::new(),
        });

        Chrome {
            look: BarLook::Floating,
            outlined: Some(OFF_SCENE),
            grips: None,
            label: Some(Label { text: "10 × 10".into(), area: OFF_SCENE, text_height: 12 }),
            size_badge: None,
            size_form: None,
            toolbar,
            color_panel: None,
            tip: None,
            picked_outline: None,
            picked_handles: Vec::new(),
            pull_handle: None,
            hovered_outline: None,
            typing: None,
            window_outline: None,
            measured_outline: None,
            found_outlines: Vec::new(),
            code_chip: None,
            gathered_frame: None,
            gathered_outlines: Vec::new(),
            marquee: None,
            guide: None,
            cut: None,
        }
    }

    #[test]
    fn painting_leaves_the_scene_origin_where_it_was() {
        let mut scene = Frame::blank(Size { width: 10, height: 10 }).unwrap();
        let chrome = chrome_with(Vec::new());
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
            color: Some(WHITE),
            text: None,
        };

        painter().paint(&mut scene, Point::default(), &chrome_with(vec![middle_size]));
        let brightness = |x, y| (pixel_at(&scene, Point { x, y }) & BLUE_CHANNEL) as i32;

        assert!((brightness(6, 15) - brightness(13, 15)).abs() <= ANTIALIASING_SLACK);
        assert!((brightness(10, 11) - brightness(10, 18)).abs() <= ANTIALIASING_SLACK);
    }

    const PENCIL: Rect = Rect { left: 117, top: 1, right: 153, bottom: 33 };
    const CROSS: Rect = Rect { left: 153, top: 1, right: 199, bottom: 33 };
    const UNDER_THE_ICON: Point = Point { x: 135, y: 28 };

    fn caption(action: CaptionAction, area: Rect) -> CaptionButton {
        CaptionButton {
            action,
            area,
            is_hovered: false,
            is_primary: false,
            is_done: false,
            text: None,
        }
    }

    fn title_bar(kind: PinKind) -> TitleBar {
        let buttons = vec![caption(CaptionAction::Draw, PENCIL), caption(CaptionAction::Close, CROSS)];

        title_bar_with(kind, buttons)
    }

    fn title_bar_with(kind: PinKind, buttons: Vec<CaptionButton>) -> TitleBar {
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
            dividers: Vec::new(),
            buttons,
            tip: None,
            is_active: true,
        }
    }

    fn painted_bar(title_bar: TitleBar) -> Frame {
        let mut scene = Frame::blank(Size { width: 200, height: 120 }).unwrap();
        painter().paint_window_bar(&mut scene, Point::default(), &title_bar);

        scene
    }

    #[test]
    fn the_title_bar_and_the_desk_follow_the_theme() {
        let fonts = Rc::new(Fonts::new(TEXT_FACE).unwrap());
        let light = ChromePainter::new(fonts, Scale::from_dpi(96), Theme::Light);
        let mut scene = Frame::blank(Size { width: 200, height: 120 }).unwrap();
        light.paint_window_bar(&mut scene, Point::default(), &title_bar(PinKind::Capture));

        assert_eq!(Color::from_bgra(pixel_at(&scene, Point { x: 145, y: 5 })), LIGHT_WINDOW.bar);
        assert_eq!((light.desk(), painter().desk()), (desk(Theme::Light), desk(Theme::Dark)));
        assert_ne!(desk(Theme::Light), desk(Theme::Dark));
    }

    #[test]
    fn a_pin_has_a_dark_title_bar_with_a_blue_icon_a_white_title_and_a_close_cross() {
        let scene = painted_bar(title_bar(PinKind::Capture));
        let color = |x, y| Color::from_bgra(pixel_at(&scene, Point { x, y }));
        let row_has = |left, right, test: &dyn Fn(Color) -> bool| (left..right).any(|x| test(color(x, 17)));

        assert_eq!(color(100, 60), Color { red: 0, green: 0, blue: 0 });
        assert_eq!(color(145, 5), DARK_WINDOW.bar);
        assert_eq!(color(155, 5), DARK_WINDOW.bar);
        assert!(row_has(13, 29, &|pixel| pixel.blue > 0xC0 && pixel.red < 0x90));
        assert!(row_has(39, 90, &|pixel| pixel.red > 0xC0));
        assert!(row_has(165, 188, &|pixel| pixel.red > 0xC0 && pixel.blue > 0xC0));
    }

    #[test]
    fn the_close_button_turns_red_under_the_pointer() {
        let close = CaptionButton { is_hovered: true, ..caption(CaptionAction::Close, CROSS) };
        let scene = painted_bar(title_bar_with(PinKind::Scrolling, vec![close]));

        assert_eq!(Color::from_bgra(pixel_at(&scene, Point { x: 155, y: 5 })), CLOSE_HOVER);
    }

    #[test]
    fn the_title_of_a_window_left_behind_fades_whole() {
        let faded = TitleBar { is_active: false, ..title_bar(PinKind::Scrolling) };
        let scene = painted_bar(faded);
        let row = (1..199).flat_map(|x| (1..33).map(move |y| Point { x, y }));
        let brightest = row.map(|at| Color::from_bgra(pixel_at(&scene, at)).blue).max();

        assert!(brightest.is_some_and(|blue| blue <= DARK_WINDOW.titles[0].icon.blue), "{brightest:?}");
    }

    #[test]
    fn every_caption_icon_sits_in_the_middle_of_its_button_and_lights_up_under_the_pointer() {
        let actions = [CaptionAction::Draw, CaptionAction::Minimize, CaptionAction::Maximize, CaptionAction::Restore];

        for action in actions {
            let still = painted_bar(title_bar_with(PinKind::Capture, vec![caption(action, PENCIL)]));
            let lit = CaptionButton { is_hovered: true, ..caption(action, PENCIL) };
            let hovered = painted_bar(title_bar_with(PinKind::Capture, vec![lit]));
            let icon = inked_bounds(&hovered, PENCIL);
            let center = |area: Rect| Point { x: area.left + area.right, y: area.top + area.bottom };
            let beside = |scene: &Frame| Color::from_bgra(pixel_at(scene, UNDER_THE_ICON));

            assert!((center(icon).x - center(PENCIL).x).abs() <= 1, "{action:?} {icon:?}");
            assert!((center(icon).y - center(PENCIL).y).abs() <= 1, "{action:?} {icon:?}");
            assert_eq!((beside(&still), beside(&hovered)), (DARK_WINDOW.bar, DARK_WINDOW.hover));
        }
    }

    #[test]
    fn a_button_whose_action_just_worked_shows_a_green_check_instead_of_its_icon() {
        let greenest = |is_done: bool| {
            let button = CaptionButton { is_done, ..caption(CaptionAction::Copy, PENCIL) };
            let scene = painted_bar(title_bar_with(PinKind::Capture, vec![button]));
            let spots = (PENCIL.left..PENCIL.right).flat_map(|x| (PENCIL.top..PENCIL.bottom).map(move |y| (x, y)));

            spots
                .map(|(x, y)| Color::from_bgra(pixel_at(&scene, Point { x, y })))
                .max_by_key(|pixel| i32::from(pixel.green) - i32::from(pixel.red))
                .unwrap()
        };
        let greenness = |pixel: Color| i32::from(pixel.green) - i32::from(pixel.red);

        assert_eq!(greenest(true), DARK_NOTE.done);
        assert!(greenness(greenest(false)) < greenness(DARK_NOTE.done) / 2, "{:?}", greenest(false));
    }

    #[test]
    fn the_button_that_ends_a_drawing_is_blue_with_white_words_in_its_middle() {
        let words = Label { text: "Concluir".into(), area: PENCIL, text_height: 12 };
        let button = CaptionButton {
            is_primary: true,
            text: Some(words),
            ..caption(CaptionAction::Finish, PENCIL)
        };
        let bar = painted_bar(title_bar_with(PinKind::Capture, vec![button]));

        assert_eq!(Color::from_bgra(pixel_at(&bar, Point { x: 135, y: 7 })), PRIMARY);
        assert_eq!(Color::from_bgra(pixel_at(&bar, Point { x: 135, y: 2 })), DARK_WINDOW.bar);
    }

    #[test]
    fn an_editing_bar_paints_its_buttons_where_its_scene_sits() {
        let place = Rect { left: 1874, top: 0, right: 1920, bottom: 32 };
        let close = CaptionButton { is_hovered: true, ..caption(CaptionAction::Close, place) };
        let bar = TitleBar {
            area: Rect { left: 0, top: 0, right: 1920, bottom: 32 },
            title: None,
            info: None,
            ..title_bar_with(PinKind::Scrolling, vec![close])
        };

        let mut scene = Frame::blank(Size { width: 200, height: 40 }).unwrap();
        painter().paint_window_bar(&mut scene, Point { x: 1720, y: 0 }, &bar);
        let color = |x, y| Color::from_bgra(pixel_at(&scene, Point { x, y }));
        let row_is_dark = |left, right| (left..right).all(|x| color(x, 16) == DARK_WINDOW.bar);

        assert_eq!(color(156, 3), CLOSE_HOVER);
        assert!(row_is_dark(108, 154));
        assert_eq!(color(100, 36), Color { red: 0, green: 0, blue: 0 });
    }

    #[test]
    fn the_map_frames_the_part_shown_in_blue_and_leaves_it_as_it_is() {
        let rail = Rect { left: 0, top: 0, right: 96, bottom: 200 };
        let mut scene = Frame::blank(rail.size()).unwrap();
        let shown = Rect { left: 9, top: 40, right: 87, bottom: 90 };
        painter().paint_rail(&mut scene, Point::default(), rail);
        painter().paint_shown_part(&mut scene, Point::default(), Some(shown));
        let color = |x, y| Color::from_bgra(pixel_at(&scene, Point { x, y }));

        assert_eq!(color(2, 100), DARK_WINDOW.rail);
        assert!(color(48, 40).blue > 0xC0 && color(48, 40).red < 0x90, "{:?}", color(48, 40));
        assert_eq!(color(48, 60), DARK_WINDOW.rail);
    }

    #[test]
    fn a_mark_on_the_map_is_a_centered_dot_in_the_color_of_its_drawing() {
        let dot = Rect { left: 10, top: 10, right: 18, bottom: 18 };
        let mut scene = Frame::blank(Size { width: 28, height: 28 }).unwrap();
        painter().paint_mark(&mut scene, Point::default(), dot, Some(PALETTE[3]));
        let color = |x, y| Color::from_bgra(pixel_at(&scene, Point { x, y }));

        assert_eq!(color(14, 14), PALETTE[3]);
        assert_eq!(color(11, 14), color(16, 14));
        assert_eq!(color(4, 14), Color { red: 0, green: 0, blue: 0 });
    }

    #[test]
    fn a_tall_pin_shows_a_dark_scroll_bar_with_a_light_edge() {
        let bar = Rect { left: 192, top: 40, right: 197, bottom: 100 };
        let mut scene = Frame::blank(Size { width: 200, height: 120 }).unwrap();
        painter().paint_scroll_bar(&mut scene, Point::default(), bar);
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
            color: None,
            text: None,
        }
    }

    fn painted(item: ToolbarItem) -> Frame {
        let mut scene = Frame::blank(item.area.size()).unwrap();
        painter().paint(&mut scene, Point::default(), &chrome_with(vec![item]));

        scene
    }

    fn inked_bounds(scene: &Frame, area: Rect) -> Rect {
        let points = (area.top..area.bottom).flat_map(|y| (area.left..area.right).map(move |x| Point { x, y }));
        let inked = points.filter(|at| (pixel_at(scene, *at) & BLUE_CHANNEL) as i32 > INKED);

        inked.map(|at| Rect::sized(at, Size { width: 1, height: 1 })).reduce(Rect::union).unwrap()
    }

    #[test]
    fn the_icon_of_every_button_in_the_first_row_sits_in_the_middle_of_it() {
        let area = Rect { left: 0, top: 0, right: 30, bottom: 30 };
        let marker = Button::Tool(Tool::Stroke(Stroke::Marker));
        let buttons = [marker, Button::Undo, Button::Redo, Button::CopyText, Button::Pin, Button::Save, Button::Close];

        for button in buttons {
            let icon = inked_bounds(&painted(item(button, area)), area);

            assert!((icon.left + icon.right - 30).abs() <= 2, "{button:?} {icon:?}");
            assert!((icon.top + icon.bottom - 30).abs() <= 2, "{button:?} {icon:?}");
        }
    }

    #[test]
    fn the_icon_and_the_words_of_a_code_sit_in_the_middle_of_its_chip() {
        for dpi in [96, 120, 144, 192] {
            let scale = Scale::from_dpi(dpi);
            let [plain, strong] = [CHROME_FACE, HEADING_FACE].map(|face| Rc::new(Fonts::new(face).unwrap()));
            let look = ChipLook {
                scale,
                plain: plain.as_ref(),
                strong: strong.as_ref(),
                texts: texts(Language::Portuguese),
            };

            let mut chip = look.chip(&CodeContent::of("HHHH"));
            chip.buttons[0].label.text = "HHH".into();
            let (panel, button) = (chip.panel, chip.buttons[0].label.area);
            let mut scene = Frame::blank(panel.size()).unwrap();
            let chrome = Chrome { code_chip: Some(chip.clone()), ..chrome_with(Vec::new()) };
            let painter = ChromePainter::new(plain.clone(), scale, Theme::Dark).writing_names_with(strong.clone());
            painter.paint(&mut scene, Point::default(), &chrome);
            let [icon, name, word] = [chip.icon, chip.name.area, button].map(|area| reddest_bounds(&scene, area));
            let off_middle = |ink: Rect, whole: Rect| (ink.center().y - whole.center().y).abs();
            let pixel = dpi / 96;

            assert_eq!((button.top, button.right), (panel.bottom - button.bottom, panel.right - button.top), "{dpi}");
            assert_eq!((name.top, name.bottom), (word.top, word.bottom), "{dpi}");
            assert!([icon, name, word].iter().all(|ink| off_middle(*ink, panel) <= pixel), "{dpi} {icon:?} {name:?}");
            assert!((word.center().x - button.center().x).abs() <= 1, "{dpi} {word:?} {button:?}");
        }
    }

    fn reddest_bounds(scene: &Frame, area: Rect) -> Rect {
        let points = (area.top..area.bottom).flat_map(|y| (area.left..area.right).map(move |x| Point { x, y }));
        let inked = points.filter(|at| i32::from(Color::from_bgra(pixel_at(scene, *at)).red) > INKED);

        inked.map(|at| Rect::sized(at, Size { width: 1, height: 1 })).reduce(Rect::union).unwrap()
    }

    #[test]
    fn a_picked_drawing_its_handles_and_a_drawing_under_the_pointer_are_outlined_in_orange() {
        let picked = Rect { left: 10, top: 10, right: 50, bottom: 40 };
        let handle = Rect { left: 60, top: 10, right: 70, bottom: 20 };
        let hovered = Rect { left: 10, top: 50, right: 50, bottom: 70 };
        let painter = ChromePainter::new(Rc::new(Fonts::new(TEXT_FACE).unwrap()), Scale::from_dpi(96), Theme::Dark);
        let mut scene = Frame::blank(Size { width: 80, height: 80 }).unwrap();

        let chrome = Chrome {
            picked_outline: Some(picked),
            picked_handles: vec![handle],
            pull_handle: None,
            hovered_outline: Some(hovered),
            ..chrome_with(Vec::new())
        };

        painter.paint(&mut scene, Point::default(), &chrome);
        let hue = |at: Point| Color::from_bgra(pixel_at(&scene, at));
        let is_orange = |color: Color| color.red > 0x80 && color.red > color.blue + 0x40;

        assert!(is_orange(hue(Point { x: 30, y: 10 })), "{:?}", hue(Point { x: 30, y: 10 }));
        assert!(is_orange(hue(Point { x: 60, y: 15 })), "{:?}", hue(Point { x: 60, y: 15 }));
        assert!(is_orange(hue(Point { x: 30, y: 50 })), "{:?}", hue(Point { x: 30, y: 50 }));
    }

    #[test]
    fn the_copy_button_is_a_blue_circle_as_wide_as_the_others_with_a_white_icon_in_both_themes() {
        let area = Rect { left: 0, top: 0, right: 30, bottom: 30 };

        for theme in [Theme::Dark, Theme::Light] {
            let painter = ChromePainter::new(Rc::new(Fonts::new(TEXT_FACE).unwrap()), Scale::from_dpi(96), theme);
            let mut scene = Frame::blank(area.size()).unwrap();
            painter.paint(&mut scene, Point::default(), &chrome_with(vec![item(Button::Copy, area)]));
            let column: Vec<Color> = (0..30).map(|y| Color::from_bgra(pixel_at(&scene, Point { x: 5, y }))).collect();
            let blue = |y: &usize| column[*y] == MAIN_FILLS[0];
            let has_white = scene.pixels().iter().any(|pixel| Color::from_bgra(*pixel).red > 0xE0);

            assert!((9..21).all(|y| blue(&y)) && !blue(&1) && !blue(&28), "{column:?}");
            assert!(has_white);
        }
    }

    #[test]
    fn the_tool_button_carries_a_trace_of_its_color_near_its_bottom_edge() {
        let area = Rect { left: 0, top: 0, right: 30, bottom: 30 };
        let pen = ToolbarItem {
            color: Some(PALETTE[3]),
            ..item(Button::Tool(Tool::Stroke(Stroke::Pen)), area)
        };
        let scene = painted(pen);
        let row = (0..30).filter(|x| Color::from_bgra(pixel_at(&scene, Point { x: *x, y: 25 })) == PALETTE[3]);
        let colored: Vec<i32> = row.collect();

        assert_eq!((colored.first(), colored.last()), (Some(&11), Some(&18)), "{colored:?}");
    }

    #[test]
    fn a_tool_in_the_editor_column_shows_its_color_at_its_foot_and_a_corner_when_it_has_others_like_it() {
        let area = Rect { left: 0, top: 0, right: 40, bottom: 40 };
        let pen = ToolbarItem {
            color: Some(PALETTE[3]),
            ..item(Button::Tool(Tool::Stroke(Stroke::Arrow)), area)
        };
        let mut chrome = chrome_with(vec![pen]);
        chrome.toolbar.iter_mut().for_each(|toolbar| toolbar.look = BarLook::Column);
        let mut scene = Frame::blank(area.size()).unwrap();
        painter().paint(&mut scene, Point::default(), &chrome);
        let color = |x, y| Color::from_bgra(pixel_at(&scene, Point { x, y }));

        assert_eq!((color(16, 38), color(21, 38)), (PALETTE[3], PALETTE[3]));
        assert_eq!(color(36, 35), DARK_WINDOW.column.name);
        assert_eq!(color(32, 31), DARK_WINDOW.column.panel);
    }

    const BACKGROUND: u32 = 0xFF80_8080;
    const TOOLBAR_BUTTONS: [Button; 2] = [Button::Tool(Tool::Stroke(Stroke::Pen)), Button::Undo];
    const TOOLBAR_BUTTON: Size = Size { width: 30, height: 30 };

    fn toolbar_at(origin: Point) -> Chrome {
        let first = Rect::sized(origin, TOOLBAR_BUTTON);
        let place = |index: usize| first.translated(Point { x: first.width() * index as i32, y: 0 });
        let placed = TOOLBAR_BUTTONS.iter().enumerate().map(|(index, button)| item(*button, place(index)));

        chrome_with(placed.collect())
    }

    fn painted_over_background(painter: &ChromePainter, chrome: &Chrome) -> Frame {
        let panel = chrome.toolbar.as_ref().unwrap().panel;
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
    fn the_words_on_a_toolbar_stay_opaque_over_the_screen() {
        let words = ItemText { words: "Pixelar".into(), height: 12 };
        let area = Rect { left: 0, top: 0, right: 90, bottom: 30 };
        let pixelate = Button::Variant(Tool::Stroke(Stroke::Pixelate));
        let chosen = ToolbarItem { text: Some(words), is_active: true, ..item(pixelate, area) };
        let toolbar = chrome_with(vec![chosen]).toolbar.unwrap();
        let picture = painter().draw_toolbar(&toolbar).unwrap();
        let middle = (30..80).map(|x| pixel_at(&picture, Point { x, y: 15 }));

        assert!(middle.into_iter().all(|pixel| pixel >> 24 == 0xFF));
    }

    #[test]
    fn hovering_a_button_draws_the_toolbar_again() {
        let painter = painter();
        let resting = painted_over_background(&painter, &toolbar_at(Point::default()));
        let mut chrome = toolbar_at(Point::default());
        chrome.toolbar.iter_mut().for_each(|toolbar| toolbar.items[0].is_hovered = true);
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

    pub fn update_region(areas: &[Rect]) -> Vec<Rect> {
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

    const GROUP_COLUMNS: i32 = 10;
    const GROUP_ROWS: i32 = 8;
    const GROUP_SPACING: i32 = 120;
    const GROUP_ORIGIN: Point = Point { x: 300, y: 150 };
    const DRAG_MOVES: i32 = 100;

    #[test]
    #[ignore]
    fn dragging_a_large_group_repaints_quickly() {
        for (dpi, bounds) in [(96, FULL_HD), (LARGE_DPI, LARGE_SCREEN)] {
            drag_a_large_group(dpi, bounds);
        }
    }

    fn drag_a_large_group(dpi: i32, bounds: Rect) {
        use crate::{domain::input::Key, infrastructure::renderer::FrameCanvas};

        let scale = Scale::from_dpi(dpi);
        let at = |x: i32, y: i32| Point { x: x * dpi / 96, y: y * dpi / 96 };
        let fonts = Rc::new(Fonts::new(TEXT_FACE).unwrap());
        let text = ChromeText { measure: fonts.clone(), texts: texts(Language::default()) };
        let mut session = CaptureSession::new(bounds, scale, fonts.clone(), text);
        let painter = ChromePainter::new(fonts.clone(), scale, Theme::Dark);
        let screen = Frame::blank(bounds.size()).unwrap();
        let (near, far) = (at(100, 100), at(1800, 1060));
        session.preselect(Rect { left: near.x, top: near.y, right: far.x, bottom: far.y });
        let tools = [Key::R, Key::A, Key::L, Key::M];

        for index in 0..GROUP_COLUMNS * GROUP_ROWS {
            let corner = Point {
                x: GROUP_ORIGIN.x + index % GROUP_COLUMNS * GROUP_SPACING,
                y: GROUP_ORIGIN.y + index / GROUP_COLUMNS * GROUP_SPACING,
            };

            session.key(tools[index as usize % tools.len()], Modifiers::default());
            session.press(at(corner.x, corner.y), Modifiers::default());
            session.move_to(at(corner.x + 80, corner.y + 60), Modifiers::default());
            session.release();
        }

        session.key(Key::V, Modifiers::default());
        session.key(Key::A, Modifiers { is_control: true, is_shift: false });
        let grip = at(GROUP_ORIGIN.x + 40, GROUP_ORIGIN.y + 30);
        session.press(grip, Modifiers::default());
        session.take_dirty();
        let (mut total, mut shapes_time, mut chrome_time, mut pieces) =
            (Duration::ZERO, Duration::ZERO, Duration::ZERO, 0);

        for step in 1..=DRAG_MOVES {
            let started = Instant::now();
            session.move_to(Point { x: grip.x + step, y: grip.y + step / 2 }, Modifiers::default());
            let chrome = session.chrome().unwrap();

            for area in update_region(&session.take_dirty()).into_iter().filter_map(|area| area.intersection(bounds)) {
                pieces += 1;
                let mut scene = Frame::blank(area.size()).unwrap();
                scene.copy_area(&screen, area, area.origin(), dim);
                let drawing = Instant::now();

                {
                    let mut canvas = FrameCanvas::new(&mut scene, area.origin(), &screen, &fonts);
                    let touching = session.shapes().filter(|shape| shape.bounds().intersection(area).is_some());

                    for shape in touching {
                        shape.draw(&mut canvas);
                    }
                }

                shapes_time += drawing.elapsed();
                let painting = Instant::now();
                painter.paint(&mut scene, area.origin(), &chrome);
                chrome_time += painting.elapsed();
            }

            total += started.elapsed();
        }

        session.release();
        let moves = DRAG_MOVES as u32;
        println!(
            "{} drawings at {}x{} and {dpi} dpi, per move: {:?}, of which shapes {:?} and chrome {:?}, {} pieces a move",
            session.shapes().count(),
            bounds.width(),
            bounds.height(),
            total / moves,
            shapes_time / moves,
            chrome_time / moves,
            pieces / DRAG_MOVES
        );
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
