use std::{rc::Rc, sync::Arc};

use super::{
    image::Image,
    layers::Layer,
    shapes::{Shape, shape_from},
};

const TITLE: &str = "capta-drawings 1";
const EDGES: [&str; 2] = ["fixed", "grows"];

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
        Drawings { shapes: Vec::new(), grows: true }
    }
}

impl Drawings {
    pub fn drawn(&self) -> Vec<&(dyn Shape + 'static)> {
        self.shapes.iter().map(Rc::as_ref).collect()
    }

    pub fn notes(&self) -> Option<String> {
        let shapes: Option<Vec<String>> = self.shapes.iter().map(|shape| shape.noted()).collect();
        let header = [TITLE, EDGES[usize::from(self.grows)]].map(str::to_owned);

        Some(header.into_iter().chain(shapes?).collect::<Vec<String>>().join("\n"))
    }

    pub fn from_notes(notes: &str) -> Option<Drawings> {
        let mut lines = notes.lines();
        lines.next().filter(|title| *title == TITLE)?;
        let edges = lines.next()?;
        let grows = EDGES.iter().position(|known| *known == edges)? == 1;
        let shapes: Option<Vec<Layer>> = lines.map(|line| shape_from(line).map(Rc::from)).collect();

        shapes.filter(|shapes| !shapes.is_empty()).map(|shapes| Drawings { shapes, grows })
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
            let notes = Drawings { shapes: vec![badge(1), badge(2)], grows }.notes().unwrap();
            let read = Drawings::from_notes(&notes).unwrap();

            assert_eq!(read.shapes.iter().map(|shape| shape.number()).collect::<Vec<_>>(), [Some(1), Some(2)]);
            assert_eq!(read.grows, grows);
        }
    }

    #[test]
    fn notes_from_something_else_or_with_a_broken_line_are_refused() {
        let whole = Drawings { shapes: vec![badge(1)], grows: true }.notes().unwrap();
        let broken = format!("{whole}\nline 1 2");

        for notes in ["", "hello", "capta-drawings 2\ngrows\n", "capta-drawings 1\ngrows", broken.as_str()] {
            assert!(Drawings::from_notes(notes).is_none(), "{notes}");
        }
    }
}
