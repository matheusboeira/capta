use std::rc::Rc;

use super::{ports::Destination, session::Ending};

pub struct Destinations {
    pub clipboard: Rc<dyn Destination>,
    pub text: Rc<dyn Destination>,
    pub file: Rc<dyn Destination>,
    pub color: Rc<dyn Destination>,
    pub pins: Rc<dyn Destination>,
    pub scrolling: Rc<dyn Destination>,
}

impl Destinations {
    pub fn for_ending(&self, ending: Ending) -> Option<Rc<dyn Destination>> {
        match ending {
            Ending::Cancel => None,
            Ending::Copy => Some(Rc::clone(&self.clipboard)),
            Ending::CopyText => Some(Rc::clone(&self.text)),
            Ending::Save => Some(Rc::clone(&self.file)),
            Ending::CopyColor => Some(Rc::clone(&self.color)),
            Ending::Pin => Some(Rc::clone(&self.pins)),
            Ending::Scroll => Some(Rc::clone(&self.scrolling)),
        }
    }
}
