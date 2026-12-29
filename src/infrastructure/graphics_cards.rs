use std::{
    cmp::Reverse,
    ffi::c_void,
    ptr,
    sync::{Arc, Mutex, PoisonError},
    thread,
};

use windows::{
    Win32::{
        Graphics::Dxgi::{DXGI_ADAPTER_DESC1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIAdapter1, IDXGIFactory1},
        Media::MediaFoundation::{
            IMFActivate, MFMediaType_Video, MFT_CATEGORY_VIDEO_DECODER, MFT_CATEGORY_VIDEO_ENCODER, MFT_ENUM_FLAG,
            MFT_ENUM_FLAG_ASYNCMFT, MFT_ENUM_FLAG_HARDWARE, MFT_ENUM_FLAG_SYNCMFT, MFT_REGISTER_TYPE_INFO,
            MFVideoFormat_AV1,
        },
        System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize},
    },
    core::{Error, GUID, HRESULT, Interface, Result, s, w},
};

use super::library::{Library, made};
use crate::{
    application::ports::{CardSurvey, Wake},
    domain::graphics_card::{GraphicsCard, maker_of},
};

const AV1: MFT_REGISTER_TYPE_INFO = MFT_REGISTER_TYPE_INFO {
    guidMajorType: MFMediaType_Video,
    guidSubtype: MFVideoFormat_AV1,
};

type CreateFactory = unsafe extern "system" fn(*const GUID, *mut *mut c_void) -> HRESULT;
type FindTransforms = unsafe extern "system" fn(
    GUID,
    MFT_ENUM_FLAG,
    *const MFT_REGISTER_TYPE_INFO,
    *const MFT_REGISTER_TYPE_INFO,
    *mut *mut Option<IMFActivate>,
    *mut u32,
) -> HRESULT;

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
        self.adapters
            .first()
            .map(|(about, _)| GraphicsCard { maker: maker_of(about.VendorId), records_av1: records_av1() })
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
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let card = GraphicsCards::strongest_first().and_then(|cards| cards.strongest());
            unsafe { CoUninitialize() };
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

pub fn records_av1() -> bool {
    let Some(platform) = Library::load(w!("mfplat.dll")) else {
        return false;
    };

    let Some(find) = platform.export::<FindTransforms>(s!("MFTEnumEx")) else {
        return false;
    };

    let any_decoder = MFT_ENUM_FLAG_SYNCMFT | MFT_ENUM_FLAG_ASYNCMFT;

    is_any(|found, count| unsafe {
        find(MFT_CATEGORY_VIDEO_ENCODER, MFT_ENUM_FLAG_HARDWARE, ptr::null(), &AV1, found, count)
    }) && is_any(|found, count| unsafe {
        find(MFT_CATEGORY_VIDEO_DECODER, any_decoder, &AV1, ptr::null(), found, count)
    })
}

fn is_any(find: impl FnOnce(*mut *mut Option<IMFActivate>, *mut u32) -> HRESULT) -> bool {
    let (mut found, mut count) = (ptr::null_mut(), 0);

    if find(&mut found, &mut count).is_err() || found.is_null() {
        return false;
    }

    for index in 0..count as usize {
        drop(unsafe { found.add(index).read() });
    }

    unsafe { CoTaskMemFree(Some(found.cast())) };

    count > 0
}
