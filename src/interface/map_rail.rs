use std::cell::{Cell, RefCell};

use windows::core::Result;

use super::chrome_painter::ChromePainter;
use crate::{
    application::{
        picture_map::{Mark, PictureMap},
        viewport::Viewport,
    },
    domain::geometry::{Point, Rect, Size},
    infrastructure::frame::Frame,
};

pub struct MapRail {
    map: PictureMap,
    largest: Frame,
    thumbnail: Frame,
    marks: RefCell<Vec<Mark>>,
    is_held: Cell<bool>,
}

impl MapRail {
    pub fn new(map: PictureMap, picture: &Frame) -> Result<MapRail> {
        let largest = shrunk(picture, map.largest_thumbnail())?;

        Ok(MapRail {
            map,
            thumbnail: shrunk(&largest, map.thumbnail().size())?,
            largest,
            marks: RefCell::new(Vec::new()),
            is_held: Cell::new(false),
        })
    }

    pub fn fitted_to(self, map: PictureMap) -> Result<MapRail> {
        Ok(MapRail {
            map,
            thumbnail: shrunk(&self.largest, map.thumbnail().size())?,
            ..self
        })
    }

    pub fn contains(&self, at: Point) -> bool {
        self.map.rail().contains(at)
    }

    pub fn press(&self, at: Point) -> Option<Point> {
        self.is_held.set(self.contains(at));

        self.drag(at)
    }

    pub fn drag(&self, at: Point) -> Option<Point> {
        self.is_held.get().then(|| self.map.on_picture(at))
    }

    pub fn let_go(&self) {
        self.is_held.set(false);
    }

    pub fn mark(&self, marks: Vec<Mark>) -> Option<Rect> {
        let has_changed = *self.marks.borrow() != marks;
        self.marks.replace(marks);

        has_changed.then(|| self.map.rail())
    }

    pub fn paint(&self, painter: &ChromePainter, scene: &mut Frame, dirty: Rect, viewport: Viewport) {
        if self.map.rail().intersection(dirty).is_none() {
            return;
        }

        let thumbnail = self.map.thumbnail();
        painter.paint_rail(scene, dirty.origin(), self.map.rail());

        if let Some(visible) = thumbnail.intersection(dirty) {
            let to_thumbnail = thumbnail.origin().opposite();
            let origin = dirty.origin().translated(to_thumbnail);
            scene.copy_area(&self.thumbnail, visible.translated(to_thumbnail), origin, std::convert::identity);
        }

        painter.paint_map_page(scene, dirty.origin(), thumbnail);

        let shown = viewport.shown_picture().map(|shown| self.map.frame_around(shown));
        painter.paint_shown_part(scene, dirty.origin(), shown);

        for mark in self.marks.borrow().iter() {
            painter.paint_mark(scene, dirty.origin(), self.map.dot_at(mark.row), mark.color);
        }
    }
}

fn shrunk(picture: &Frame, size: Size) -> Result<Frame> {
    let mut small = Frame::blank(size)?;
    small.stretch(picture, picture.bounds(), small.bounds());

    Ok(small)
}
