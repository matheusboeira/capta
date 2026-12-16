use std::rc::Rc;

use super::{
    ports::{DeliveryFailure, Destination, Receipt},
    session::Ending,
};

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
            Ending::Cancel | Ending::Leave => None,
            Ending::Copy => Some(Rc::clone(&self.clipboard)),
            Ending::CopyText => Some(Rc::clone(&self.text)),
            Ending::Save => Some(Rc::clone(&self.file)),
            Ending::CopyColor => Some(Rc::clone(&self.color)),
            Ending::Pin => Some(Rc::clone(&self.pins)),
            Ending::Scroll => Some(Rc::clone(&self.scrolling)),
        }
    }
}

pub fn is_announced(delivery: &Result<Receipt, DeliveryFailure>, notifies: bool) -> bool {
    delivery.is_err() || notifies
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn a_success_is_announced_only_when_notices_are_on_and_a_failure_always() {
        let saved = Ok(Receipt::Saved(PathBuf::from("C:\\Capturas\\captura.png")));

        assert!(is_announced(&saved, true));
        assert!(!is_announced(&saved, false));
        assert!(is_announced(&Err(DeliveryFailure::NotSaved), false));
    }
}
