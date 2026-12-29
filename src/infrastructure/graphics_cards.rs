use std::{
    cmp::Reverse,
    ffi::c_void,
    sync::{Arc, Mutex, PoisonError},
    thread,
};

use windows::{
    Win32::Graphics::Dxgi::{DXGI_ADAPTER_DESC1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIAdapter1, IDXGIFactory1},
    core::{Error, GUID, HRESULT, Interface, Result, s, w},
};

use super::library::{Library, made};
use crate::{
    application::ports::{CardSurvey, Wake},
    domain::graphics_card::{GraphicsCard, maker_of},
};

type CreateFactory = unsafe extern "system" fn(*const GUID, *mut *mut c_void) -> HRESULT;

pub struct GraphicsCards {
    adapters: Vec<(DXGI_ADAPTER_DESC1, IDXGIAdapter1)>,
    _graphics: Library,
}

impl GraphicsCards {
    pub fn strongest_first() -> Option<GraphicsCards> {
        let graphics = Library::load(w!("dxgi.dll"))?;
        let described = adapters_of(&graphics).ok()?.into_iter().filter_map(described);
        let mut adapters: Vec<_> = described.filter(|(about, _)| !is_software(about)).collect();
        adapters.sort_by_key(|(about, _)| Reverse(about.DedicatedVideoMemory));

        Some(GraphicsCards { adapters, _graphics: graphics })
    }

    pub fn adapters(&self) -> impl Iterator<Item = &IDXGIAdapter1> {
        self.adapters.iter().map(|(_, adapter)| adapter)
    }

    fn strongest(&self) -> Option<GraphicsCard> {
        self.adapters.first().map(|(about, _)| GraphicsCard { maker: maker_of(about.VendorId) })
    }
}

#[derive(Default)]
pub struct RecordingCard {
    found: Arc<Mutex<Option<GraphicsCard>>>,
}

impl CardSurvey for RecordingCard {
    fn look(&self, wake: Wake) {
        let found = Arc::clone(&self.found);

        thread::spawn(move || {
            let card = GraphicsCards::strongest_first().and_then(|cards| cards.strongest());
            *found.lock().unwrap_or_else(PoisonError::into_inner) = card;
            wake();
        });
    }

    fn found(&self) -> Option<GraphicsCard> {
        *self.found.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn adapters_of(graphics: &Library) -> Result<Vec<IDXGIAdapter1>> {
    let create_factory: CreateFactory = graphics.export(s!("CreateDXGIFactory1")).ok_or_else(Error::empty)?;
    let factory: IDXGIFactory1 = made(|raw| unsafe { create_factory(&IDXGIFactory1::IID, raw) })?;

    Ok((0..).map_while(|index| unsafe { factory.EnumAdapters1(index) }.ok()).collect())
}

fn described(adapter: IDXGIAdapter1) -> Option<(DXGI_ADAPTER_DESC1, IDXGIAdapter1)> {
    let about = unsafe { adapter.GetDesc1() }.ok()?;

    Some((about, adapter))
}

fn is_software(about: &DXGI_ADAPTER_DESC1) -> bool {
    about.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0
}
