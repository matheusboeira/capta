use std::rc::Rc;

use super::{
    ports::{CodeOutlet, DeliveryFailure, Destination, Receipt},
    session::Ending,
};
use crate::domain::texts::{PLACEHOLDER, Texts};

pub struct Destinations {
    pub clipboard: Rc<dyn Destination>,
    pub text: Rc<dyn Destination>,
    pub file: Rc<dyn Destination>,
    pub color: Rc<dyn Destination>,
    pub pins: Rc<dyn Destination>,
    pub scrolling: Rc<dyn Destination>,
    pub recording: Rc<dyn Destination>,
    pub code_copy: Rc<dyn CodeOutlet>,
    pub browser: Rc<dyn CodeOutlet>,
}

impl Destinations {
    pub fn for_ending(&self, ending: Ending) -> Option<Rc<dyn Destination>> {
        match ending {
            Ending::Cancel | Ending::CopyCode | Ending::OpenLink => None,
            Ending::Copy => Some(Rc::clone(&self.clipboard)),
            Ending::CopyText => Some(Rc::clone(&self.text)),
            Ending::Save => Some(Rc::clone(&self.file)),
            Ending::CopyColor => Some(Rc::clone(&self.color)),
            Ending::Pin => Some(Rc::clone(&self.pins)),
            Ending::Scroll => Some(Rc::clone(&self.scrolling)),
            Ending::Record => Some(Rc::clone(&self.recording)),
        }
    }

    pub fn for_code(&self, ending: Ending) -> Option<Rc<dyn CodeOutlet>> {
        match ending {
            Ending::CopyCode => Some(Rc::clone(&self.code_copy)),
            Ending::OpenLink => Some(Rc::clone(&self.browser)),
            _ => None,
        }
    }
}

pub fn done_text(ending: Ending, receipt: &Receipt, texts: &Texts) -> String {
    let [copied, text_copied, saved] = texts.done_in_editor;
    let name = receipt.file().and_then(|file| file.file_name()).map(|name| name.to_string_lossy());

    match name {
        Some(name) => saved.replace(PLACEHOLDER, &name),
        None => [copied, text_copied][usize::from(ending == Ending::CopyText)].into(),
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

    #[test]
    fn the_editor_says_what_was_copied_and_the_name_of_the_file_saved() {
        let saved = Receipt::Saved(PathBuf::from("C:\\Capturas\\captura 1.png"));
        let texts = &crate::domain::texts::PORTUGUESE;

        assert_eq!(done_text(Ending::Copy, &Receipt::Copied, texts), "Copiada");
        assert_eq!(done_text(Ending::CopyText, &Receipt::Copied, texts), "Texto copiado");
        assert_eq!(done_text(Ending::Save, &saved, texts), "Salva em captura 1.png");
    }
}
