use windows::Win32::Graphics::Gdi::{DT_CENTER, DT_END_ELLIPSIS, DT_LEFT};

use super::{HAIRLINE, Lighting, SettingsPainter, TILE_RADIUS, Written, centered, write};
use crate::{
    application::{
        page::{CaptureAction, Control, EmptyShelf, SMALL_TEXT, TITLE_TEXT, TileLabel},
        ports::TextMeasure,
    },
    domain::{
        geometry::{Point, Rect, Size},
        shapes::Color,
    },
    infrastructure::{
        chrome_canvas::{CIRCLE, ChromeCanvas, Tint},
        frame::Frame,
        gdi::colorref,
        icons::{self, Icon},
    },
};

const ACTION_ICONS: [Icon; 5] = [icons::COPY, icons::PEN, icons::PIN, icons::FOLDER, icons::TRASH];
const ACTION_ICON_SIZE: i32 = 15;
const EMPTY_ICONS: [Icon; 2] = [icons::RECENT, icons::SEARCH];
const EMPTY_ICON_LINE: f32 = 1.4;
const CLEAR_ICON_SIZE: i32 = 13;
const CHECK_SIZE: i32 = 15;
const CHECK_GAP: i32 = 6;
const DETAIL_GAP: i32 = 8;
const TALL_LETTER: &str = "A";

pub struct CapturesPalette {
    tile_edge: Color,
    pub(super) strip_edge: Color,
    strip_hover: Color,
    strip_divider: Color,
    trash: Color,
    done: Color,
    done_text: Color,
    empty_icon: Color,
}

pub const DARK_CAPTURES: CapturesPalette = CapturesPalette {
    tile_edge: Color { red: 0x2B, green: 0x30, blue: 0x37 },
    strip_edge: Color { red: 0x3A, green: 0x40, blue: 0x48 },
    strip_hover: Color { red: 0x2B, green: 0x30, blue: 0x37 },
    strip_divider: Color { red: 0x41, green: 0x47, blue: 0x50 },
    trash: Color { red: 0xFF, green: 0xB4, blue: 0xB4 },
    done: Color { red: 0x86, green: 0xEF, blue: 0xAC },
    done_text: Color { red: 0xBB, green: 0xF7, blue: 0xD0 },
    empty_icon: Color { red: 0x8A, green: 0x91, blue: 0x9C },
};

pub const LIGHT_CAPTURES: CapturesPalette = CapturesPalette {
    tile_edge: Color { red: 0xDD, green: 0xDD, blue: 0xDD },
    strip_edge: Color { red: 0xD0, green: 0xD0, blue: 0xD0 },
    strip_hover: Color { red: 0xE1, green: 0xE1, blue: 0xE1 },
    strip_divider: Color { red: 0xCC, green: 0xCC, blue: 0xCC },
    trash: Color { red: 0xC4, green: 0x2B, blue: 0x1C },
    done: Color { red: 0x15, green: 0x80, blue: 0x3D },
    done_text: Color { red: 0x16, green: 0x65, blue: 0x34 },
    empty_icon: Color { red: 0x8A, green: 0x8A, blue: 0x8A },
};

impl SettingsPainter<'_> {
    pub(super) fn paint_tile(&self, frame: &mut Frame, area: Rect, is_active: bool) {
        let edge = [self.palette.captures.tile_edge, self.palette.focus][usize::from(is_active)];
        self.fill(frame, area, TILE_RADIUS, Tint::opaque(self.palette.card));
        self.outline(frame, area, TILE_RADIUS, Tint::opaque(edge));
    }

    pub(super) fn paint_action_pill(&self, frame: &mut Frame, area: Rect) {
        self.paint_plate(frame, area, self.palette.background);
    }

    pub(super) fn paint_notice(&self, frame: &mut Frame, area: Rect) {
        self.paint_plate(frame, area, self.palette.field);
    }

    fn paint_plate(&self, frame: &mut Frame, area: Rect, color: Color) {
        self.fill(frame, area, CIRCLE, Tint::opaque(color));
        self.outline(frame, area, CIRCLE, Tint::opaque(self.palette.captures.strip_edge));
    }

    pub(super) fn paint_action_divider(&self, frame: &mut Frame, area: Rect) {
        self.fill(frame, area, 0.0, Tint::opaque(self.palette.captures.strip_divider));
    }

    pub(super) fn paint_thumbnail(&self, frame: &mut Frame, area: Rect, index: usize) {
        let radius = self.radius(TILE_RADIUS - HAIRLINE);
        let mut canvas = ChromeCanvas::new(frame, Point::default());
        canvas.fill_rounded_on_top(area, radius, Tint::opaque(self.palette.well));

        let Some(Some(picture)) = self.thumbnails.get(index) else {
            return;
        };

        let size = Size { width: picture.width, height: picture.height };
        canvas.picture_in(picture, centered(area, size).origin(), area, radius);
    }

    pub(super) fn paint_capture_action(
        &self,
        frame: &mut Frame,
        area: Rect,
        action: CaptureAction,
        lighting: Lighting,
    ) {
        let ink = match action {
            CaptureAction::Delete => self.palette.captures.trash,
            _ => self.palette.text,
        };

        self.paint_strip_icon(frame, area, (ACTION_ICONS[action as usize], ink), lighting);
    }

    pub(super) fn paint_copy_done(&self, frame: &mut Frame, area: Rect, lighting: Lighting) {
        self.paint_strip_icon(frame, area, (icons::CHECK, self.palette.captures.done), lighting);
    }

    fn paint_strip_icon(&self, frame: &mut Frame, area: Rect, (icon, ink): (Icon, Color), lighting: Lighting) {
        if !lighting.is_active {
            return;
        }

        if lighting.is_hovered {
            self.fill(frame, area, CIRCLE, Tint::opaque(self.palette.captures.strip_hover));
        }

        self.paint_icon_in(frame, area, (icon, ACTION_ICON_SIZE), ink);
    }

    fn paint_icon_in(&self, frame: &mut Frame, area: Rect, (icon, side): (Icon, i32), ink: Color) {
        let side = self.scale.px(side);
        let place = centered(area, Size { width: side, height: side });
        ChromeCanvas::new(frame, Point::default()).icon(icon, place, Tint::opaque(ink));
    }

    pub(super) fn paint_tile_label(&self, frame: &mut Frame, area: Rect, label: &TileLabel, lit: Option<Control>) {
        let action = match lit {
            Some(Control::CaptureAction(index, action)) if index == label.capture => Some(action),
            _ => None,
        };

        match (label.copied, action) {
            (Some(copied), None | Some(CaptureAction::Copy)) => self.paint_copied(frame, area, copied),
            (_, Some(action)) => self.paint_words(frame, area, label, label.actions[action as usize]),
            (None, None) => self.paint_words(frame, area, label, &label.title),
        }
    }

    fn paint_copied(&self, frame: &mut Frame, area: Rect, copied: &str) {
        let side = self.scale.px(CHECK_SIZE);
        let check = Rect { right: area.left + side, ..area };
        self.paint_icon_in(frame, check, (icons::CHECK, CHECK_SIZE), self.palette.captures.done);
        let words = Rect { left: check.right + self.scale.px(CHECK_GAP), ..area };
        self.write_line(frame, words, copied, (TITLE_TEXT, self.palette.captures.done_text));
    }

    fn paint_words(&self, frame: &Frame, area: Rect, label: &TileLabel, title: &str) {
        let (gap, muted) = (self.scale.px(DETAIL_GAP), self.palette.muted);
        let width = |text: &str, size: i32| self.fonts.measure(text, self.scale.px(size)).width;
        let moment = Rect { left: area.right - width(&label.moment, SMALL_TEXT), ..area };
        let title_area = Rect { right: moment.left - gap, ..area };
        let drop = self.baseline(area, TITLE_TEXT) - self.baseline(area, SMALL_TEXT);
        let on_the_baseline = |area: Rect| area.translated(Point { x: 0, y: drop });
        self.write_line(frame, on_the_baseline(moment), &label.moment, (SMALL_TEXT, muted));
        self.write_line(frame, title_area, title, (TITLE_TEXT, self.palette.text));

        if title == label.title {
            let left = area.left + width(title, TITLE_TEXT) + gap;
            self.write_line(frame, on_the_baseline(Rect { left, ..title_area }), &label.detail, (SMALL_TEXT, muted));
        }
    }

    fn baseline(&self, line: Rect, size: i32) -> i32 {
        let size = self.scale.px(size);

        line.top + (line.height() - self.fonts.measure(TALL_LETTER, size).height) / 2 + self.fonts.ascent(size)
    }

    fn write_line(&self, frame: &Frame, area: Rect, text: &str, (size, color): (i32, Color)) {
        let font = self.fonts.font(self.scale.px(size));
        let format = DT_LEFT | DT_END_ELLIPSIS;

        if area.width() > 0 && !text.is_empty() {
            write(frame, Written { text, area, font, color: colorref(color), format });
        }
    }

    pub(super) fn paint_clear_search(&self, frame: &mut Frame, area: Rect, is_hovered: bool) {
        let fill = [self.palette.button, self.palette.captures.strip_edge][usize::from(is_hovered)];
        self.fill(frame, area, CIRCLE, Tint::opaque(fill));
        self.paint_icon_in(frame, area, (icons::CLOSE, CLEAR_ICON_SIZE), self.palette.text);
    }

    pub(super) fn paint_tip(&self, frame: &mut Frame, area: Rect, words: &str) {
        self.paint_plate(frame, area, self.palette.background);
        let font = self.fonts.font(self.scale.px(SMALL_TEXT));
        let color = colorref(self.palette.text);
        write(frame, Written { text: words, area, font, color, format: DT_CENTER });
    }

    pub(super) fn paint_empty_icon(&self, frame: &mut Frame, area: Rect, shelf: EmptyShelf) {
        let ink = Tint::opaque(self.palette.captures.empty_icon);
        let line = self.scale.exact_px(EMPTY_ICON_LINE * area.width() as f32 / self.scale.exact_px(icons::GRID));
        ChromeCanvas::new(frame, Point::default()).icon_lined(EMPTY_ICONS[shelf as usize], area, ink, line);
    }
}
