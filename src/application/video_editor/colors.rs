use super::*;
use crate::{
    application::color_panel::{ColorChrome, ColorLook},
    domain::toolbar::BarLook,
};

impl VideoEditor {
    pub fn with_own_color(self, own_color: Color) -> VideoEditor {
        VideoEditor { own_color, ..self }
    }

    pub fn own_color(&self) -> Color {
        self.own_color
    }

    pub fn shown_own_color(&self) -> Color {
        self.chosen_color().filter(is_off_the_palette).unwrap_or(self.own_color)
    }

    pub fn has_a_color_of_its_own(&self) -> bool {
        self.chosen_color().is_some_and(|color| is_off_the_palette(&color))
    }

    pub fn color_chrome(&self) -> Option<ColorChrome> {
        let use_of_the_color = (BarLook::Column, self.picked.is_some());

        self.color_area().map(|area| self.color_look().chrome(area, &self.colors, use_of_the_color))
    }

    pub fn is_pulling_a_color(&self) -> bool {
        matches!(self.drag, Some(Drag::Color))
    }

    pub fn areas_of_the_color(&self) -> Vec<Rect> {
        self.color_area().into_iter().chain([self.layout.column(), self.layout.lanes()]).collect()
    }

    pub fn is_writing_a_color(&self) -> bool {
        self.colors.is_writing()
    }

    pub fn type_unit(&mut self, unit: u16) -> bool {
        if !self.is_writing_a_color() {
            return false;
        }

        let color = self.colors.type_unit(unit);
        self.mix_color(color);

        true
    }

    pub fn paste(&mut self, text: &str) {
        let color = self.colors.paste(text);
        self.mix_color(color);
    }

    pub fn take_color(&mut self, color: Color) {
        self.colors.take(color);
        self.mix_color(Some(color));
    }

    pub(super) fn color_places(&self) -> Vec<(Control, Rect)> {
        let Some(area) = self.color_area() else {
            return Vec::new();
        };

        let parts = self.color_look().places(area).map(|(part, place)| (Control::Colors(Some(part)), place));

        parts.into_iter().chain([(Control::Colors(None), area)]).collect()
    }

    pub(super) fn takes_a_color_from(&self, control: Option<Control>) -> bool {
        self.colors.is_picking() && control == Some(Control::Picture)
    }

    pub(super) fn toggle_colors(&mut self) {
        if self.colors.close() {
            return;
        }

        let color = self.shown_own_color();
        self.colors.open(color);
        self.is_retyping = false;
        self.has_recorded = false;
        self.mix_color(Some(color));
    }

    pub(super) fn press_colors(&mut self, part: Option<ColorPart>, at: Point) {
        self.colors.press(part);

        if self.colors.is_picking() {
            self.pause();
        }

        if self.colors.held().is_some() {
            self.drag = Some(Drag::Color);
            self.pull_color(at);
        }
    }

    pub(super) fn pull_color(&mut self, at: Point) {
        let Some((area, part)) = self.color_area().zip(self.colors.held()) else {
            return;
        };

        let share = self.color_look().share_at(area, part, at);
        let color = self.colors.pull(share);
        self.mix_color(Some(color));
    }

    pub(super) fn key_on_colors(&mut self, key: Key) -> bool {
        if !self.colors.is_open() {
            return false;
        }

        if key == Key::Escape {
            self.colors.step_back();
            return true;
        }

        let is_writing = self.colors.is_writing();

        if !is_writing {
            self.colors.close();
        }

        is_writing
    }

    fn mix_color(&mut self, color: Option<Color>) {
        let Some(color) = color else {
            return;
        };

        self.own_color = color;
        self.restyle(StyleChange { color: Some(color), ..StyleChange::default() });

        if let Some(index) = self.picked {
            self.change_while_dragging(self.montage().changing(index, |clip| recolored(clip, color)));
        }
    }

    fn color_look(&self) -> ColorLook<'_> {
        ColorLook {
            scale: self.layout.scale,
            measure: self.fonts.plain.as_ref(),
            texts: self.texts,
            picking: self.texts.video_editor.color_picking,
        }
    }

    fn color_area(&self) -> Option<Rect> {
        let circle = self.layout.color(TOOLS.len(), PALETTE.len());
        let is_shown = self.colors.is_open() && self.has_styles();

        is_shown.then(|| self.layout.beside_the_column(circle, self.color_look().size()))
    }
}

pub fn part_of(control: Option<Control>) -> Option<ColorPart> {
    match control {
        Some(Control::Colors(part)) => part,
        _ => None,
    }
}

pub fn cursor_over_the_colors(part: Option<ColorPart>) -> Cursor {
    match part {
        Some(ColorPart::Square) => Cursor::Crosshair,
        Some(ColorPart::Code) => Cursor::TextBeam,
        Some(ColorPart::Hue | ColorPart::Pick) | None => Cursor::Arrow,
    }
}

fn is_off_the_palette(color: &Color) -> bool {
    !PALETTE.contains(color)
}

#[cfg(test)]
mod tests {
    use super::{
        super::tests::{
            CONTROL, MIDDLE, NONE, center, drag, editor, press, with_an_arrow, with_an_arrow_and_its_projector,
        },
        *,
    };
    use crate::domain::texts::PORTUGUESE;

    const ARROW: Tool = Tool::Stroke(Stroke::Arrow);
    const ENTER: u16 = 0x0D;

    fn own(number: u32) -> Color {
        Color::from_bgra(number)
    }

    fn with_a_picked_arrow() -> VideoEditor {
        let mut editor = with_an_arrow();
        press(&mut editor, Control::Bar(0));

        editor
    }

    fn press_part(editor: &mut VideoEditor, part: ColorPart) {
        press(editor, Control::Colors(Some(part)));
    }

    fn write_code(editor: &mut VideoEditor, code: &str) {
        press_part(editor, ColorPart::Code);
        code.encode_utf16().for_each(|unit| assert!(editor.type_unit(unit)));
    }

    fn color_of_the_arrow(editor: &VideoEditor) -> Option<Color> {
        editor.montage().clips[0].shape.color()
    }

    fn steps_to_undo(editor: &mut VideoEditor) -> usize {
        std::iter::from_fn(|| editor.history.can_undo().then(|| editor.key(Key::Z, CONTROL))).count()
    }

    #[test]
    fn the_circle_beside_black_opens_the_colors_over_the_desk_and_closes_them() {
        let (mut editor, _) = editor();
        editor.key(Key::A, NONE);
        let (black, circle) = (center(&editor, Control::Color(PALETTE.len() - 1)), center(&editor, Control::AnyColor));
        press(&mut editor, Control::AnyColor);
        let panel = editor.color_chrome().unwrap();

        assert_eq!((black.y, black.x < circle.x), (circle.y, true));
        assert_eq!(panel.panel.intersection(editor.layout().desk()), Some(panel.panel));
        assert_eq!((panel.color, editor.style_of(ARROW).color), (FIRST_OWN_COLOR, FIRST_OWN_COLOR));
        assert!(editor.has_a_color_of_its_own() && !editor.history.can_undo());

        press(&mut editor, Control::AnyColor);

        assert!(editor.color_chrome().is_none() && editor.has_a_color_of_its_own());
    }

    #[test]
    fn the_colors_stay_on_the_desk_in_the_smallest_window() {
        let (mut editor, _) = editor();
        editor.key(Key::A, NONE);
        press(&mut editor, Control::AnyColor);
        editor.resize(Size { width: 980, height: 560 });
        let panel = editor.color_chrome().unwrap().panel;

        assert_eq!(panel.intersection(editor.layout().desk()), Some(panel));
    }

    #[test]
    fn there_is_no_circle_without_a_tool_that_has_a_color() {
        let (mut editor, _) = editor();
        let has_circle = |editor: &VideoEditor| editor.column().iter().any(|(place, _)| *place == Control::AnyColor);
        assert!(!has_circle(&editor));

        editor.key(Key::X, NONE);
        assert!(!has_circle(&editor));

        editor.key(Key::P, NONE);
        assert!(has_circle(&editor));
    }

    #[test]
    fn a_picked_drawing_changes_while_the_color_is_pulled_and_one_undo_brings_it_back() {
        let mut editor = with_a_picked_arrow();
        let before = color_of_the_arrow(&editor);
        press(&mut editor, Control::AnyColor);
        let square = editor.color_chrome().unwrap().shades.square;
        editor.press(square.center(), NONE);
        editor.move_to(Point { x: square.right - 1, y: square.top }, NONE);
        let (pulled, pure) = (color_of_the_arrow(&editor), editor.color_chrome().unwrap().shades.pure);
        assert!(editor.is_pulling_a_color());
        editor.move_to(Point { x: square.right + 900, y: square.bottom + 900 }, NONE);
        editor.release();

        assert_eq!((pulled, color_of_the_arrow(&editor)), (Some(pure), Some(own(0))));
        assert_eq!((editor.own_color(), editor.style_of(ARROW).color), (own(0), own(0)));

        editor.key(Key::Z, CONTROL);

        assert_eq!(color_of_the_arrow(&editor), before);
        assert!(editor.color_chrome().is_none());
    }

    #[test]
    fn each_opening_of_the_colors_is_an_undo_step_of_its_own() {
        let mut editor = with_a_picked_arrow();

        for code in ["111111", "222222"] {
            press(&mut editor, Control::AnyColor);
            write_code(&mut editor, code);
            press(&mut editor, Control::AnyColor);
        }

        assert_eq!(color_of_the_arrow(&editor), Some(own(0x22_2222)));
        assert_eq!(steps_to_undo(&mut editor), 3);
    }

    #[test]
    fn the_code_is_typed_or_pasted_and_the_keys_go_to_it_only_after_a_click() {
        let (mut editor, _) = editor();
        editor.key(Key::A, NONE);
        press(&mut editor, Control::AnyColor);
        assert!(!editor.type_unit(u16::from(b'1')));

        write_code(&mut editor, "1a73e8");
        editor.key(Key::M, NONE);
        assert_eq!((editor.tool(), editor.style_of(ARROW).color), (Some(ARROW), own(0x1A_73E8)));

        editor.paste(" #123456 ");
        editor.paste("nada");
        editor.type_unit(ENTER);
        assert_eq!(editor.style_of(ARROW).color, own(0x12_3456));
        assert!(!editor.is_writing_a_color() && editor.color_chrome().is_some());

        editor.key(Key::M, NONE);
        assert!(editor.color_chrome().is_none());
        assert_eq!(editor.tool(), Some(Tool::Stroke(Stroke::Marker)));
    }

    #[test]
    fn a_click_on_the_stopped_picture_takes_its_color_without_drawing() {
        let (mut editor, projector) = with_an_arrow_and_its_projector();
        editor.key(Key::A, NONE);
        editor.key(Key::Space, NONE);
        press(&mut editor, Control::AnyColor);
        let pick = center(&editor, Control::Colors(Some(ColorPart::Pick)));
        editor.hover(Some(pick));
        editor.show_tip();
        assert_eq!(editor.tip().map(|(words, ..)| words), Some(PORTUGUESE.video_editor.color_from_video));

        press_part(&mut editor, ColorPart::Pick);
        assert!(!editor.is_playing() && projector.asked.borrow().contains(&"pause".to_owned()));
        assert_eq!(editor.cursor_at(MIDDLE), Cursor::Crosshair);
        assert_eq!(editor.press(MIDDLE, NONE), Reaction::TakeColor(editor.layout().on_the_video(MIDDLE)));

        editor.take_color(own(0x12_3456));
        let hint = editor.color_chrome().unwrap().hint;
        assert_eq!(editor.style_of(ARROW).color, own(0x12_3456));
        assert_eq!(
            (editor.montage().clips.len(), hint[0].text.as_str()),
            (1, PORTUGUESE.video_editor.color_picking[1])
        );
        assert!(!editor.takes_a_color_from(Some(Control::Picture)));
    }

    #[test]
    fn escape_leaves_the_picking_then_the_colors_and_only_then_the_tool() {
        let (mut editor, _) = editor();
        editor.key(Key::A, NONE);
        press(&mut editor, Control::AnyColor);
        press_part(&mut editor, ColorPart::Pick);

        let mut left = || {
            editor.key(Key::Escape, NONE);

            (editor.color_chrome().map(|colors| colors.pick.is_on), editor.tool().is_some())
        };

        assert_eq!([left(), left(), left()], [(Some(false), true), (None, true), (None, false)]);
    }

    #[test]
    fn drawing_right_after_choosing_closes_the_colors_and_draws() {
        let (mut editor, _) = editor();
        editor.key(Key::A, NONE);
        press(&mut editor, Control::AnyColor);
        write_code(&mut editor, "1a73e8");
        drag(&mut editor, MIDDLE, Point { x: 800, y: 300 });

        assert!(editor.color_chrome().is_none());
        assert_eq!(color_of_the_arrow(&editor), Some(own(0x1A_73E8)));
    }

    #[test]
    fn the_circle_keeps_the_last_color_while_another_tool_has_one_of_the_seven() {
        let (editor, _) = editor();
        let mut editor = editor.with_own_color(own(0x12_3456));
        editor.key(Key::R, NONE);

        assert_eq!(editor.shown_own_color(), own(0x12_3456));
        assert!(!editor.has_a_color_of_its_own() && editor.style_of(ARROW).color == PALETTE[0]);

        press(&mut editor, Control::AnyColor);
        press(&mut editor, Control::Color(3));

        assert!(editor.color_chrome().is_none() && !editor.has_a_color_of_its_own());
        assert_eq!((editor.chosen_color(), editor.own_color()), (Some(PALETTE[3]), own(0x12_3456)));
    }

    #[test]
    fn typing_the_words_of_a_text_closes_the_colors_and_is_a_step_of_its_own() {
        let (mut editor, _) = editor();
        editor.key(Key::T, NONE);
        press(&mut editor, Control::Picture);
        press(&mut editor, Control::AnyColor);
        editor.retype("Clique aqui");

        assert!(editor.color_chrome().is_none());
        assert_eq!(steps_to_undo(&mut editor), 3);
    }
}
