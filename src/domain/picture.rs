use std::{rc::Rc, sync::Arc};

use super::{
    backdrop::Backdrop,
    geometry::Rect,
    image::Image,
    joint::Joint,
    layers::Layer,
    shapes::{Shape, shape_from},
};

const TITLE: &str = "capta-drawings 1";
const EDGES: [&str; 2] = ["fixed", "grows"];
const BACKDROP: &str = "backdrop ";
const JOINT: &str = "joint ";

pub struct Picture {
    pub image: Image,
    pub editable: Option<Rc<Editable>>,
}

pub struct Editable {
    pub original: Arc<Image>,
    pub drawings: Drawings,
}

#[derive(Clone)]
pub struct Drawings {
    pub shapes: Vec<Layer>,
    pub grows: bool,
    pub backdrop: Option<Backdrop>,
    pub joint: Option<Joint>,
}

impl From<Image> for Picture {
    fn from(image: Image) -> Picture {
        Picture { image, editable: None }
    }
}

impl Picture {
    pub fn showing(&self, image: Image) -> Picture {
        Picture { image, editable: self.editable.clone() }
    }
}

impl Default for Drawings {
    fn default() -> Drawings {
        Drawings { shapes: Vec::new(), grows: true, backdrop: None, joint: None }
    }
}

impl Drawings {
    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty() && self.backdrop.is_none() && self.joint.is_none()
    }

    pub fn cards_of(&self, picture: Rect) -> Vec<Rect> {
        let laid = self.joint.as_ref().map(Joint::laid);

        laid.map_or_else(|| vec![picture], |laid| laid.spots.into_iter().map(|(_, spot)| spot).collect())
    }

    pub fn drawn(&self) -> Vec<&(dyn Shape + 'static)> {
        self.shapes.iter().map(Rc::as_ref).collect()
    }

    pub fn notes(&self) -> Option<String> {
        let shapes: Option<Vec<String>> = self.shapes.iter().map(|shape| shape.noted()).collect();
        let header = [TITLE, EDGES[usize::from(self.grows)]].map(str::to_owned);
        let backdrop = self.backdrop.map(|backdrop| format!("{BACKDROP}{}", backdrop.written()));
        let joint = self.joint.as_ref().map(|joint| format!("{JOINT}{}", joint.written()));

        Some(header.into_iter().chain(backdrop).chain(joint).chain(shapes?).collect::<Vec<String>>().join("\n"))
    }

    pub fn from_notes(notes: &str) -> Option<Drawings> {
        let mut lines = notes.lines().peekable();
        lines.next().filter(|title| *title == TITLE)?;
        let edges = lines.next()?;
        let grows = EDGES.iter().position(|known| *known == edges)? == 1;
        let written = lines.next_if(|line| line.starts_with(BACKDROP)).map(|line| &line[BACKDROP.len()..]);
        let backdrop = written.map(Backdrop::read);
        let joint = lines.next_if(|line| line.starts_with(JOINT)).map(|line| Joint::read(&line[JOINT.len()..]));
        let shapes: Option<Vec<Layer>> = lines.map(|line| shape_from(line).map(Rc::from)).collect();
        let is_whole = backdrop.is_none_or(|read| read.is_some()) && joint.as_ref().is_none_or(Option::is_some);

        let drawings = Drawings {
            shapes: shapes?,
            grows,
            backdrop: backdrop.flatten(),
            joint: joint.flatten(),
        };

        (is_whole && !drawings.is_empty()).then_some(drawings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        geometry::Point,
        shapes::{Badge, PALETTE},
    };

    fn badge(number: usize) -> Layer {
        Rc::new(Badge::new(Point { x: 5, y: 9 }, number, PALETTE[0], 20))
    }

    #[test]
    fn the_drawings_come_back_from_their_notes_in_the_same_order() {
        for grows in [true, false] {
            let drawings = Drawings {
                shapes: vec![badge(1), badge(2)],
                grows,
                ..Drawings::default()
            };
            let notes = drawings.notes().unwrap();
            let read = Drawings::from_notes(&notes).unwrap();

            assert_eq!(read.shapes.iter().map(|shape| shape.number()).collect::<Vec<_>>(), [Some(1), Some(2)]);
            assert_eq!(read.grows, grows);
        }
    }

    #[test]
    fn notes_from_something_else_or_with_a_broken_line_are_refused() {
        let whole = Drawings { shapes: vec![badge(1)], ..Drawings::default() }.notes().unwrap();
        let broken = format!("{whole}\nline 1 2");

        let half_a_backdrop = format!("{whole}\n").replace("grows\n", "grows\nbackdrop 1,2\n");

        for notes in ["", "hello", "capta-drawings 2\ngrows\n", "capta-drawings 1\ngrows", &broken, &half_a_backdrop] {
            assert!(Drawings::from_notes(notes).is_none(), "{notes}");
        }
    }

    #[test]
    fn a_backdrop_comes_back_with_the_drawings_or_alone() {
        let backdrop = Some(Backdrop { corner: 30, ..Backdrop::default() });

        for shapes in [vec![badge(1)], Vec::new()] {
            let count = shapes.len();
            let notes = Drawings { shapes, backdrop, ..Drawings::default() }.notes().unwrap();
            let read = Drawings::from_notes(&notes).unwrap();

            assert_eq!((read.backdrop, read.shapes.len()), (backdrop, count));
        }
    }

    #[test]
    fn joined_captures_come_back_apart_and_a_broken_joint_is_refused() {
        let joint = Joint::read("16;0,0,300,200,316,0,300,200").unwrap();
        let notes = Drawings { joint: Some(joint.clone()), ..Drawings::default() }.notes().unwrap();
        let read = Drawings::from_notes(&notes).unwrap();
        let picture = Rect { left: 0, top: 0, right: 616, bottom: 200 };

        assert_eq!(read.joint, Some(joint));
        assert_eq!(read.cards_of(picture)[1], Rect { left: 316, ..picture });
        assert_eq!(Drawings::default().cards_of(picture), [picture]);
        assert!(Drawings::from_notes(&notes.replace("joint 16", "joint x")).is_none());
    }
}
