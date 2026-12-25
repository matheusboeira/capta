use super::{ports::TextMeasure, video_editor::Control, video_layout::EditorLayout};
use crate::domain::geometry::{Point, Rect, Size};

pub const WARNING_TEXT: f32 = 13.2;
pub const TOLD_TEXT: f32 = 13.0;

const BOTTOM: i32 = 18;
const SIDE: i32 = 18;
const GAP: i32 = 12;
const MARK: i32 = 16;
const CUT: &str = "…";

#[derive(Clone, Copy)]
pub struct ButtonForm {
    pub control: Control,
    pub words: &'static str,
    pub text: f32,
    height: i32,
    padding: i32,
    icon: i32,
    gap: i32,
}

impl ButtonForm {
    pub fn save_and_close(words: &'static str) -> ButtonForm {
        ButtonForm {
            control: Control::SaveAndClose,
            words,
            text: 13.0,
            height: 30,
            padding: 16,
            icon: 16,
            gap: 8,
        }
    }

    pub fn show_in_folder(words: &'static str) -> ButtonForm {
        ButtonForm {
            control: Control::Folder,
            words,
            text: 12.5,
            height: 28,
            padding: 15,
            icon: 14,
            gap: 8,
        }
    }
}

pub struct NoticeForm {
    pub words: String,
    pub text: f32,
    pub is_marked: bool,
    pub button: Option<ButtonForm>,
}

pub struct NoticeButton {
    pub form: ButtonForm,
    pub area: Rect,
    pub icon: Rect,
    pub words: Rect,
}

pub struct NoticeLook {
    pub area: Rect,
    pub mark: Option<Rect>,
    pub words: (String, Rect),
    pub text: f32,
    pub button: Option<NoticeButton>,
}

impl NoticeLook {
    pub fn new(layout: &EditorLayout, measure: &dyn TextMeasure, form: NoticeForm) -> NoticeLook {
        let (scale, desk) = (layout.scale, layout.desk());
        let wide = |text: &str, height: f32| measure.measure(text, scale.exact_px(height).round() as i32).width;
        let [height, left, right] = paddings(&form).map(|logical| scale.px(logical));
        let (mark, gap) = (scale.px(MARK), scale.px(GAP));
        let before = left + [0, mark + gap][usize::from(form.is_marked)];
        let button_width = form.button.map_or(0, |button| {
            wide(button.words, button.text) + scale.px(button.icon + button.gap + 2 * button.padding)
        });
        let after = right + button_width + [0, gap][usize::from(form.button.is_some())];
        let room = desk.width() - 2 * scale.px(SIDE) - before - after;
        let words = cut_to_fit(form.words, room, |text| wide(text, form.text));
        let words_width = wide(&words, form.text);
        let size = Size { width: before + words_width + after, height };
        let corner = Point {
            x: desk.left + (desk.width() - size.width) / 2,
            y: desk.bottom - scale.px(BOTTOM) - height,
        };
        let area = Rect::sized(corner, size);
        let start = area.left + before;

        NoticeLook {
            area,
            mark: form.is_marked.then(|| middle_square(area, area.left + left, mark)),
            words: (words, Rect { left: start, right: start + words_width, ..area }),
            text: form.text,
            button: form.button.map(|form| placed(layout, form, area, [area.right - right, button_width])),
        }
    }
}

fn paddings(form: &NoticeForm) -> [i32; 3] {
    match form.button.map(|button| button.control) {
        Some(Control::SaveAndClose) => [44, 18, 7],
        Some(_) => [42, 16, 7],
        None => [42, 16, 16],
    }
}

fn placed(layout: &EditorLayout, form: ButtonForm, pill: Rect, [right, width]: [i32; 2]) -> NoticeButton {
    let height = layout.scale.px(form.height);
    let corner = Point { x: right - width, y: pill.top + (pill.height() - height) / 2 };
    let area = Rect::sized(corner, Size { width, height });
    let icon = middle_square(area, area.left + layout.scale.px(form.padding), layout.scale.px(form.icon));

    NoticeButton {
        form,
        area,
        icon,
        words: Rect {
            left: icon.right + layout.scale.px(form.gap),
            right: area.right,
            ..area
        },
    }
}

fn middle_square(row: Rect, left: i32, side: i32) -> Rect {
    let corner = Point { x: left, y: row.top + (row.height() - side) / 2 };

    Rect::sized(corner, Size { width: side, height: side })
}

fn cut_to_fit(words: String, room: i32, wide: impl Fn(&str) -> i32) -> String {
    if wide(&words) <= room {
        return words;
    }

    let letters: Vec<char> = words.chars().collect();
    let shortened = |count: usize| letters[..count].iter().collect::<String>() + CUT;

    (0..letters.len()).rev().map(shortened).find(|words| wide(words) <= room).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::geometry::Scale;

    struct HalfHeight;

    impl TextMeasure for HalfHeight {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: text.chars().count() as i32 * height / 2, height }
        }
    }

    fn look_of(words: &str, button: Option<ButtonForm>, width: i32) -> (EditorLayout, NoticeLook) {
        let layout = EditorLayout {
            window: Size { width, height: 800 },
            scale: Scale::from_dpi(96),
            video: Size { width: 1280, height: 720 },
            length: 24_000,
        };
        let form = NoticeForm {
            words: words.into(),
            text: TOLD_TEXT,
            is_marked: true,
            button,
        };

        (layout, NoticeLook::new(&layout, &HalfHeight, form))
    }

    #[test]
    fn a_notice_stands_in_the_middle_of_the_desk_with_its_button_at_the_end() {
        let button = ButtonForm::show_in_folder("Mostrar na pasta");
        let (layout, look) = look_of("Salvo em Vídeos: take.mp4", Some(button), 1280);
        let (desk, shown) = (layout.desk(), look.button.unwrap());

        assert!((look.area.left - desk.left - (desk.right - look.area.right)).abs() <= 1);
        assert_eq!((look.area.height(), desk.bottom - look.area.bottom), (42, 18));
        assert_eq!((shown.area.height(), look.area.right - shown.area.right), (28, 7));
        assert_eq!(shown.area.left - look.words.1.right, 12);
        assert_eq!(look.words.1.left - look.mark.unwrap().right, 12);
    }

    #[test]
    fn a_long_name_is_cut_so_the_notice_and_its_button_stay_inside_the_window() {
        let button = ButtonForm::show_in_folder("Mostrar na pasta");
        let (layout, look) = look_of(&"nome".repeat(80), Some(button), 980);

        assert!(look.words.0.ends_with(CUT));
        assert!(look.area.left >= layout.desk().left && look.area.right <= layout.desk().right);
        assert!(look.words.1.right < look.button.unwrap().area.left);
    }
}
