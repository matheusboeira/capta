use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

use super::ports::{DeliveryFailure, Destination, Overwrite, Receipt};
use crate::domain::{geometry::Rect, picture::Picture};

pub struct SameFile {
    first: Rc<dyn Destination>,
    again: Rc<dyn Overwrite>,
    saved_to: RefCell<Option<PathBuf>>,
}

impl SameFile {
    pub fn new(first: Rc<dyn Destination>, again: Rc<dyn Overwrite>) -> SameFile {
        SameFile { first, again, saved_to: RefCell::new(None) }
    }
}

impl Destination for SameFile {
    fn deliver(&self, picture: &Picture, place: Rect) -> Result<Receipt, DeliveryFailure> {
        let saved_to = self.saved_to.borrow().clone();

        let Some(file) = saved_to else {
            let receipt = self.first.deliver(picture, place)?;
            self.saved_to.replace(receipt.file().map(Path::to_path_buf));
            return Ok(receipt);
        };

        self.again.write_over(picture, &file)
    }

    fn asks_first(&self) -> bool {
        self.saved_to.borrow().is_none() && self.first.asks_first()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::image::Image;

    struct Folder {
        names: RefCell<Vec<&'static str>>,
        written: RefCell<Vec<PathBuf>>,
    }

    impl Folder {
        fn naming(names: Vec<&'static str>) -> Rc<Folder> {
            Rc::new(Folder {
                names: RefCell::new(names),
                written: RefCell::new(Vec::new()),
            })
        }
    }

    impl Destination for Folder {
        fn deliver(&self, _picture: &Picture, _place: Rect) -> Result<Receipt, DeliveryFailure> {
            let name = self.names.borrow_mut().pop().ok_or(DeliveryFailure::Cancelled)?;
            self.written.borrow_mut().push(PathBuf::from(name));

            Ok(Receipt::Saved(PathBuf::from(name)))
        }

        fn asks_first(&self) -> bool {
            true
        }
    }

    impl Overwrite for Folder {
        fn write_over(&self, _picture: &Picture, file: &Path) -> Result<Receipt, DeliveryFailure> {
            self.written.borrow_mut().push(file.to_path_buf());

            Ok(Receipt::Saved(file.to_path_buf()))
        }
    }

    fn picture() -> Picture {
        Picture::from(Image { width: 1, height: 1, bgra_pixels: vec![0] })
    }

    fn save(file: &SameFile) -> Result<Receipt, DeliveryFailure> {
        file.deliver(&picture(), Rect::default())
    }

    #[test]
    fn the_first_save_picks_the_file_and_the_next_ones_write_over_it() {
        let folder = Folder::naming(vec!["C:\\b.png", "C:\\a.png"]);
        let file = SameFile::new(folder.clone(), folder.clone());
        let asked_before = file.asks_first();
        let saves = [save(&file), save(&file)];

        assert_eq!((asked_before, file.asks_first()), (true, false));
        assert_eq!(
            saves.map(|saved| saved.ok().and_then(|receipt| receipt.file().map(Path::to_path_buf))),
            [Some(PathBuf::from("C:\\a.png")), Some(PathBuf::from("C:\\a.png"))]
        );
        assert_eq!(*folder.written.borrow(), [PathBuf::from("C:\\a.png"), PathBuf::from("C:\\a.png")]);
    }

    #[test]
    fn a_first_save_cancelled_asks_again_next_time() {
        let folder = Folder::naming(Vec::new());
        let file = SameFile::new(folder.clone(), folder.clone());

        assert_eq!(save(&file), Err(DeliveryFailure::Cancelled));
        assert!(file.asks_first());
    }
}
