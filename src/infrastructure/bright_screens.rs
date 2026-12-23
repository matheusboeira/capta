use std::{
    thread,
    time::{Duration, Instant},
};

use windows::{
    Graphics::{
        Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession},
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
    },
    Win32::{
        Devices::Display::{
            DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL,
            DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_DEVICE_INFO_TYPE, DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO,
            DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SDR_WHITE_LEVEL,
            DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
        },
        Foundation::{ERROR_SUCCESS, POINT},
        Graphics::{
            Direct3D11::{D3D11_USAGE_STAGING, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D},
            Dxgi::Common::DXGI_FORMAT_R16G16B16A16_FLOAT,
            Gdi::{HMONITOR, MONITOR_DEFAULTTONULL, MonitorFromPoint},
        },
        System::WinRT::{Direct3D11::IDirect3DDxgiInterfaceAccess, Graphics::Capture::IGraphicsCaptureItemInterop},
    },
    core::{Error, Interface, Result, factory},
};

use super::{
    direct3d::{Direct3D, read_rows, texture},
    screen_areas::area_of,
};
use crate::domain::{
    bright_colors::{HalfPixel, Shades},
    geometry::{Rect, Size},
};

const HDR_ON: u32 = 1 << 1;
const ONLY_WIDER_COLORS: u32 = 1 << 2;
const LEVEL_OF_PLAIN_WHITE: f32 = 1000.0;
const PICTURES_KEPT: i32 = 1;
const PICTURE_WAIT: Duration = Duration::from_millis(500);
const LOOK_AGAIN_AFTER: Duration = Duration::from_millis(1);

pub struct BrightPicture {
    pub area: Rect,
    pub bgra_pixels: Vec<u32>,
}

struct BrightScreen {
    monitor: HMONITOR,
    area: Rect,
    white: f32,
}

struct Camera {
    context: ID3D11DeviceContext,
    device: ID3D11Device,
    shared_device: IDirect3DDevice,
    _direct3d: Direct3D,
}

pub fn photograph() -> Vec<BrightPicture> {
    let screens = bright_screens();

    if screens.is_empty() {
        return Vec::new();
    }

    let Ok(camera) = Camera::open() else {
        return Vec::new();
    };

    screens.iter().filter_map(|screen| camera.photograph(screen).ok()).collect()
}

pub fn white_of_the_screen_at(place: Rect) -> Option<f32> {
    bright_screens().iter().find(|screen| screen.area == place).map(|screen| screen.white)
}

impl Camera {
    fn open() -> Result<Camera> {
        let direct3d = Direct3D::load().ok_or_else(Error::empty)?;
        let (device, context) = direct3d.device_without_the_card()?;
        let shared_device = direct3d.wrapped(&device)?;

        Ok(Camera { context, device, shared_device, _direct3d: direct3d })
    }

    fn photograph(&self, screen: &BrightScreen) -> Result<BrightPicture> {
        let size = screen.area.size();
        let halves = self.halves_of(screen.monitor, size)?;
        let shades = Shades::with_white_at(screen.white);
        let mut bgra_pixels = Vec::with_capacity(size.width as usize * size.height as usize);

        unsafe {
            read_rows(&self.context, &halves, size, |row: &[HalfPixel]| {
                bgra_pixels.extend(row.iter().map(|pixel| shades.bgra(*pixel)));
            })?
        };

        Ok(BrightPicture { area: screen.area, bgra_pixels })
    }

    fn halves_of(&self, monitor: HMONITOR, size: Size) -> Result<ID3D11Texture2D> {
        let maker = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = unsafe { maker.CreateForMonitor(monitor)? };
        let shown = item.Size()?;

        if (shown.Width, shown.Height) != (size.width, size.height) {
            return Err(Error::empty());
        }

        let halves = DirectXPixelFormat::R16G16B16A16Float;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&self.shared_device, halves, PICTURES_KEPT, shown)?;
        let session = pool.CreateCaptureSession(&item)?;
        let read = start(&session).and_then(|()| self.first_picture(&pool, size));
        let _ = session.Close();
        let _ = pool.Close();

        read
    }

    fn first_picture(&self, pool: &Direct3D11CaptureFramePool, size: Size) -> Result<ID3D11Texture2D> {
        let started = Instant::now();

        while started.elapsed() < PICTURE_WAIT {
            if let Ok(picture) = pool.TryGetNextFrame() {
                let surface: IDirect3DDxgiInterfaceAccess = picture.Surface()?.cast()?;
                let shown: ID3D11Texture2D = unsafe { surface.GetInterface()? };
                let readable = texture(&self.device, size, DXGI_FORMAT_R16G16B16A16_FLOAT, D3D11_USAGE_STAGING)?;
                unsafe { self.context.CopyResource(&readable, &shown) };

                return Ok(readable);
            }

            thread::sleep(LOOK_AGAIN_AFTER);
        }

        Err(Error::empty())
    }
}

fn start(session: &GraphicsCaptureSession) -> Result<()> {
    let _ = session.SetIsBorderRequired(false);
    session.SetIsCursorCaptureEnabled(false)?;

    session.StartCapture()
}

fn bright_screens() -> Vec<BrightScreen> {
    let (paths, modes) = active_displays().unwrap_or_default();

    paths.iter().filter_map(|path| bright_screen(path, &modes)).collect()
}

fn active_displays() -> Option<(Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>)> {
    let (mut path_count, mut mode_count) = (0, 0);
    unsafe { GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count) }.ok().ok()?;
    let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
    let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];

    let asked = unsafe {
        QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            None,
        )
    };

    asked.ok().ok()?;
    paths.truncate(path_count as usize);
    modes.truncate(mode_count as usize);

    Some((paths, modes))
}

fn bright_screen(path: &DISPLAYCONFIG_PATH_INFO, modes: &[DISPLAYCONFIG_MODE_INFO]) -> Option<BrightScreen> {
    if !is_in_hdr(path) {
        return None;
    }

    let corner = unsafe {
        let source = modes.get(path.sourceInfo.Anonymous.modeInfoIdx as usize)?;

        source.Anonymous.sourceMode.position
    };

    let monitor = unsafe { MonitorFromPoint(POINT { x: corner.x, y: corner.y }, MONITOR_DEFAULTTONULL) };

    Some(BrightScreen { monitor, area: area_of(monitor)?, white: white_of(path)? })
}

fn is_in_hdr(path: &DISPLAYCONFIG_PATH_INFO) -> bool {
    let mut color = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO {
        header: question_about::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>(
            path,
            DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
        ),
        ..Default::default()
    };
    let answered = unsafe { DisplayConfigGetDeviceInfo(&mut color.header) };
    let state = unsafe { color.Anonymous.value };

    answered == ERROR_SUCCESS.0 as i32 && state & (HDR_ON | ONLY_WIDER_COLORS) == HDR_ON
}

fn white_of(path: &DISPLAYCONFIG_PATH_INFO) -> Option<f32> {
    let mut white = DISPLAYCONFIG_SDR_WHITE_LEVEL {
        header: question_about::<DISPLAYCONFIG_SDR_WHITE_LEVEL>(path, DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL),
        ..Default::default()
    };
    let answered = unsafe { DisplayConfigGetDeviceInfo(&mut white.header) };

    (answered == ERROR_SUCCESS.0 as i32 && white.SDRWhiteLevel > 0)
        .then_some(white.SDRWhiteLevel as f32 / LEVEL_OF_PLAIN_WHITE)
}

fn question_about<Answer>(
    path: &DISPLAYCONFIG_PATH_INFO,
    question: DISPLAYCONFIG_DEVICE_INFO_TYPE,
) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
    DISPLAYCONFIG_DEVICE_INFO_HEADER {
        r#type: question,
        size: size_of::<Answer>() as u32,
        adapterId: path.targetInfo.adapterId,
        id: path.targetInfo.id,
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTOPRIMARY;

    use super::*;
    use crate::infrastructure::frame::Frame;

    const MOSTLY: usize = 95;

    fn first_screen(white: f32) -> BrightScreen {
        let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };

        BrightScreen { monitor, area: area_of(monitor).unwrap(), white }
    }

    #[test]
    #[ignore]
    fn the_picture_of_a_screen_matches_what_windows_shows() {
        let white = bright_screens().first().map_or(1.0, |screen| screen.white);
        let screen = first_screen(white);
        let shown = Frame::blank(screen.area.size()).unwrap();
        shown.recapture(screen.area).unwrap();

        for _ in 0..3 {
            let started = Instant::now();
            let picture = Camera::open().unwrap().photograph(&screen).unwrap();
            let taken = started.elapsed();
            let pixels = shown.image().bgra_pixels;
            let alike = picture.bgra_pixels.iter().zip(&pixels).filter(|(one, other)| one == other).count();

            println!("white at {white}: {}% alike in {taken:?}", alike * 100 / pixels.len());
            assert_eq!(picture.bgra_pixels.len(), pixels.len());
            assert!(alike * 100 / pixels.len() >= MOSTLY);
        }
    }

    #[test]
    #[ignore]
    fn asking_which_screens_are_in_hdr_is_quick() {
        let started = Instant::now();
        let found = bright_screens().len();

        println!("{found} in HDR, asked in {:?}", started.elapsed());
        assert!(started.elapsed() < Duration::from_millis(50));
    }
}
