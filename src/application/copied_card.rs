use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    input::Cursor,
    texts::Texts,
};

pub const PADDING: i32 = 6;
pub const FOOTER_GAP: i32 = 4;
pub const FOOTER_HEIGHT: i32 = 42;
pub const BUTTON: i32 = 28;
pub const BUTTON_GAP: i32 = 4;
pub const BUTTON_RIGHT: i32 = 4;
pub const TEXT_LINE: i32 = 17;

const WIDTH: i32 = 280;
const TALLEST_PICTURE: i32 = 136;
const SHORTEST_PREVIEW: i32 = 64;
const WELL_INSET: i32 = 8;
const TEXT_LEFT: i32 = 8;
const MARGIN: i32 = 12;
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
        Size {
            width: self.scale.px(WIDTH),
            height: footer(self.picture, self.scale).bottom + self.scale.px(PADDING),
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
        preview_well(self.picture, self.scale)
    }

    pub fn picture(&self) -> Rect {
        picture_in_well(self.picture, self.scale)
    }

    pub fn button(&self, action: CardAction) -> Rect {
        footer_button(footer(self.picture, self.scale), CARD_ACTIONS.len() as i32 - action as i32, self.scale)
    }

    pub fn labels(&self) -> [(String, Rect); 2] {
        let line = self.scale.px(TEXT_LINE);
        let left = self.scale.px(PADDING) + self.scale.px(TEXT_LEFT);
        let top = self.button(CardAction::Draw).center().y - line;
        let size = Size {
            width: self.button(CardAction::Draw).left - left,
            height: line,
        };
        let [first, second] = self.words();

        [
            (first, Rect::sized(Point { x: left, y: top }, size)),
            (second, Rect::sized(Point { x: left, y: top + line }, size)),
        ]
    }

    fn words(&self) -> [String; 2] {
        if self.is_over_the_picture() {
            return self.texts.draw_or_drag.map(String::from);
        }

        let name = self.hovered().map_or(self.texts.copied, |action| self.texts.card_actions[action as usize]);

        [name.into(), format!("{} × {}", self.picture.width, self.picture.height)]
    }

    fn is_over_the_picture(&self) -> bool {
        self.pointer.is_some_and(|at| self.preview().contains(at))
    }

    pub fn time_left(&self) -> f32 {
        SHOWN_MS.saturating_sub(self.shown_ms) as f32 / SHOWN_MS as f32
    }

    pub fn pass(&mut self, elapsed_ms: u32) -> bool {
        if self.pointer.is_none() {
            self.shown_ms += elapsed_ms;
        }

        self.shown_ms >= SHOWN_MS
    }

    pub fn point_at(&mut self, pointer: Option<Point>) -> bool {
        let before = (self.hovered(), self.is_over_the_picture());
        self.pointer = pointer;

        (self.hovered(), self.is_over_the_picture()) != before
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
            true => Cursor::Hand,
            false => Cursor::Arrow,
        }
    }
}

pub fn preview_well(picture: Size, scale: Scale) -> Rect {
    let padding = scale.px(PADDING);
    let height = (picture_size(picture, scale).height + 2 * scale.px(WELL_INSET)).max(scale.px(SHORTEST_PREVIEW));
    let width = scale.px(WIDTH) - 2 * padding;

    Rect::sized(Point { x: padding, y: padding }, Size { width, height })
}

pub fn picture_in_well(picture: Size, scale: Scale) -> Rect {
    let (size, center) = (picture_size(picture, scale), preview_well(picture, scale).center());

    Rect::sized(Point { x: center.x - size.width / 2, y: center.y - size.height / 2 }, size)
}

pub fn footer(picture: Size, scale: Scale) -> Rect {
    let preview = preview_well(picture, scale);
    let top = preview.bottom + scale.px(FOOTER_GAP);

    Rect { top, bottom: top + scale.px(FOOTER_HEIGHT), ..preview }
}

pub fn footer_button(footer: Rect, from_the_right: i32, scale: Scale) -> Rect {
    let (side, gap) = (scale.px(BUTTON), scale.px(BUTTON_GAP));
    let row_end = footer.right - scale.px(BUTTON_RIGHT);

    let corner = Point {
        x: row_end + gap - from_the_right * (side + gap),
        y: footer.top + (footer.height() - side) / 2,
    };

    Rect::sized(corner, Size { width: side, height: side })
}

pub fn card_width(scale: Scale) -> i32 {
    scale.px(WIDTH)
}

fn picture_size(picture: Size, scale: Scale) -> Size {
    let inset = scale.px(PADDING) + scale.px(WELL_INSET);

    picture.shrunk_to_fit(Size {
        width: scale.px(WIDTH) - 2 * inset,
        height: scale.px(TALLEST_PICTURE),
    })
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

        assert_eq!((WORK.right - place.right, WORK.bottom - place.bottom), (15, 15));
        assert_eq!(place.size().width, 350);
    }

    #[test]
    fn the_preview_sits_in_a_well_inset_from_the_card_and_takes_the_shape_of_the_picture_within_limits() {
        let wide = card(1600, 400);
        let (well, picture) = (wide.preview(), wide.picture());
        assert_eq!((well.left, well.top, wide.size().width - well.right), (7, 7, 7));
        assert_eq!((picture.left - well.left, well.right - picture.right), (10, 10));
        assert_eq!(picture.center(), well.center());

        let tall = card(800, 4000);
        assert_eq!(tall.picture().height(), 170);
        assert!(tall.picture().width() < 60 && tall.picture().center().x == tall.preview().center().x);

        let tiny = card(40, 20);
        assert_eq!((tiny.preview().height(), tiny.picture().size()), (80, Size { width: 40, height: 20 }));
    }

    #[test]
    fn the_buttons_fit_below_the_preview_without_touching_the_words() {
        let card = card(760, 420);
        let buttons = CARD_ACTIONS.map(|action| card.button(action));

        assert!(buttons.iter().all(|button| button.top > card.preview().bottom && button.bottom < card.size().height));
        assert!(buttons.windows(2).all(|pair| pair[0].right < pair[1].left));
        assert!(card.labels().iter().all(|(_, area)| area.right <= buttons[0].left));
        assert_eq!(card.size().width - buttons[3].right, 12);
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
        assert_eq!(card.time_left(), 0.5);

        card.point_at(Some(card.preview().center()));
        assert!(!card.pass(60_000));
        assert_eq!(card.time_left(), 0.5);

        card.point_at(None);
        assert!(card.pass(2500));
        assert_eq!(card.time_left(), 0.0);
    }

    #[test]
    fn the_picture_says_it_can_be_drawn_on_or_dragged() {
        let mut card = card(760, 420);

        assert!(card.point_at(Some(card.preview().center())));
        assert_eq!(card.labels().map(|(text, _)| text), ["Clique para desenhar", "ou arraste para um app"]);
        assert_eq!(card.hovered(), None);
        assert_eq!(card.cursor_at(card.preview().center()), Cursor::Hand);
        assert_eq!(card.cursor_at(card.button(CardAction::Save).center()), Cursor::Arrow);
    }
}
