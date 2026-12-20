use super::{
    chrome::{Label, label_size},
    ports::TextMeasure,
};
use crate::domain::{
    exact_size::{PRESETS, RATIOS, Ratio},
    geometry::{Point, Rect, Scale, Size},
    texts::Texts,
};

const TEXT_HEIGHT: i32 = 12;
const PANEL_WIDTH: i32 = 268;
const PANEL_GAP: i32 = 6;
const PADDING: i32 = 10;
const SECTION_GAP: i32 = 10;
const CAPTION: i32 = 15;
const CAPTION_GAP: i32 = 3;
const FIELD_HEIGHT: i32 = 28;
const FIELD_PADDING: i32 = 8;
const INLINE_GAP: i32 = 6;
const TIMES_WIDTH: i32 = 10;
const BUTTON_PADDING: i32 = 10;
const TRACK_INSET: i32 = 2;
const SEGMENT_HEIGHT: i32 = 26;
const SEGMENT_GAP: i32 = 2;
const ROW_HEIGHT: i32 = 28;
const ROW_GAP: i32 = 2;
const ROW_PADDING: i32 = 8;
const HINT_GAP: i32 = 8;
const CARET_WIDTH: i32 = 1;
const CARET_INSET: i32 = 7;
const CHEVRON_WIDTH: i32 = 24;
const LOCK_WIDTH: i32 = 24;
const CHIP_PADDING: i32 = 7;
const CHIP_ICON: i32 = 11;
const CHIP_ICON_GAP: i32 = 4;
const CHECK: i32 = 12;
const CHECK_GAP: i32 = 5;
const LABEL_PADDING: i32 = 7;
const DIVIDER: i32 = 1;
const DIVIDER_INSET: i32 = 1;
const FIELD_DIGITS: usize = 5;
const BACKSPACE: u16 = 0x08;
const TIMES: &str = "×";
const PRESET_NOTES: [Option<&str>; 4] = [Some("HD"), Some("Full HD"), None, Some("4:3")];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormPart {
    Field(usize),
    Apply,
    Ratio(usize),
    Preset(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeButton {
    Lock,
    Chevron,
}

#[derive(Default)]
pub struct SizeForm {
    is_open: bool,
    fields: [String; 2],
    focus: usize,
    is_fresh: bool,
    ratio: Ratio,
    hovered: Option<FormPart>,
    is_confirmed: bool,
    is_confirming: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SizeBadge {
    pub label: Label,
    pub text_area: Rect,
    pub check: Option<Rect>,
    pub chip: Option<Chip>,
    pub lock: Rect,
    pub chevron: Rect,
    pub dividers: Vec<Rect>,
    pub is_locked: bool,
    pub is_lock_lit: bool,
    pub is_lit: bool,
    pub is_open: bool,
    pub is_confirmed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chip {
    pub icon: Rect,
    pub text: Label,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FormChrome {
    pub panel: Rect,
    pub captions: Vec<Label>,
    pub fields: Vec<FieldBox>,
    pub times: Label,
    pub apply: Choice,
    pub track: Rect,
    pub ratios: Vec<Choice>,
    pub presets: Vec<PresetRow>,
    pub divider: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldBox {
    pub area: Rect,
    pub text: Label,
    pub is_focused: bool,
    pub is_fresh: bool,
    pub caret: Option<Rect>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub area: Rect,
    pub text: Label,
    pub is_chosen: bool,
    pub is_hovered: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PresetRow {
    pub area: Rect,
    pub size: Label,
    pub note: Label,
    pub is_hovered: bool,
}

pub struct FormLook<'a> {
    pub scale: Scale,
    pub measure: &'a dyn TextMeasure,
    pub texts: &'static Texts,
}

struct Parts {
    captions: [Rect; 5],
    fields: [Rect; 2],
    times: Rect,
    apply: Rect,
    track: Rect,
    segments: Vec<Rect>,
    rows: Vec<Rect>,
    divider: Rect,
    bottom: i32,
}

impl SizeForm {
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn ratio(&self) -> Ratio {
        self.ratio
    }

    pub fn open(&mut self, size: Size) {
        self.is_open = true;
        self.fields = [size.width.to_string(), size.height.to_string()];
        self.focus = 0;
        self.is_fresh = true;
        self.hovered = None;
    }

    pub fn close(&mut self) -> bool {
        let was_open = self.is_open;
        self.is_open = false;
        self.hovered = None;

        was_open
    }

    pub fn hover(&mut self, part: Option<FormPart>) -> bool {
        let part = part.filter(|_| self.is_open);
        let changed = part != self.hovered;
        self.hovered = part;

        changed
    }

    pub fn type_unit(&mut self, unit: u16) -> bool {
        if !self.is_open {
            return false;
        }

        let digit = char::from_u32(unit.into()).filter(char::is_ascii_digit);
        let field = &mut self.fields[self.focus];

        match (unit, digit, self.is_fresh) {
            (BACKSPACE, _, true) => field.clear(),
            (BACKSPACE, _, false) => {
                field.pop();
            }
            (_, Some(digit), true) => *field = digit.to_string(),
            (_, Some(digit), false) if field.len() < FIELD_DIGITS => field.push(digit),
            _ => return true,
        }

        self.is_fresh = false;
        self.follow();

        true
    }

    pub fn switch_field(&mut self) {
        self.focus = 1 - self.focus;
        self.is_fresh = true;
    }

    pub fn press(&mut self, part: FormPart) -> Option<Size> {
        match part {
            FormPart::Field(index) => {
                self.focus = index;
                self.is_fresh = true;
                None
            }
            FormPart::Apply => self.wanted(),
            FormPart::Ratio(index) => {
                self.ratio = RATIOS[index];
                self.follow();
                None
            }
            FormPart::Preset(index) => {
                let size = PRESETS[index];

                if self.ratio != Ratio::Free {
                    self.ratio = Ratio::matching(size);
                }

                Some(size)
            }
        }
    }

    pub fn wanted(&self) -> Option<Size> {
        let [width, height] = self.fields.clone().map(|field| field.parse::<i32>().ok().filter(|side| *side > 0));

        Some(Size { width: width?, height: height? })
    }

    pub fn confirm(&mut self) {
        self.close();
        self.is_confirmed = true;
        self.is_confirming = true;
    }

    pub fn takes_confirmation(&mut self) -> bool {
        std::mem::take(&mut self.is_confirming)
    }

    pub fn end_confirmation(&mut self) -> bool {
        std::mem::take(&mut self.is_confirmed)
    }

    fn follow(&mut self) {
        let Ok(side) = self.fields[self.focus].parse::<i32>() else {
            return;
        };

        let other = [Ratio::height_for, Ratio::width_for][self.focus](self.ratio, side);

        if let Some(other) = other {
            self.fields[1 - self.focus] = other.to_string();
        }
    }
}

impl FormLook<'_> {
    pub fn badge_size(&self, text: &str, form: &SizeForm) -> Size {
        let size = label_size(text, self.measure, self.scale);

        Size { width: size.width + self.extras(form), ..size }
    }

    pub fn badge(
        &self,
        text: String,
        origin: Point,
        form: &SizeForm,
        hovered: Option<BadgeButton>,
        is_locked: bool,
    ) -> SizeBadge {
        let px = |logical| self.scale.px(logical);
        let area = Rect::sized(origin, self.badge_size(&text, form));
        let mut left = area.left + px(LABEL_PADDING);
        let check = form.is_confirmed.then(|| self.square_at(left, area, CHECK));
        left += check.map_or(0, |_| px(CHECK + CHECK_GAP));
        let text_area = Rect { left, right: left + self.width_of(&text), ..area };
        left = text_area.right + px(LABEL_PADDING);
        let mut dividers = Vec::new();

        let chip = form.ratio.name().map(|name| {
            dividers.push(self.divider_at(left, area));
            let icon = self.square_at(left + px(DIVIDER + CHIP_PADDING), area, CHIP_ICON);
            let text_left = icon.right + px(CHIP_ICON_GAP);
            let text = self.label(
                name,
                Rect {
                    left: text_left,
                    right: text_left + self.width_of(name),
                    ..area
                },
            );
            left = text.area.right + px(CHIP_PADDING);

            Chip { icon, text }
        });

        dividers.push(self.divider_at(left, area));
        let lock = Rect {
            left: left + px(DIVIDER),
            right: left + px(DIVIDER + LOCK_WIDTH),
            ..area
        };
        dividers.push(self.divider_at(lock.right, area));
        let chevron = Rect { left: lock.right + px(DIVIDER), ..area };

        SizeBadge {
            label: Label { text, area, text_height: px(TEXT_HEIGHT) },
            text_area,
            check,
            chip,
            lock,
            chevron,
            dividers,
            is_locked,
            is_lock_lit: hovered == Some(BadgeButton::Lock),
            is_lit: hovered == Some(BadgeButton::Chevron) || form.is_open,
            is_open: form.is_open,
            is_confirmed: form.is_confirmed,
        }
    }

    pub fn panel(&self, badge: Rect, stage: Rect) -> Rect {
        let gap = self.scale.px(PANEL_GAP);
        let size = Size {
            width: self.scale.px(PANEL_WIDTH),
            height: self.parts(Point::default()).bottom,
        };
        let below = badge.bottom + gap;
        let above = badge.top - gap - size.height;
        let top = if below + size.height <= stage.bottom { below } else { above.max(stage.top) };
        let left = badge.left.min(stage.right - size.width).max(stage.left);

        Rect::sized(Point { x: left, y: top }, size)
    }

    pub fn part_at(&self, panel: Rect, at: Point) -> Option<FormPart> {
        let parts = self.parts(panel.origin());
        let find = |areas: &[Rect]| areas.iter().position(|area| area.contains(at));

        let field = find(&parts.fields).map(FormPart::Field);
        let apply = parts.apply.contains(at).then_some(FormPart::Apply);
        let ratio = find(&parts.segments).map(FormPart::Ratio);
        let preset = find(&parts.rows).map(FormPart::Preset);

        field.or(apply).or(ratio).or(preset)
    }

    pub fn chrome(&self, panel: Rect, form: &SizeForm) -> FormChrome {
        let parts = self.parts(panel.origin());
        let texts = self.texts;
        let words = [texts.size_width, texts.size_height, texts.size_ratio, texts.size_presets, texts.size_enter];
        let captions = words.into_iter().zip(parts.captions).map(|(word, area)| self.left_label(word, area)).collect();
        let is_hovered = |part| form.hovered == Some(part);

        let field = |(index, area): (usize, Rect)| {
            let inner = Rect { left: area.left + self.scale.px(FIELD_PADDING), ..area };
            let text = self.left_label(&form.fields[index], inner);
            let is_focused = form.focus == index;
            let caret_inset = self.scale.px(CARET_INSET);
            let caret = (is_focused && !form.is_fresh).then(|| Rect {
                left: text.area.right + 1,
                top: area.top + caret_inset,
                right: text.area.right + 1 + self.scale.px(CARET_WIDTH),
                bottom: area.bottom - caret_inset,
            });

            FieldBox { area, text, is_focused, is_fresh: form.is_fresh, caret }
        };

        let ratio = |(index, area): (usize, &Rect)| Choice {
            area: *area,
            text: self.label(RATIOS[index].name().unwrap_or(texts.size_free), *area),
            is_chosen: form.ratio == RATIOS[index],
            is_hovered: is_hovered(FormPart::Ratio(index)),
        };

        let preset = |(index, area): (usize, &Rect)| {
            let padding = self.scale.px(ROW_PADDING);
            let inner = Rect {
                left: area.left + padding,
                right: area.right - padding,
                ..*area
            };
            let size = PRESETS[index];
            let note = PRESET_NOTES[index].unwrap_or(texts.size_square);
            let note_area = Rect { left: inner.right - self.width_of(note), ..inner };

            PresetRow {
                area: *area,
                size: self.left_label(&format!("{} {TIMES} {}", size.width, size.height), inner),
                note: self.label(note, note_area),
                is_hovered: is_hovered(FormPart::Preset(index)),
            }
        };

        FormChrome {
            panel,
            captions,
            fields: parts.fields.into_iter().enumerate().map(field).collect(),
            times: self.label(TIMES, parts.times),
            apply: Choice {
                area: parts.apply,
                text: self.label(texts.size_apply, parts.apply),
                is_chosen: false,
                is_hovered: is_hovered(FormPart::Apply),
            },
            track: parts.track,
            ratios: parts.segments.iter().enumerate().map(ratio).collect(),
            presets: parts.rows.iter().enumerate().map(preset).collect(),
            divider: parts.divider,
        }
    }

    fn parts(&self, origin: Point) -> Parts {
        let px = |logical| self.scale.px(logical);
        let inner_left = origin.x + px(PADDING);
        let inner_right = origin.x + px(PANEL_WIDTH) - px(PADDING);
        let band = |top: i32, height: i32| Rect {
            left: inner_left,
            top,
            right: inner_right,
            bottom: top + height,
        };

        let caption_top = origin.y + px(PADDING);
        let field_top = caption_top + px(CAPTION) + px(CAPTION_GAP);
        let field_band = band(field_top, px(FIELD_HEIGHT));
        let apply_width = self.width_of(self.texts.size_apply) + 2 * px(BUTTON_PADDING);
        let gap = px(INLINE_GAP);
        let field_width = (field_band.width() - apply_width - px(TIMES_WIDTH) - 3 * gap) / 2;
        let first = Rect { right: inner_left + field_width, ..field_band };
        let times = Rect {
            left: first.right + gap,
            right: first.right + gap + px(TIMES_WIDTH),
            ..field_band
        };
        let second = Rect {
            left: times.right + gap,
            right: times.right + gap + field_width,
            ..field_band
        };
        let apply = Rect { left: inner_right - apply_width, ..field_band };

        let ratio_caption_top = field_band.bottom + px(SECTION_GAP);
        let track = band(ratio_caption_top + px(CAPTION) + px(CAPTION_GAP), px(SEGMENT_HEIGHT) + 2 * px(TRACK_INSET));
        let inset = px(TRACK_INSET);
        let segment_gap = px(SEGMENT_GAP);
        let count = RATIOS.len() as i32;
        let segment_width = (track.width() - 2 * inset - (count - 1) * segment_gap) / count;
        let segments = (0..count)
            .map(|index| {
                let left = track.left + inset + index * (segment_width + segment_gap);
                Rect {
                    left,
                    top: track.top + inset,
                    right: left + segment_width,
                    bottom: track.bottom - inset,
                }
            })
            .collect();

        let presets_caption_top = track.bottom + px(SECTION_GAP);
        let rows_top = presets_caption_top + px(CAPTION) + px(CAPTION_GAP);
        let rows: Vec<Rect> = (0..PRESETS.len() as i32)
            .map(|index| band(rows_top + index * (px(ROW_HEIGHT) + px(ROW_GAP)), px(ROW_HEIGHT)))
            .collect();

        let rows_bottom = rows.last().map_or(rows_top, |row| row.bottom);
        let divider = band(rows_bottom + px(SECTION_GAP), px(DIVIDER));
        let hint_top = divider.bottom + px(HINT_GAP);

        Parts {
            captions: [
                Rect { top: caption_top, bottom: caption_top + px(CAPTION), ..first },
                Rect {
                    top: caption_top,
                    bottom: caption_top + px(CAPTION),
                    ..second
                },
                band(ratio_caption_top, px(CAPTION)),
                band(presets_caption_top, px(CAPTION)),
                band(hint_top, px(CAPTION)),
            ],
            fields: [first, second],
            times,
            apply,
            track,
            segments,
            rows,
            divider,
            bottom: hint_top + px(CAPTION) + px(PADDING) - origin.y,
        }
    }

    fn extras(&self, form: &SizeForm) -> i32 {
        let px = |logical| self.scale.px(logical);
        let check = if form.is_confirmed { px(CHECK + CHECK_GAP) } else { 0 };
        let chip_room = px(DIVIDER + 2 * CHIP_PADDING + CHIP_ICON + CHIP_ICON_GAP);
        let chip = form.ratio.name().map_or(0, |name| chip_room + self.width_of(name));

        check + chip + px(DIVIDER + LOCK_WIDTH + DIVIDER + CHEVRON_WIDTH)
    }

    fn square_at(&self, left: i32, area: Rect, side: i32) -> Rect {
        let side = self.scale.px(side);
        let top = area.top + (area.height() - side) / 2;

        Rect { left, top, right: left + side, bottom: top + side }
    }

    fn divider_at(&self, left: i32, area: Rect) -> Rect {
        let inset = self.scale.px(DIVIDER_INSET);

        Rect {
            left,
            top: area.top + inset,
            right: left + self.scale.px(DIVIDER),
            bottom: area.bottom - inset,
        }
    }

    fn width_of(&self, text: &str) -> i32 {
        self.measure.measure(text, self.scale.px(TEXT_HEIGHT)).width
    }

    fn label(&self, text: &str, area: Rect) -> Label {
        Label {
            text: text.to_string(),
            area,
            text_height: self.scale.px(TEXT_HEIGHT),
        }
    }

    fn left_label(&self, text: &str, area: Rect) -> Label {
        self.label(text, Rect { right: area.left + self.width_of(text), ..area })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::texts::PORTUGUESE;

    const STAGE: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };

    struct HalfHeightPerCharacter;

    impl TextMeasure for HalfHeightPerCharacter {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: text.chars().count() as i32 * height / 2, height }
        }
    }

    fn look() -> FormLook<'static> {
        FormLook {
            scale: Scale::from_dpi(96),
            measure: &HalfHeightPerCharacter,
            texts: &PORTUGUESE,
        }
    }

    fn opened() -> SizeForm {
        let mut form = SizeForm::default();
        form.open(Size { width: 1190, height: 276 });

        form
    }

    fn typed(form: &mut SizeForm, text: &str) {
        text.encode_utf16().for_each(|unit| {
            form.type_unit(unit);
        });
    }

    #[test]
    fn the_first_digit_replaces_the_side_and_the_next_ones_add_up_to_five() {
        let mut form = opened();
        typed(&mut form, "12a3456789");
        let width = form.fields[0].clone();
        form.type_unit(BACKSPACE);

        assert_eq!(width, "12345");
        assert_eq!(form.fields[0], "1234");
        assert_eq!(form.fields[1], "276");
    }

    #[test]
    fn backspace_on_a_fresh_side_clears_it_and_an_empty_side_applies_nothing() {
        let mut form = opened();
        form.switch_field();
        form.type_unit(BACKSPACE);

        assert_eq!(form.fields[1], "");
        assert_eq!(form.wanted(), None);
        assert_eq!(form.press(FormPart::Apply), None);
    }

    #[test]
    fn with_a_ratio_the_typed_side_drives_the_other_one() {
        let mut form = opened();
        form.press(FormPart::Ratio(3));
        let height_from_width = form.fields[1].clone();
        form.press(FormPart::Field(1));
        typed(&mut form, "900");

        assert_eq!(height_from_width, "669");
        assert_eq!(form.fields[0], "1600");
        assert_eq!(form.wanted(), Some(Size { width: 1600, height: 900 }));
    }

    #[test]
    fn a_ready_size_keeps_a_free_ratio_free_and_moves_a_chosen_one_to_its_own() {
        let mut free = opened();
        let mut tied = opened();
        tied.press(FormPart::Ratio(1));

        assert_eq!(free.press(FormPart::Preset(1)), Some(Size { width: 1920, height: 1080 }));
        assert_eq!(free.ratio(), Ratio::Free);
        tied.press(FormPart::Preset(3));
        assert_eq!(tied.ratio(), Ratio::Classic);
    }

    #[test]
    fn typing_does_nothing_while_the_form_is_closed_and_hover_ends_when_it_closes() {
        let mut form = SizeForm::default();
        let typed_while_closed = form.type_unit(u16::from(b'7'));
        form.open(Size { width: 10, height: 10 });
        form.hover(Some(FormPart::Apply));
        form.close();

        assert!(!typed_while_closed);
        assert_eq!(form.hovered, None);
    }

    #[test]
    fn the_panel_opens_under_the_badge_or_above_it_near_the_bottom_and_stays_on_the_stage() {
        let look = look();
        let badge = Rect { left: 400, top: 66, right: 520, bottom: 90 };
        let low = Rect { left: 1800, top: 1000, right: 1920, bottom: 1024 };
        let under = look.panel(badge, STAGE);
        let over = look.panel(low, STAGE);

        assert_eq!((under.left, under.top), (400, 96));
        assert_eq!((over.bottom, over.right), (994, 1920));
    }

    #[test]
    fn every_drawn_part_answers_a_press_on_it() {
        let look = look();
        let form = opened();
        let panel = look.panel(Rect { left: 400, top: 66, right: 520, bottom: 90 }, STAGE);
        let chrome = look.chrome(panel, &form);
        let part_at = |area: Rect| look.part_at(panel, area.center());

        assert_eq!(part_at(chrome.fields[1].area), Some(FormPart::Field(1)));
        assert_eq!(part_at(chrome.apply.area), Some(FormPart::Apply));
        assert_eq!(part_at(chrome.ratios[4].area), Some(FormPart::Ratio(4)));
        assert_eq!(part_at(chrome.presets[2].area), Some(FormPart::Preset(2)));
        assert_eq!(part_at(chrome.divider), None);
        assert_eq!(chrome.ratios[0].text.text, "Livre");
        assert_eq!(chrome.presets[2].note.text, "quadrado");
    }

    #[test]
    fn the_badge_grows_for_the_check_and_the_ratio_and_ends_with_the_chevron() {
        let look = look();
        let mut form = opened();
        let plain = look.badge("600 × 400".into(), Point::default(), &form, None, false);
        form.press(FormPart::Ratio(3));
        form.confirm();
        let full = look.badge("600 × 400".into(), Point::default(), &form, None, false);

        assert_eq!(plain.chevron.right, plain.label.area.right);
        assert_eq!((plain.lock.right + 1, plain.lock.width()), (plain.chevron.left, 24));
        assert_eq!(plain.dividers.len(), 2);
        assert_eq!(full.label.area.width() - plain.label.area.width(), 17 + 30 + 24);
        assert!(full.check.is_some() && full.chip.as_ref().is_some_and(|chip| chip.text.text == "16:9"));
        assert!(full.is_confirmed && !full.is_open && !full.is_lit);
    }
}
