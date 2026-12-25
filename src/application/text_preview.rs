use std::rc::Rc;

use super::{
    ports::{DeliveryFailure, ReadText, TextMeasure},
    text_card::{TextAction, TextCard},
};
use crate::domain::geometry::Rect;

pub struct TextFaces {
    pub strong: Rc<dyn TextMeasure>,
    pub code: Rc<dyn TextMeasure>,
}

#[derive(Default)]
pub struct TextPreview {
    faces: Option<Rc<TextFaces>>,
    is_on: bool,
    asked: Option<Rect>,
    read: Option<Result<ReadText, DeliveryFailure>>,
    card: Option<TextCard>,
    hovered: Option<TextAction>,
}

impl TextPreview {
    pub fn show_with(&mut self, faces: TextFaces) {
        self.faces = Some(Rc::new(faces));
    }

    pub fn faces(&self) -> Option<Rc<TextFaces>> {
        self.faces.clone()
    }

    pub fn start(&mut self) {
        self.is_on = true;
    }

    pub fn stop(&mut self) {
        *self = TextPreview { faces: self.faces.take(), ..TextPreview::default() };
    }

    pub fn is_on(&self) -> bool {
        self.is_on
    }

    pub fn ask_about(&mut self, area: Rect) -> Option<Rect> {
        if !self.is_on || self.asked == Some(area) {
            return None;
        }

        self.asked = Some(area);
        self.read = None;
        self.card = None;
        self.hovered = None;

        Some(area)
    }

    pub fn forget_the_area(&mut self) {
        self.asked = None;
        self.card = None;
    }

    pub fn is_waiting(&self) -> bool {
        self.asked.is_some() && self.read.is_none()
    }

    pub fn is_waiting_for(&self, area: Rect) -> bool {
        self.asked == Some(area) && self.is_waiting()
    }

    pub fn receive(&mut self, read: Result<ReadText, DeliveryFailure>, card: TextCard) {
        self.read = Some(read);
        self.show(card);
    }

    pub fn show(&mut self, card: TextCard) {
        self.card = Some(card);
        self.hovered = None;
    }

    pub fn text_of(&self, area: Rect) -> Option<&ReadText> {
        self.read.as_ref().filter(|_| self.asked == Some(area))?.as_ref().ok()
    }

    pub fn card_of(&self, area: Rect) -> Option<TextCard> {
        let card = self.card.as_ref().filter(|_| self.asked == Some(area))?;

        Some(TextCard { hovered: self.hovered, ..card.clone() })
    }

    pub fn hover(&mut self, action: Option<TextAction>) {
        self.hovered = action;
    }

    pub fn scroll(&mut self, notches: i32) {
        if let Some(card) = &mut self.card {
            card.scroll(notches);
        }
    }
}
