use std::path::{Path, PathBuf};

use windows::{
    Win32::{
        System::{
            Com::{IBindCtx, IDataObject},
            Ole::{DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropSource, OleInitialize, OleUninitialize},
        },
        UI::Shell::{BHID_DataObject, IShellItem, SHCreateItemFromParsingName, SHDoDragDrop},
    },
    core::{HSTRING, Result},
};

use super::screenshots;
use crate::{
    application::ports::{DeliveryFailure, Destination, Receipt},
    domain::{geometry::Rect, picture::Picture},
};

const DRAGGED_FOLDER: &str = "capta";

pub struct FileDrag;

impl Destination for FileDrag {
    fn deliver(&self, picture: &Picture, _place: Rect) -> std::result::Result<Receipt, DeliveryFailure> {
        let file =
            screenshots::write_png_in(&picture.image, &dragged_folder()).map_err(|_| DeliveryFailure::NotSaved)?;

        match drag(&file) {
            Ok(DROPEFFECT_NONE) => Err(DeliveryFailure::Cancelled),
            Ok(_) => Ok(Receipt::Dropped),
            Err(_) => Err(DeliveryFailure::NotSaved),
        }
    }
}

pub fn drag_file(file: &Path) -> bool {
    drag(file).is_ok_and(|effect| effect != DROPEFFECT_NONE)
}

pub fn forget_dragged_files() {
    let _ = std::fs::remove_dir_all(dragged_folder());
}

fn dragged_folder() -> PathBuf {
    std::env::temp_dir().join(DRAGGED_FOLDER)
}

fn drag(file: &Path) -> Result<DROPEFFECT> {
    let files = file_data(file)?;

    unsafe {
        OleInitialize(None)?;
        let dropped = SHDoDragDrop(None, &files, None::<&IDropSource>, DROPEFFECT_COPY);
        OleUninitialize();

        dropped
    }
}

fn file_data(file: &Path) -> Result<IDataObject> {
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(file), None::<&IBindCtx>)?;

        item.BindToHandler(None::<&IBindCtx>, &BHID_DataObject)
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::{
        Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL},
        Ole::CF_HDROP,
    };

    use super::*;
    use crate::domain::image::Image;

    #[test]
    fn a_dragged_capture_is_offered_as_a_file() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let folder = std::env::temp_dir().join(format!("capta-drag-{}", std::process::id()));
        let image = Image { width: 4, height: 3, bgra_pixels: vec![0xFF3366AA; 12] };
        let file = screenshots::write_png_in(&image, &folder).unwrap();

        let as_files = FORMATETC {
            cfFormat: CF_HDROP.0,
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
            ..Default::default()
        };

        let offered = unsafe { file_data(&file).unwrap().QueryGetData(&as_files) };
        std::fs::remove_dir_all(&folder).unwrap();

        assert!(offered.is_ok());
    }
}
