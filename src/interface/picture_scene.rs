use windows::{
    Win32::Graphics::Gdi::{BitBlt, HDC, SRCCOPY},
    core::Result,
};

use crate::{
    application::viewport::{ACTUAL_SIZE, Viewport},
    domain::{
        geometry::{Point, Rect, Size},
        shapes::Color,
    },
    infrastructure::{
        chrome_canvas::Tint,
        frame::Frame,
        resampling::{Zooming, resample},
    },
};

pub const DESKS: [Desk; 2] = [
    Desk {
        color: Color { red: 0x3A, green: 0x3D, blue: 0x44 },
        shadow: Tint { color: Color { red: 0, green: 0, blue: 0 }, opacity: 0x57 },
    },
    Desk {
        color: Color { red: 0xD3, green: 0xD6, blue: 0xDA },
        shadow: Tint { color: Color { red: 0x1E, green: 0x24, blue: 0x2E }, opacity: 0x38 },
    },
];

const ZOOMED_BAND: i32 = 64;
const SHEET_THICKNESS: i32 = 2;
const SHADOW_DROP: i32 = 14;
const SHADOW_SPREAD: f32 = 17.0;
const LOGISTIC_PER_SPREAD: f32 = 1.702;
const CHANNEL_MAX: f32 = 255.0;

pub struct Desk {
    pub color: Color,
    pub shadow: Tint,
}

pub struct PictureScene {
    pub viewport: Viewport,
    pub desk: &'static Desk,
}

struct SheetShadow {
    desk: &'static Desk,
    edge: Rect,
    from: Point,
    across: Vec<f32>,
    down: Vec<f32>,
}

impl SheetShadow {
    fn of(sheet: Rect, scene: &PictureScene, dirty: Rect) -> SheetShadow {
        let scale = scene.viewport.scale();
        let soft = sheet.translated(Point { x: 0, y: scale.px(SHADOW_DROP) });
        let spread = scale.exact_px(SHADOW_SPREAD);
        let shade = |at: i32, start: i32, end: i32| covered(at - start, spread) - covered(at - end, spread);

        SheetShadow {
            desk: scene.desk,
            edge: sheet.translated(Point { x: 0, y: scale.px(SHEET_THICKNESS) }),
            from: dirty.origin(),
            across: (dirty.left..dirty.right).map(|x| shade(x, soft.left, soft.right)).collect(),
            down: (dirty.top..dirty.bottom).map(|y| shade(y, soft.top, soft.bottom)).collect(),
        }
    }

    fn pixel(&self, at: Point) -> u32 {
        let Tint { color, opacity } = self.desk.shadow;
        let opacity = f32::from(opacity) / CHANNEL_MAX;
        let soft = self.across[(at.x - self.from.x) as usize] * self.down[(at.y - self.from.y) as usize];
        let hard = f32::from(u8::from(self.edge.contains(at)));
        let light = (1.0 - opacity * soft) * (1.0 - opacity * hard);

        self.desk.color.blended_with(color, 1.0 - light).to_bgra()
    }
}

fn covered(past_the_edge: i32, spread: f32) -> f32 {
    1.0 / (1.0 + (-LOGISTIC_PER_SPREAD * past_the_edge as f32 / spread).exp())
}

impl PictureScene {
    pub fn compose(&self, dirty: Rect, part: impl Fn(Rect) -> Result<Frame>) -> Result<Frame> {
        let mut scene = self.picture_under(dirty, part)?;
        self.frame_the_picture(&mut scene, dirty);

        Ok(scene)
    }

    fn picture_under(&self, dirty: Rect, part: impl Fn(Rect) -> Result<Frame>) -> Result<Frame> {
        if self.viewport.zoom() == ACTUAL_SIZE {
            return part(self.viewport.area_on_picture(dirty));
        }

        let mut scene = Frame::blank(dirty.size())?;
        let shown = self.viewport.area_on_window(self.viewport.paper()).intersection(dirty);

        for band in shown.into_iter().flat_map(bands_of) {
            self.zoom_band(&mut scene, band, dirty.origin(), &part)?;
        }

        Ok(scene)
    }

    fn zoom_band(
        &self,
        scene: &mut Frame,
        band: Rect,
        origin: Point,
        part: impl Fn(Rect) -> Result<Frame>,
    ) -> Result<()> {
        let Some(from) = self.viewport.area_on_picture(band).intersection(self.viewport.paper()) else {
            return Ok(());
        };

        let zooming = Zooming {
            zoom: self.viewport.zoom(),
            corner: self.viewport.point_on_window(Point::default()),
            from: from.origin(),
            to: band,
            origin,
        };

        resample(scene, &part(from)?, zooming);

        Ok(())
    }

    fn frame_the_picture(&self, scene: &mut Frame, dirty: Rect) {
        let sheet = self.viewport.area_on_window(self.viewport.paper());
        let shown = sheet.intersection(self.viewport.stage());
        let nothing = Rect::sized(dirty.origin(), Size::default());
        let hole = shown.and_then(|shown| shown.intersection(dirty)).unwrap_or(nothing);

        let bands = dirty.around_hole(hole);

        if bands.is_empty() {
            return;
        }

        let shadow = SheetShadow::of(sheet, self, dirty);

        for band in bands {
            scene.paint_area(band, dirty.origin(), |at| shadow.pixel(at));
        }
    }
}

pub fn part_of(picture: &Frame, area: Rect) -> Result<Frame> {
    let mut part = Frame::blank(area.size())?;

    if let Some(inside) = area.intersection(picture.bounds()) {
        part.copy_area(picture, inside, area.origin(), std::convert::identity);
    }

    Ok(part)
}

pub fn show(dc: HDC, scene: &Frame, area: Rect) {
    let _ = unsafe { BitBlt(dc, area.left, area.top, area.width(), area.height(), Some(scene.dc()), 0, 0, SRCCOPY) };
}

fn bands_of(area: Rect) -> impl Iterator<Item = Rect> {
    (area.top..area.bottom).step_by(ZOOMED_BAND as usize).map(move |top| Rect {
        top,
        bottom: (top + ZOOMED_BAND).min(area.bottom),
        ..area
    })
}
