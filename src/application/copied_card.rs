use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    input::Cursor,
    texts::Texts,
};

const WIDTH: i32 = 272;
const TALLEST_PREVIEW: i32 = 152;
const SHORTEST_PREVIEW: i32 = 64;
const FOOTER_HEIGHT: i32 = 48;
const LINE_HEIGHT: i32 = 2;
const BUTTON_SIZE: i32 = 35;
const BUTTON_GAP: i32 = 2;
const PADDING: i32 = 6;
const TEXT_LEFT: i32 = 13;
const TEXT_LINE: i32 = 16;
const MARGIN: i32 = 20;
const SHOWN_MS: u32 = 5000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardAction {
    Draw,
    Pin,
    Save,
    Close,
}

pub const CARD_ACTIONS: [CardAction; 4] = [CardAction::Draw, CardAction::Pin, CardAction::Save, CardAction::Close];

pub struct CopiedCard {
    picture: Size,
    scale: Scale,
    texts: &'static Texts,
    pointer: Option<Point>,
    shown_ms: u32,
}

impl CopiedCard {
    pub fn new(picture: Size, scale: Scale, texts: &'static Texts) -> CopiedCard {
        CopiedCard { picture, scale, texts, pointer: None, shown_ms: 0 }
    }

    pub fn size(&self) -> Size {
        let below = self.scale.px(FOOTER_HEIGHT) + self.scale.px(LINE_HEIGHT);

        Size {
            width: self.scale.px(WIDTH),
            height: self.preview().height() + below,
        }
    }

    pub fn place_in(&self, work: Rect) -> Rect {
        let (size, margin) = (self.size(), self.scale.px(MARGIN));

        let corner = Point {
            x: work.right - margin - size.width,
            y: work.bottom - margin - size.height,
        };

        Rect::sized(corner, size)
    }

    pub fn preview(&self) -> Rect {
        let height = self.picture_size().height.max(self.scale.px(SHORTEST_PREVIEW));

        Rect::sized(Point::default(), Size { width: self.scale.px(WIDTH), height })
    }

    pub fn picture(&self) -> Rect {
        let (size, center) = (self.picture_size(), self.preview().center());

        Rect::sized(Point { x: center.x - size.width / 2, y: center.y - size.height / 2 }, size)
    }

    fn picture_size(&self) -> Size {
        self.picture.shrunk_to_fit(Size {
            width: self.scale.px(WIDTH),
            height: self.scale.px(TALLEST_PREVIEW),
        })
    }

    pub fn button(&self, action: CardAction) -> Rect {
        let side = self.scale.px(BUTTON_SIZE);
        let from_the_right = CARD_ACTIONS.len() as i32 - action as i32;

        let corner = Point {
            x: self.scale.px(WIDTH - PADDING + BUTTON_GAP) - from_the_right * (side + self.scale.px(BUTTON_GAP)),
            y: self.preview().bottom + (self.scale.px(FOOTER_HEIGHT) - side) / 2,
        };

        Rect::sized(corner, Size { width: side, height: side })
    }

    pub fn labels(&self) -> [(String, Rect); 2] {
        let line = self.scale.px(TEXT_LINE);
        let left = self.scale.px(TEXT_LEFT);
        let top = self.preview().bottom + self.scale.px(FOOTER_HEIGHT) / 2 - line;
        let size = Size {
            width: self.button(CardAction::Draw).left - left,
            height: line,
        };
        let name = self.hovered().map_or(self.texts.copied, |action| self.texts.card_actions[action as usize]);
        let measures = format!("{} × {}", self.picture.width, self.picture.height);

        [
            (name.into(), Rect::sized(Point { x: left, y: top }, size)),
            (measures, Rect::sized(Point { x: left, y: top + line }, size)),
        ]
    }

    pub fn line(&self) -> Rect {
        let size = self.size();

        Rect {
            left: 0,
            top: size.height - self.scale.px(LINE_HEIGHT),
            right: size.width,
            bottom: size.height,
        }
    }

    pub fn time_left(&self) -> Rect {
        let line = self.line();
        let left = SHOWN_MS.saturating_sub(self.shown_ms);

        Rect { right: line.width() * left as i32 / SHOWN_MS as i32, ..line }
    }

    pub fn pass(&mut self, elapsed_ms: u32) -> bool {
        if self.pointer.is_none() {
            self.shown_ms += elapsed_ms;
        }

        self.shown_ms >= SHOWN_MS
    }

    pub fn point_at(&mut self, pointer: Option<Point>) -> bool {
        let before = self.hovered();
        self.pointer = pointer;

        self.hovered() != before
    }

    pub fn hovered(&self) -> Option<CardAction> {
        self.pointer.and_then(|at| self.action_at(at))
    }

    pub fn action_at(&self, at: Point) -> Option<CardAction> {
        CARD_ACTIONS.into_iter().find(|action| self.button(*action).contains(at))
    }

    pub fn is_dragged_from(&self, at: Point) -> bool {
        self.preview().contains(at)
    }

    pub fn cursor_at(&self, at: Point) -> Cursor {
        match self.is_dragged_from(at) {
            true => Cursor::Move,
            false => Cursor::Arrow,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{settings::Language, texts::texts};

    const WORK: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1032 };

    fn card(width: i32, height: i32) -> CopiedCard {
        CopiedCard::new(Size { width, height }, Scale::from_dpi(120), texts(Language::Portuguese))
    }

    #[test]
    fn the_card_sits_in_the_bottom_right_corner_of_the_work_area() {
        let place = card(760, 420).place_in(WORK);

        assert_eq!((WORK.right - place.right, WORK.bottom - place.bottom), (25, 25));
        assert_eq!(place.size(), Size { width: 340, height: 250 });
    }

    #[test]
    fn the_preview_takes_the_shape_of_the_picture_within_limits() {
        assert_eq!(card(760, 420).picture(), card(760, 420).preview());

        let tall = card(800, 4000);
        assert_eq!(tall.preview().height(), 190);
        assert!(tall.picture().width() < 60 && tall.picture().center().x == tall.preview().center().x);

        let tiny = card(40, 20);
        assert_eq!((tiny.preview().height(), tiny.picture().size()), (80, Size { width: 40, height: 20 }));
    }

    #[test]
    fn the_buttons_fit_below_the_preview_without_touching_the_words() {
        let card = card(760, 420);
        let buttons = CARD_ACTIONS.map(|action| card.button(action));

        assert!(buttons.iter().all(|button| button.top > card.preview().bottom && button.bottom < card.line().top));
        assert!(buttons.windows(2).all(|pair| pair[0].right < pair[1].left));
        assert!(card.labels().iter().all(|(_, area)| area.right <= buttons[0].left));
        assert_eq!(card.size().width - buttons[3].right, 7);
        assert_eq!(card.action_at(buttons[1].center()), Some(CardAction::Pin));
    }

    #[test]
    fn the_words_say_what_was_copied_or_what_the_button_under_the_pointer_does() {
        let mut card = card(760, 420);
        assert_eq!(card.labels().map(|(text, _)| text), ["Copiada", "760 × 420"]);

        assert!(card.point_at(Some(card.button(CardAction::Pin).center())));
        assert_eq!(card.labels().map(|(text, _)| text), ["Fixar na tela", "760 × 420"]);
        assert!(card.point_at(None));
    }

    #[test]
    fn the_card_leaves_after_five_seconds_and_waits_while_the_pointer_is_on_it() {
        let mut card = card(760, 420);
        assert!(!card.pass(2500));
        assert_eq!(card.time_left().width(), card.line().width() / 2);

        card.point_at(Some(card.preview().center()));
        assert!(!card.pass(60_000));
        assert_eq!(card.time_left().width(), card.line().width() / 2);

        card.point_at(None);
        assert!(card.pass(2500));
        assert_eq!(card.time_left().width(), 0);
    }

    #[test]
    fn only_the_picture_is_dragged() {
        let card = card(760, 420);

        assert_eq!(card.cursor_at(card.preview().center()), Cursor::Move);
        assert_eq!(card.cursor_at(card.button(CardAction::Save).center()), Cursor::Arrow);
    }
}
