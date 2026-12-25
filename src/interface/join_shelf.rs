use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::mpsc::TryRecvError};

use windows::core::Result;

use crate::{
    application::join_panel::TILE_COUNT,
    domain::{
        geometry::{Point, Rect, Size},
        image::Image,
    },
    infrastructure::{
        captures_reader::{self, Arriving, Look},
        frame::Frame,
    },
};

#[derive(Default)]
pub struct JoinShelf {
    captures: RefCell<Vec<ShelvedCapture>>,
    coming: RefCell<Option<Arriving<Option<Image>>>>,
    carried: RefCell<Option<Carried>>,
}

#[derive(Clone, Default)]
struct ShelvedCapture {
    file: PathBuf,
    thumbnail: Option<Rc<Image>>,
    source: Option<usize>,
}

struct Carried {
    spot: Rect,
    size: Size,
    picture: Rc<Image>,
}

impl JoinShelf {
    pub fn fill(&self, opened: &Frame, files: Vec<PathBuf>, frame: Size) {
        let known = self.captures.take();
        let known_as = |file: PathBuf| {
            let same = known.iter().find(|one| one.file == file).cloned();

            same.unwrap_or(ShelvedCapture { file, ..ShelvedCapture::default() })
        };
        let first = ShelvedCapture {
            thumbnail: filled(opened, frame).ok(),
            source: Some(0),
            ..ShelvedCapture::default()
        };
        let others: Vec<ShelvedCapture> = files.into_iter().take(TILE_COUNT).map(known_as).collect();
        let missing = others.iter().filter(|one| one.thumbnail.is_none()).map(|one| one.file.clone()).collect();
        let look = Look::of(opened.size(), opened.pixels());
        self.coming.replace(Some(captures_reader::read_other_thumbnails(missing, frame, look)));
        self.captures.replace(std::iter::once(first).chain(others).collect());
    }

    pub fn is_filling(&self) -> bool {
        self.coming.borrow().is_some()
    }

    pub fn take_what_arrived(&self) {
        while let Some(next) = self.next_to_arrive() {
            match next {
                Ok((file, thumbnail)) => self.keep(&file, thumbnail),
                Err(_) => {
                    self.coming.take();
                }
            }
        }
    }

    fn next_to_arrive(&self) -> Option<std::result::Result<(PathBuf, Option<Image>), TryRecvError>> {
        let received = self.coming.borrow().as_ref()?.try_recv();

        Some(received).filter(|received| !matches!(received, Err(TryRecvError::Empty)))
    }

    fn keep(&self, file: &PathBuf, thumbnail: Option<Image>) {
        let thumbnail = thumbnail.map(Rc::new);
        let mut captures = self.captures.borrow_mut();

        if let Some(capture) = captures.iter_mut().find(|one| one.file == *file) {
            capture.thumbnail = thumbnail;
        }
    }

    pub fn sources(&self) -> Vec<Option<usize>> {
        self.shown().into_iter().map(|capture| capture.source).collect()
    }

    pub fn thumbnails(&self) -> Vec<Rc<Image>> {
        self.shown().into_iter().filter_map(|capture| capture.thumbnail).collect()
    }

    pub fn file_at(&self, tile: usize) -> Option<PathBuf> {
        self.shown().into_iter().nth(tile).map(|capture| capture.file)
    }

    pub fn note_source(&self, file: &PathBuf, source: usize) {
        let mut captures = self.captures.borrow_mut();
        captures.iter_mut().filter(|one| one.file == *file).for_each(|one| one.source = Some(source));
    }

    pub fn carried(&self, (spot, size): (Rect, Size), draw: impl FnOnce() -> Result<Frame>) -> Option<Rc<Image>> {
        let mut kept = self.carried.borrow_mut();
        let current = kept.take().filter(|one| (one.spot, one.size) == (spot, size));

        let drawn = || {
            let whole = draw()?;

            small_copy(&whole, whole.bounds(), size).map(|picture| Carried { spot, size, picture })
        };

        *kept = current.or_else(|| drawn().ok());

        kept.as_ref().map(|one| Rc::clone(&one.picture))
    }

    fn shown(&self) -> Vec<ShelvedCapture> {
        let captures = self.captures.borrow();

        captures.iter().filter(|capture| capture.thumbnail.is_some()).take(TILE_COUNT).cloned().collect()
    }
}

fn filled(opened: &Frame, frame: Size) -> Result<Rc<Image>> {
    let (part, size) = match opened.size().part_to_fill(frame) {
        Some(part) => (part, frame),
        None => (opened.bounds(), opened.size().shrunk_to_fit(frame)),
    };

    small_copy(opened, part, size)
}

pub fn small_copy(picture: &Frame, part: Rect, size: Size) -> Result<Rc<Image>> {
    let mut copy = Frame::blank(size)?;
    copy.stretch(picture, part, Rect::sized(Point::default(), size));

    Ok(Rc::new(copy.image()))
}
