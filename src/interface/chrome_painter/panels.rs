use super::{
    BY_HAND, ChromePainter, DARK_AMBER, DEEP_BLUE, HAIRLINE, PALE_SKY, PRIMARY, ROLLING, WHITE, gray, rgb,
    with_viewport, write_centered, write_left,
};
use crate::{
    application::scroll_panel::{PanelIcon, PanelLook, PanelPiece, PieceState, SEGMENT_WELL, ScrollPanel},
    domain::{
        geometry::{Point, Rect, Size},
        shapes::Color,
    },
    infrastructure::{
        chrome_canvas::{CIRCLE, ChromeCanvas, Tint},
        frame::Frame,
        gdi::colorref,
        icons::{self, Icon},
        theme::Theme,
    },
};

const ICONS: [Icon; 18] = [
    icons::RECORD,
    icons::LOCK,
    icons::UNLOCK,
    icons::MINUS,
    icons::STOP,
    icons::TRASH,
    icons::CLOSE,
    icons::PAUSE,
    icons::RESUME,
    icons::SCROLL,
    icons::CHEVRON_DOWN,
    icons::CHEVRON_UP,
    icons::SPEAKER,
    icons::SPEAKER_OFF,
    icons::MICROPHONE,
    icons::MICROPHONE_OFF,
    icons::CLICKS,
    icons::CLICKS_OFF,
];
const ROLLING_HOVER: Color = Color { red: 0xDC, green: 0x26, blue: 0x26 };
const ROLLING_PRESSED: Color = Color { red: 0xB9, green: 0x1C, blue: 0x1C };
const DIM_DOT_OPACITY: u8 = 0x59;
const TIME_GONE: Tint = Tint { color: WHITE, opacity: 0x4D };
const TIME_LEFT_WIDTH: f32 = 2.0;
const STOP_RADIUS: f32 = 2.0;
const DOT_SIDE: f32 = 9.0;
const SEGMENT_LINE: f32 = 2.0;
const WORD_LINE: f32 = 1.8;
const ICON_LINE: f32 = 1.6;
const GRIP_DOT: f32 = 2.2;
const GRIP_REACH: [f32; 2] = [3.5, 5.0];
const GRIP_DOTS: [[f32; 2]; 6] = [[-1.0, -1.0], [1.0, -1.0], [-1.0, 0.0], [1.0, 0.0], [-1.0, 1.0], [1.0, 1.0]];

pub(super) struct PanelPalette {
    surface: Color,
    edge: Color,
    divider: Color,
    grip: Color,
    text: Color,
    muted: Color,
    waiting: Color,
    pill: [Color; 3],
    off_icon: Color,
    chosen: [Color; 3],
    chosen_text: Color,
    sign: Color,
    dim_sign: Color,
    well: Color,
    segment: Color,
    segment_text: Color,
    segment_hover: Color,
    delete: Color,
    delete_edge: Color,
    delete_hover: Color,
}

const DARK: PanelPalette = PanelPalette {
    surface: rgb(0x1A1D21),
    edge: rgb(0x2B3037),
    divider: rgb(0x343A42),
    grip: rgb(0x8A919C),
    text: gray(0xF5),
    muted: rgb(0xA2A9B4),
    waiting: BY_HAND,
    pill: [rgb(0x2A2F36), rgb(0x353B43), rgb(0x414750)],
    off_icon: gray(0xD4),
    chosen: [rgb(0x283548), rgb(0x33475F), rgb(0x33475F)],
    chosen_text: PALE_SKY,
    sign: gray(0xF5),
    dim_sign: rgb(0x8A919C),
    well: rgb(0x0C0E10),
    segment: rgb(0x454852),
    segment_text: gray(0xC9),
    segment_hover: rgb(0x1B1F24),
    delete: rgb(0xFFA3A3),
    delete_edge: rgb(0xC4473F),
    delete_hover: rgb(0x5A1F1F),
};

const LIGHT: PanelPalette = PanelPalette {
    surface: WHITE,
    edge: gray(0xD6),
    divider: gray(0xD6),
    grip: gray(0x8A),
    text: gray(0x1A),
    muted: gray(0x5D),
    waiting: DARK_AMBER,
    pill: [gray(0xEB), gray(0xDF), gray(0xD4)],
    off_icon: gray(0x49),
    chosen: [
        Color { red: 0xDA, green: 0xE2, blue: 0xF2 },
        Color { red: 0xCC, green: 0xD8, blue: 0xF0 },
        Color { red: 0xCC, green: 0xD8, blue: 0xF0 },
    ],
    chosen_text: DEEP_BLUE,
    sign: gray(0x1A),
    dim_sign: gray(0x8A),
    well: gray(0xE2),
    segment: WHITE,
    segment_text: gray(0x49),
    segment_hover: gray(0xD6),
    delete: Color { red: 0xB3, green: 0x26, blue: 0x1E },
    delete_edge: Color { red: 0xC4, green: 0x47, blue: 0x3F },
    delete_hover: Color { red: 0xFB, green: 0xE4, blue: 0xE2 },
};

const PANELS: [PanelPalette; 2] = [DARK, LIGHT];

pub(super) fn panel_palette(theme: Theme) -> &'static PanelPalette {
    &PANELS[theme as usize]
}

impl ChromePainter {
    pub fn paint_scroll_panel(&self, scene: &mut Frame, panel: &ScrollPanel) {
        let dc = scene.dc();
        let whole = Rect::sized(Point::default(), panel.size);
        let mut canvas = ChromeCanvas::new(scene, Point::default());
        canvas.fill_rounded(whole, 0.0, Tint::opaque(self.panel.surface));
        canvas.outline_rounded(whole, CIRCLE, Tint::opaque(self.panel.edge), self.scale.exact_px(HAIRLINE).floor());

        if let Some(segments) = panel.segments() {
            canvas.fill_rounded(segments.inflated(self.scale.px(SEGMENT_WELL)), CIRCLE, Tint::opaque(self.panel.well));
        }

        for piece in &panel.pieces {
            self.paint_piece(&mut canvas, piece);
        }

        let font = self.fonts.font(panel.text_height);

        with_viewport(dc, Point::default(), || {
            for piece in panel.pieces.iter().filter(|piece| !piece.text.is_empty()) {
                let write = match piece.look {
                    PanelLook::Size | PanelLook::Clock | PanelLook::PausedClock => write_left,
                    _ => write_centered,
                };

                write(dc, &piece.text, piece.text_area, font, colorref(self.piece_colors(piece).1));
            }
        });
    }

    fn paint_piece(&self, canvas: &mut ChromeCanvas, piece: &PanelPiece) {
        let (fill, ink) = self.piece_colors(piece);

        match piece.look {
            PanelLook::Grip => self.paint_panel_grip(canvas, piece.area, ink),
            PanelLook::RollingDot | PanelLook::PausedDot | PanelLook::DimDot => {
                fill.iter().for_each(|fill| canvas.fill_circle(piece.area, self.scale.exact_px(DOT_SIDE), *fill));
            }
            _ => fill.iter().for_each(|fill| canvas.fill_rounded(piece.area, CIRCLE, *fill)),
        }

        if piece.look == PanelLook::Delete {
            let (edge, width) = (Tint::opaque(self.panel.delete_edge), self.scale.exact_px(HAIRLINE).floor());
            canvas.outline_rounded(piece.area, CIRCLE, edge, width);
        }

        self.paint_panel_icon(canvas, piece, ink);
    }

    fn piece_colors(&self, piece: &PanelPiece) -> (Option<Tint>, Color) {
        let (panel, state) = (self.panel, piece.state as usize);
        let pill = Some(Tint::opaque(panel.pill[state]));
        let lit = |color: Color| (piece.state != PieceState::Rest).then_some(Tint::opaque(color));

        match piece.look {
            PanelLook::Primary => (Some(Tint::opaque([PRIMARY, DEEP_BLUE, DEEP_BLUE][state])), WHITE),
            PanelLook::Danger => (Some(Tint::opaque([ROLLING, ROLLING_HOVER, ROLLING_PRESSED][state])), WHITE),
            PanelLook::Counting => (Some(Tint::opaque(ROLLING_PRESSED)), WHITE),
            PanelLook::Secondary | PanelLook::Select => (pill, panel.text),
            PanelLook::Unlit => (pill, panel.off_icon),
            PanelLook::Chosen => (Some(Tint::opaque(panel.chosen[state])), panel.chosen_text),
            PanelLook::Quiet | PanelLook::Discard => (lit(panel.pill[state]), panel.text),
            PanelLook::Delete => (lit(panel.delete_hover), panel.delete),
            PanelLook::Segment => (lit(panel.segment_hover), panel.segment_text),
            PanelLook::ChosenSegment => (Some(Tint::opaque(panel.segment)), panel.text),
            PanelLook::Divider => (Some(Tint::opaque(panel.divider)), panel.muted),
            PanelLook::Grip => (None, panel.grip),
            PanelLook::Size => (None, panel.muted),
            PanelLook::Words | PanelLook::Clock => (None, panel.text),
            PanelLook::PausedClock => (None, panel.waiting),
            PanelLook::Sign => (None, panel.sign),
            PanelLook::DimSign => (None, panel.dim_sign),
            PanelLook::RollingDot => (Some(Tint::opaque(ROLLING)), WHITE),
            PanelLook::PausedDot => (Some(Tint::opaque(BY_HAND)), WHITE),
            PanelLook::DimDot => (Some(Tint { color: ROLLING, opacity: DIM_DOT_OPACITY }), WHITE),
        }
    }

    fn paint_panel_icon(&self, canvas: &mut ChromeCanvas, piece: &PanelPiece, color: Color) {
        let Some(area) = piece.icon_area else {
            return;
        };

        if let Some(share) = piece.time_left {
            let (ring, width) = (area.width() as f32, self.scale.exact_px(TIME_LEFT_WIDTH));
            canvas.outline_circle(area, ring, TIME_GONE, width);
            canvas.outline_arc(area, ring, share, Tint::opaque(color), width);
        }

        let Some(icon) = piece.icon else {
            return;
        };

        if icon == PanelIcon::Stop {
            canvas.fill_rounded(area, self.scale.exact_px(STOP_RADIUS), Tint::opaque(color));
            return;
        }

        let line = match piece.look {
            PanelLook::Segment | PanelLook::ChosenSegment => SEGMENT_LINE,
            PanelLook::Danger | PanelLook::Primary | PanelLook::Delete => WORD_LINE,
            _ => ICON_LINE,
        };
        canvas.icon_lined(ICONS[icon as usize], area, Tint::opaque(color), line * area.width() as f32 / icons::GRID);
    }

    fn paint_panel_grip(&self, canvas: &mut ChromeCanvas, area: Rect, color: Color) {
        let diameter = self.scale.exact_px(GRIP_DOT);
        let side = diameter.ceil() as i32;
        let reach = GRIP_REACH.map(|reach| self.scale.exact_px(reach));

        for [column, row] in GRIP_DOTS {
            let middle = area.center();
            let corner = Point {
                x: middle.x + (column * reach[0] - side as f32 / 2.0).round() as i32,
                y: middle.y + (row * reach[1] - side as f32 / 2.0).round() as i32,
            };
            let dot = Rect::sized(corner, Size { width: side, height: side });
            canvas.fill_circle(dot, diameter, Tint::opaque(color));
        }
    }
}
