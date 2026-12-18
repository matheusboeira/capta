use std::rc::Rc;

use super::{
    ports::TextMeasure,
    scrolling::{LONGEST_CAPTURE, Phase},
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    texts::Texts,
};

const PADDING: i32 = 3;
const TEXT_EDGE: i32 = 12;
const GAP: i32 = 8;
const BUTTON_HEIGHT: i32 = 28;
const BUTTON_PADDING_X: i32 = 14;
const TEXT_HEIGHT: i32 = 13;
const DOT: i32 = 10;
const DISTANCE: i32 = 8;
const RING: i32 = 2;
const RESULT_HEIGHT_PERCENT: i32 = 50;
const SMALL_SCREEN_RESULT_PERCENT: i32 = 65;
const COMFORTABLE_RESULT_HEIGHT: i32 = 520;
const PERCENT: i32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelControl {
    Start,
    Stop,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelLook {
    Primary,
    Secondary,
    Hint,
    Rolling,
    ByHand,
    Size,
    RollingDot,
    ByHandDot,
}

#[derive(Debug, PartialEq)]
pub struct PanelPiece {
    pub area: Rect,
    pub look: PanelLook,
    pub text: String,
    pub control: Option<PanelControl>,
}

pub struct ScrollPanel {
    pub size: Size,
    pub pieces: Vec<PanelPiece>,
    pub text_height: i32,
}

pub struct PanelLayout {
    pub scale: Scale,
    pub measure: Rc<dyn TextMeasure>,
    pub texts: &'static Texts,
}

struct Content {
    look: PanelLook,
    text: String,
    control: Option<PanelControl>,
    width: i32,
}

impl ScrollPanel {
    pub fn control_at(&self, at: Point) -> Option<PanelControl> {
        self.pieces.iter().filter(|piece| piece.area.contains(at)).find_map(|piece| piece.control)
    }
}

impl PanelLayout {
    pub fn panel(&self, phase: Phase, captured: Size) -> ScrollPanel {
        let padding = self.scale.px(PADDING);
        let height = self.scale.px(BUTTON_HEIGHT) + 2 * padding;
        let contents = self.contents(phase, captured);
        let starts_with_a_button = contents.first().is_some_and(|content| content.control.is_some());
        let mut left = [self.scale.px(TEXT_EDGE), padding][usize::from(starts_with_a_button)];
        let mut pieces = Vec::new();

        for content in contents {
            let top = (height - self.height_of(content.look)) / 2;
            let area = Rect::sized(Point { x: left, y: top }, Size { width: content.width, height: height - 2 * top });
            left = area.right + self.scale.px(GAP);

            pieces.push(PanelPiece {
                area,
                look: content.look,
                text: content.text,
                control: content.control,
            });
        }

        let width = left - self.scale.px(GAP) + padding;

        ScrollPanel {
            size: Size { width, height },
            pieces,
            text_height: self.scale.px(TEXT_HEIGHT),
        }
    }

    fn contents(&self, phase: Phase, captured: Size) -> Vec<Content> {
        let texts = self.texts;
        let start = self.button(PanelLook::Primary, texts.scroll_start, PanelControl::Start);
        let stop = self.button(PanelLook::Primary, texts.scroll_stop, PanelControl::Stop);
        let cancel = self.button(PanelLook::Secondary, texts.scroll_cancel, PanelControl::Cancel);

        match phase {
            Phase::Ready => vec![start, self.text(PanelLook::Hint, texts.scroll_hint), cancel],
            Phase::Rolling => vec![
                self.dot(PanelLook::RollingDot),
                self.text(PanelLook::Rolling, texts.scroll_rolling),
                self.size_label(captured),
                stop,
                cancel,
            ],
            Phase::ByHand => vec![
                self.dot(PanelLook::ByHandDot),
                self.text(PanelLook::ByHand, texts.scroll_by_hand),
                self.size_label(captured),
                stop,
                cancel,
            ],
        }
    }

    fn button(&self, look: PanelLook, text: &str, control: PanelControl) -> Content {
        let width = self.text_width(text) + 2 * self.scale.px(BUTTON_PADDING_X);

        Content { look, text: text.to_string(), control: Some(control), width }
    }

    fn text(&self, look: PanelLook, text: &str) -> Content {
        Content {
            look,
            text: text.to_string(),
            control: None,
            width: self.text_width(text),
        }
    }

    fn dot(&self, look: PanelLook) -> Content {
        Content {
            look,
            text: String::new(),
            control: None,
            width: self.scale.px(DOT),
        }
    }

    fn size_label(&self, captured: Size) -> Content {
        let widest = size_text(Size { width: captured.width, height: LONGEST_CAPTURE });
        let width = self.text_width(&widest);

        Content {
            look: PanelLook::Size,
            text: size_text(captured),
            control: None,
            width,
        }
    }

    fn height_of(&self, look: PanelLook) -> i32 {
        let dot = self.scale.px(DOT);
        let button = self.scale.px(BUTTON_HEIGHT);
        let heights = [button, button, button, button, button, button, dot, dot];

        heights[look as usize]
    }

    fn text_width(&self, text: &str) -> i32 {
        self.measure.measure(text, self.scale.px(TEXT_HEIGHT)).width
    }
}

pub fn panel_place(panel: Size, area: Rect, screen: Rect, scale: Scale) -> Rect {
    let distance = scale.px(DISTANCE) + ring_width(scale);
    let left = area.center().x - panel.width / 2;
    let below = Rect::sized(Point { x: left, y: area.bottom + distance }, panel);
    let above = Rect::sized(Point { x: left, y: area.top - distance - panel.height }, panel);
    let inside = Rect::sized(Point { x: left, y: area.bottom - distance - panel.height }, panel);
    let fits = |place: &Rect| place.top >= screen.top && place.bottom <= screen.bottom;

    [below, above].into_iter().find(fits).unwrap_or(inside).moved_inside(screen)
}

pub fn ring_width(scale: Scale) -> i32 {
    scale.px(RING).max(1)
}

pub fn result_place(picture: Size, area: Rect, screen: Rect) -> Rect {
    let size = Size {
        width: picture.width.min(screen.width()),
        height: picture.height.min(result_height(screen.height())),
    };

    Rect::sized(area.origin(), size).moved_inside(screen)
}

fn result_height(screen: i32) -> i32 {
    let share = |percent: i32| screen * percent / PERCENT;

    share(RESULT_HEIGHT_PERCENT).max(COMFORTABLE_RESULT_HEIGHT.min(share(SMALL_SCREEN_RESULT_PERCENT)))
}

fn size_text(size: Size) -> String {
    format!("{} × {}", size.width, size.height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::texts::PORTUGUESE;

    const CHARACTER_WIDTH: i32 = 7;
    const SCREEN: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1040 };

    struct FixedMeasure;

    impl TextMeasure for FixedMeasure {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: text.chars().count() as i32 * CHARACTER_WIDTH, height }
        }
    }

    fn layout() -> PanelLayout {
        PanelLayout {
            scale: Scale::from_dpi(96),
            measure: Rc::new(FixedMeasure),
            texts: &PORTUGUESE,
        }
    }

    fn looks(panel: &ScrollPanel) -> Vec<PanelLook> {
        panel.pieces.iter().map(|piece| piece.look).collect()
    }

    #[test]
    fn the_ready_panel_offers_start_a_hint_and_cancel_in_one_row() {
        let panel = layout().panel(Phase::Ready, Size { width: 760, height: 440 });
        let start = &panel.pieces[0];

        assert_eq!(looks(&panel), [PanelLook::Primary, PanelLook::Hint, PanelLook::Secondary]);
        assert_eq!(start.area, Rect { left: 3, top: 3, right: 3 + 7 * 7 + 28, bottom: 31 });
        assert_eq!(panel.size, Size { width: panel.pieces[2].area.right + 3, height: 34 });
        assert_eq!(panel.control_at(Point { x: 10, y: 20 }), Some(PanelControl::Start));
        assert_eq!(panel.control_at(panel.pieces[1].area.center()), None);
    }

    #[test]
    fn while_rolling_the_size_keeps_room_for_the_longest_capture() {
        let short = layout().panel(Phase::Rolling, Size { width: 760, height: 440 });
        let long = layout().panel(Phase::Rolling, Size { width: 760, height: 12_345 });
        let dot = short.pieces[0].area;

        assert_eq!(looks(&short)[..3], [PanelLook::RollingDot, PanelLook::Rolling, PanelLook::Size]);
        assert_eq!(short.pieces[2].text, "760 × 440");
        assert_eq!(long.pieces[2].text, "760 × 12345");
        assert_eq!(short.size, long.size);
        assert_eq!((dot.height(), dot.top + dot.bottom, dot.left), (10, 34, 12));
        assert_eq!(short.pieces[3].control, Some(PanelControl::Stop));
    }

    #[test]
    fn by_hand_the_panel_asks_for_the_mouse_wheel() {
        let panel = layout().panel(Phase::ByHand, Size { width: 760, height: 440 });

        assert_eq!(panel.pieces[1].text, "Role com a roda do mouse");
        assert_eq!(looks(&panel)[..2], [PanelLook::ByHandDot, PanelLook::ByHand]);
    }

    #[test]
    fn the_panel_sits_centered_under_the_area_then_above_then_inside() {
        let panel = Size { width: 300, height: 40 };
        let scale = Scale::from_dpi(96);
        let middle = Rect { left: 400, top: 300, right: 800, bottom: 600 };
        let low = Rect { top: 900, bottom: 1020, ..middle };
        let whole = SCREEN;

        assert_eq!(panel_place(panel, middle, SCREEN, scale), Rect { left: 450, top: 610, right: 750, bottom: 650 });
        assert_eq!(panel_place(panel, low, SCREEN, scale).bottom, 890);
        assert_eq!(panel_place(panel, whole, SCREEN, scale).bottom, 1030);
    }

    #[test]
    fn a_long_result_keeps_its_width_and_is_cut_to_half_the_screen_height_from_the_area_corner() {
        let area = Rect { left: 400, top: 300, right: 1160, bottom: 740 };
        let place = result_place(Size { width: 760, height: 5200 }, area, SCREEN);
        let wide = result_place(Size { width: 3000, height: 500 }, area, SCREEN);

        assert_eq!(place, Rect { left: 400, top: 300, right: 1160, bottom: 820 });
        assert_eq!(wide, Rect { left: 0, top: 300, right: 1920, bottom: 800 });
    }

    #[test]
    fn on_a_small_screen_a_long_result_takes_a_larger_share_of_the_height() {
        let screen = Rect { left: 0, top: 0, right: 1366, bottom: 728 };
        let large = Rect { left: 0, top: 0, right: 2560, bottom: 1400 };
        let tall = Size { width: 760, height: 5200 };
        let height =
            |screen: Rect| result_place(tall, Rect { left: 0, top: 0, right: 760, bottom: 400 }, screen).height();

        assert_eq!(height(screen), 473);
        assert_eq!(height(SCREEN), 520);
        assert_eq!(height(large), 700);
    }
}
