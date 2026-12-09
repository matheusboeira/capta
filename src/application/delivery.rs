use std::rc::Rc;

use super::{ports::Destination, session::Ending};

pub struct Destinations {
    pub clipboard: Rc<dyn Destination>,
    pub file: Rc<dyn Destination>,
}

impl Destinations {
    pub fn for_ending(&self, ending: Ending) -> Option<Rc<dyn Destination>> {
        match ending {
            Ending::Cancel => None,
            Ending::Copy => Some(Rc::clone(&self.clipboard)),
            Ending::Save => Some(Rc::clone(&self.file)),
        }
    }
}
