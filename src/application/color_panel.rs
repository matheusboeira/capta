use super::{chrome::Label, ports::TextMeasure, size_form::FieldBox};
use crate::domain::{
    color_mix::{CODE_DIGITS, ColorMix, color_written},
    geometry::{Point, Rect, Scale, Size},
    shapes::Color,
    texts::Texts,
    toolbar::BarLook,
};

const WIDTH: i32 = 368;
const HEIGHT: i32 = 110;
const PADDING: i32 = 8;
const SQUARE_WIDTH: i32 = 140;
const COLUMN_GAP: i32 = 11;
const TRACK_TOP: i32 = 7;
const TRACK_HEIGHT: i32 = 11;
const HUE_REACH: i32 = 6;
const THUMB: i32 = 15;
const ROW_TOP: i32 = 30;
const ROW_HEIGHT: i32 = 29;
const ROW_GAP: i32 = 7;
const CODE_PADDING: i32 = 8;
const CARET_WIDTH: i32 = 1;
const CARET_INSET: i32 = 7;
const TEXT_HEIGHT: i32 = 12;
const HINT_TOP: i32 = 65;
const HINT_LINE: i32 = 15;
const HINT_HEIGHT: i32 = 11;
const FULL_TURN: f32 = 360.0;
const BACKSPACE: u16 = 0x08;
const CARRIAGE_RETURN: u16 = 0x0D;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorPart {
    Square,
    Hue,
    Code,
    Pick,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Share {
    pub across: f32,
    pub down: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
enum Code {
    #[default]
    Shown,
    Chosen,
    Typed(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Picking {
    #[default]
    Off,
    On,
    Done,
}

#[derive(Default)]
pub struct ColorPanel {
    is_open: bool,
    mix: ColorMix,
    code: Code,
    held: Option<ColorPart>,
    hovered: Option<ColorPart>,
    picking: Picking,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColorChrome {
    pub look: BarLook,
    pub panel: Rect,
    pub shades: Shades,
    pub sample: Rect,
    pub color: Color,
    pub code: FieldBox,
    pub pick: PickButton,
    pub hint: Vec<Label>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shades {
    pub square: Rect,
    pub pure: Color,
    pub square_mark: Point,
    pub hue: Rect,
    pub hue_mark: Point,
    pub thumb: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PickButton {
    pub area: Rect,
    pub is_on: bool,
    pub is_hovered: bool,
}

pub struct ColorLook<'a> {
    pub scale: Scale,
    pub measure: &'a dyn TextMeasure,
    pub texts: &'static Texts,
    pub picking: [&'static str; 2],
}

struct Parts {
    square: Rect,
    hue: Rect,
    hue_row: Rect,
    sample: Rect,
    code: Rect,
    pick: Rect,
    hint: Rect,
}

impl ColorPanel {
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn is_writing(&self) -> bool {
        self.is_open && self.code != Code::Shown
    }

    pub fn hovered(&self) -> Option<ColorPart> {
        self.hovered
    }

    pub fn is_picking(&self) -> bool {
        self.is_open && self.picking == Picking::On
    }

    pub fn held(&self) -> Option<ColorPart> {
        self.held
    }

    pub fn open(&mut self, color: Color) {
        *self = ColorPanel {
            is_open: true,
            mix: ColorMix::of(color),
            ..ColorPanel::default()
        };
    }

    pub fn close(&mut self) -> bool {
        std::mem::take(self).is_open
    }

    pub fn follow(&mut self, color: Color) {
        if !self.is_open || self.mix.color() != color {
            self.open(color);
        }
    }

    pub fn step_back(&mut self) {
        if self.is_picking() {
            self.picking = Picking::Off;
            return;
        }

        self.close();
    }

    pub fn hover(&mut self, part: Option<ColorPart>) {
        self.hovered = part;
    }

    pub fn press(&mut self, part: Option<ColorPart>) {
        self.held = part.filter(|part| matches!(part, ColorPart::Square | ColorPart::Hue));
        self.code = if part == Some(ColorPart::Code) { Code::Chosen } else { Code::Shown };
        let is_turned_on = part == Some(ColorPart::Pick) && self.picking != Picking::On;
        self.picking = if is_turned_on { Picking::On } else { Picking::Off };
    }

    pub fn let_go(&mut self) -> bool {
        self.held.take().is_some()
    }

    pub fn pull(&mut self, share: Share) -> Color {
        self.mix = match self.held {
            Some(ColorPart::Hue) => ColorMix { hue: share.across * FULL_TURN, ..self.mix },
            _ => ColorMix {
                saturation: share.across,
                brightness: 1.0 - share.down,
                ..self.mix
            },
        };

        self.mix.color()
    }

    pub fn take(&mut self, color: Color) {
        self.mix = ColorMix::of(color);
        self.picking = Picking::Done;
    }

    pub fn type_unit(&mut self, unit: u16) -> Option<Color> {
        if unit == CARRIAGE_RETURN {
            self.code = Code::Shown;
            return None;
        }

        let mut digits = match &self.code {
            Code::Typed(digits) => digits.clone(),
            Code::Shown | Code::Chosen => String::new(),
        };

        match char::from_u32(unit.into()).filter(char::is_ascii_hexdigit) {
            Some(digit) if digits.len() < CODE_DIGITS => digits.push(digit.to_ascii_uppercase()),
            None if unit == BACKSPACE => {
                digits.pop();
            }
            _ => return None,
        }

        let color = color_written(&digits);
        self.mix = color.map_or(self.mix, ColorMix::of);
        self.code = Code::Typed(digits);

        color
    }

    pub fn paste(&mut self, text: &str) -> Option<Color> {
        let color = color_written(text.trim().trim_start_matches('#'))?;
        self.mix = ColorMix::of(color);
        self.code = Code::Chosen;

        Some(color)
    }

    fn written(&self) -> String {
        match &self.code {
            Code::Typed(digits) => format!("#{digits}"),
            Code::Shown | Code::Chosen => self.mix.color().hex(),
        }
    }
}

impl ColorLook<'_> {
    pub fn size(&self) -> Size {
        Size { width: self.scale.px(WIDTH), height: self.scale.px(HEIGHT) }
    }

    pub fn places(&self, panel: Rect) -> [(ColorPart, Rect); 4] {
        let parts = self.parts(panel);

        [
            (ColorPart::Square, parts.square),
            (ColorPart::Hue, parts.hue_row),
            (ColorPart::Code, parts.code),
            (ColorPart::Pick, parts.pick),
        ]
    }

    pub fn part_at(&self, panel: Rect, at: Point) -> Option<ColorPart> {
        self.places(panel).into_iter().find(|(_, area)| area.contains(at)).map(|(part, _)| part)
    }

    pub fn pick_area(&self, panel: Rect) -> Rect {
        self.parts(panel).pick
    }

    pub fn share_at(&self, panel: Rect, part: ColorPart, at: Point) -> Share {
        let parts = self.parts(panel);

        match part {
            ColorPart::Hue => share_in(self.hue_span(parts.hue), at),
            ColorPart::Square | ColorPart::Code | ColorPart::Pick => share_in(parts.square, at),
        }
    }

    pub fn chrome(&self, panel: Rect, colors: &ColorPanel, (look, repaints): (BarLook, bool)) -> ColorChrome {
        let parts = self.parts(panel);

        ColorChrome {
            look,
            panel,
            shades: self.shades((parts.square, parts.hue), colors),
            sample: parts.sample,
            color: colors.mix.color(),
            code: self.code_box(parts.code, colors),
            pick: self.pick_button(parts.pick, colors),
            hint: self.hint(parts.hint, self.words(colors.picking, repaints)),
        }
    }

    pub fn shades(&self, (square, hue): (Rect, Rect), colors: &ColorPanel) -> Shades {
        let mix = colors.mix;
        let hue_share = Share { across: mix.hue / FULL_TURN, down: 0.0 };
        let hue_at = point_in(self.hue_span(hue), hue_share);

        Shades {
            square,
            pure: mix.pure(),
            square_mark: point_in(square, Share { across: mix.saturation, down: 1.0 - mix.brightness }),
            hue,
            hue_mark: Point { x: hue_at.x, y: hue.center().y },
            thumb: self.scale.px(THUMB),
        }
    }

    pub fn pick_button(&self, area: Rect, colors: &ColorPanel) -> PickButton {
        PickButton {
            area,
            is_on: colors.is_picking(),
            is_hovered: colors.hovered == Some(ColorPart::Pick),
        }
    }

    fn words(&self, picking: Picking, repaints: bool) -> &'static str {
        match (picking, repaints) {
            (Picking::On, _) => self.picking[0],
            (Picking::Done, _) => self.picking[1],
            (Picking::Off, true) => self.texts.color_repaints,
            (Picking::Off, false) => self.texts.color_for_the_next,
        }
    }

    pub fn code_box(&self, area: Rect, colors: &ColorPanel) -> FieldBox {
        let written = colors.written();
        let left = area.left + self.scale.px(CODE_PADDING);
        let width = self.measure.measure(&written, self.scale.px(TEXT_HEIGHT)).width;
        let text = self.label(&written, Rect { left, right: left + width, ..area }, TEXT_HEIGHT);
        let caret_left = text.area.right + 1;
        let inset = self.scale.px(CARET_INSET);

        let caret = Rect {
            left: caret_left,
            top: area.top + inset,
            right: caret_left + self.scale.px(CARET_WIDTH),
            bottom: area.bottom - inset,
        };

        FieldBox {
            area,
            text,
            is_focused: colors.code != Code::Shown,
            is_fresh: colors.code == Code::Chosen,
            caret: matches!(colors.code, Code::Typed(_)).then_some(caret),
        }
    }

    fn hint(&self, area: Rect, words: &str) -> Vec<Label> {
        let height = self.scale.px(HINT_LINE);

        let line_at = |index: i32| Rect {
            top: area.top + index * height,
            bottom: area.top + (index + 1) * height,
            ..area
        };

        words.lines().zip(0..).map(|(line, index)| self.label(line, line_at(index), HINT_HEIGHT)).collect()
    }

    pub fn phrase(&self, text: &str, area: Rect, height: f32) -> Label {
        Label {
            text: text.to_owned(),
            area,
            text_height: self.scale.nearest_px(height),
        }
    }

    pub fn label(&self, text: &str, area: Rect, height: i32) -> Label {
        Label {
            text: text.to_owned(),
            area,
            text_height: self.scale.px(height),
        }
    }

    pub fn hue_span(&self, track: Rect) -> Rect {
        let reach = self.scale.px(HUE_REACH);

        Rect {
            left: track.left + reach,
            right: track.right - reach,
            ..track
        }
    }

    fn parts(&self, panel: Rect) -> Parts {
        let px = |logical| self.scale.px(logical);
        let inner = panel.deflated(px(PADDING));
        let square = Rect { right: inner.left + px(SQUARE_WIDTH), ..inner };
        let column = Rect { left: square.right + px(COLUMN_GAP), ..inner };

        let band = |top: i32, height: i32| Rect {
            top: inner.top + px(top),
            bottom: inner.top + px(top + height),
            ..column
        };

        let row = band(ROW_TOP, ROW_HEIGHT);
        let sample = Rect { right: row.left + row.height(), ..row };
        let pick = Rect { left: row.right - row.height(), ..row };
        let code = Rect {
            left: sample.right + px(ROW_GAP),
            right: pick.left - px(ROW_GAP),
            ..row
        };

        Parts {
            square,
            hue: band(TRACK_TOP, TRACK_HEIGHT),
            hue_row: Rect { bottom: row.top, ..inner }.intersection(column).unwrap_or_default(),
            sample,
            code,
            pick,
            hint: Rect { top: inner.top + px(HINT_TOP), ..column },
        }
    }
}

pub fn share_in(area: Rect, at: Point) -> Share {
    let share = |distance: i32, length: i32| (distance as f32 / (length - 1).max(1) as f32).clamp(0.0, 1.0);

    Share {
        across: share(at.x - area.left, area.width()),
        down: share(at.y - area.top, area.height()),
    }
}

pub fn point_in(area: Rect, share: Share) -> Point {
    let along = |start: i32, length: i32, share: f32| start + (share * (length - 1) as f32).round() as i32;

    Point {
        x: along(area.left, area.width(), share.across),
        y: along(area.top, area.height(), share.down),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::texts::{ENGLISH, PORTUGUESE};

    const PANEL: Rect = Rect { left: 100, top: 200, right: 468, bottom: 310 };

    struct FixedWidth;

    impl TextMeasure for FixedWidth {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: text.chars().count() as i32 * 6, height }
        }
    }

    fn look() -> ColorLook<'static> {
        ColorLook {
            scale: Scale::from_dpi(96),
            measure: &FixedWidth,
            texts: &PORTUGUESE,
            picking: [PORTUGUESE.color_picking, PORTUGUESE.color_picked],
        }
    }

    fn shown(colors: &ColorPanel) -> ColorChrome {
        look().chrome(PANEL, colors, (BarLook::Floating, true))
    }

    fn opened(number: u32) -> ColorPanel {
        let mut colors = ColorPanel::default();
        colors.open(Color::from_bgra(number));

        colors
    }

    fn typed(colors: &mut ColorPanel, text: &str) -> Option<Color> {
        text.encode_utf16().filter_map(|unit| colors.type_unit(unit)).last()
    }

    #[test]
    fn every_piece_stands_inside_the_panel_without_touching_another() {
        let chrome = shown(&opened(0x00A695));
        let hint_ends = chrome.hint.iter().map(|line| line.area.bottom).max().unwrap();
        let pieces = [chrome.shades.square, chrome.shades.hue, chrome.sample, chrome.code.area, chrome.pick.area];

        assert_eq!(chrome.panel.size(), look().size());
        assert!(pieces.iter().all(|piece| piece.intersection(PANEL.deflated(PADDING)) == Some(*piece)));
        assert!(
            pieces
                .iter()
                .enumerate()
                .all(|(index, piece)| { pieces[index + 1..].iter().all(|other| piece.intersection(*other).is_none()) })
        );
        assert!(chrome.code.area.bottom < chrome.hint[0].area.top && hint_ends <= PANEL.bottom);
    }

    #[test]
    fn the_marks_follow_the_pointer_to_the_ends_of_the_square_and_of_the_hue() {
        let mut colors = opened(0x00A695);
        let square = shown(&colors).shades.square;
        colors.press(Some(ColorPart::Square));
        let beyond = Point { x: square.right + 90, y: square.top - 90 };
        let color = colors.pull(look().share_at(PANEL, ColorPart::Square, beyond));

        assert_eq!(color, shown(&colors).shades.pure);
        assert_eq!(shown(&colors).shades.square_mark, Point { x: square.right - 1, y: square.top });

        colors.press(Some(ColorPart::Hue));
        let red = colors.pull(look().share_at(PANEL, ColorPart::Hue, Point { x: PANEL.right, y: 220 }));

        assert_eq!(red.hex(), "#FF0000");
        assert_eq!(shown(&colors).shades.square_mark, Point { x: square.right - 1, y: square.top });
    }

    #[test]
    fn the_hue_stays_while_the_color_goes_through_black() {
        let mut colors = opened(0x00A695);
        let pure = shown(&colors).shades.pure;
        colors.press(Some(ColorPart::Square));
        let black = colors.pull(Share { across: 0.3, down: 1.0 });

        assert_eq!((black.hex().as_str(), shown(&colors).shades.pure), ("#000000", pure));
    }

    #[test]
    fn a_code_typed_over_the_old_one_counts_when_it_is_whole() {
        let mut colors = opened(0x00A695);
        colors.press(Some(ColorPart::Code));

        assert!(shown(&colors).code.is_fresh && colors.is_writing());
        assert_eq!(typed(&mut colors, "#1a73"), None);
        assert_eq!((shown(&colors).code.text.text.as_str(), shown(&colors).color.hex().as_str()), ("#1A73", "#00A695"));
        assert_eq!(typed(&mut colors, "e8f").map(Color::hex).as_deref(), Some("#1A73E8"));

        colors.type_unit(BACKSPACE);

        assert_eq!(shown(&colors).code.text.text, "#1A73E");

        colors.type_unit(CARRIAGE_RETURN);

        assert_eq!(shown(&colors).code.text.text, "#1A73E8");
        assert!(!colors.is_writing());
    }

    #[test]
    fn a_pasted_code_may_bring_its_hash_and_spaces_and_other_text_is_left_out() {
        let mut colors = opened(0x00A695);
        colors.press(Some(ColorPart::Code));

        assert_eq!(colors.paste("rgb(1, 2, 3)"), None);
        assert!(colors.is_writing());
        assert_eq!(colors.paste(" #1a73e8\r\n").map(Color::hex).as_deref(), Some("#1A73E8"));
        assert_eq!(shown(&colors).code.text.text, "#1A73E8");
        assert!(colors.is_writing());
        assert_eq!(colors.type_unit(CARRIAGE_RETURN), None);
        assert!(!colors.is_writing());
    }

    #[test]
    fn the_hint_says_what_happens_now() {
        let mut colors = opened(0x00A695);
        let hint = |colors: &ColorPanel, repaints: bool| {
            let lines = look().chrome(PANEL, colors, (BarLook::Floating, repaints)).hint;

            lines.into_iter().map(|line| line.text).collect::<Vec<_>>().join("\n")
        };

        assert_eq!(hint(&colors, false), PORTUGUESE.color_for_the_next);
        assert_eq!(hint(&colors, true), PORTUGUESE.color_repaints);

        colors.press(Some(ColorPart::Pick));

        assert!(colors.is_picking() && shown(&colors).pick.is_on);
        assert_eq!(hint(&colors, true), PORTUGUESE.color_picking);

        colors.take(Color::from_bgra(0x12_3456));

        assert_eq!((colors.is_picking(), shown(&colors).color.hex().as_str()), (false, "#123456"));
        assert_eq!(hint(&colors, true), PORTUGUESE.color_picked);
        assert!([&PORTUGUESE, &ENGLISH].iter().all(|texts| texts.color_picking.lines().count() == 2));
    }
}
