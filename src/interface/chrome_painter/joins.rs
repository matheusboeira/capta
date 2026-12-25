use std::rc::Rc;

use windows::Win32::Graphics::Gdi::HDC;

use super::{
    ACCENT, BOX_RADIUS, CAPTION_LINE, CLOSE_HOVER, ChromePainter, DialLook, ICON_LINE, PRIMARY, WHITE, centered,
    centered_square, paint_lined, with_viewport, write_centered,
};
use crate::{
    application::{
        carrying::{JoinedChrome, RemoveButton},
        chrome::Label,
        join_panel::{CaptureTile, JoinChrome, PasteButton, Switch},
    },
    domain::{
        geometry::{Point, Rect, Size},
        image::Image,
        shapes::Color,
    },
    infrastructure::{
        chrome_canvas::{CIRCLE, ChromeCanvas, Dashes, Tint},
        frame::Frame,
        gdi::colorref,
        icons::{self, Icon},
    },
};

const DIVIDER_PIXELS: i32 = 1;
const WAY_ICONS: [Icon; 3] = [icons::SIDE_BY_SIDE, icons::STACKED, icons::IN_A_GRID];
const TILE_RADIUS: f32 = 6.0;
const PASTE_RADIUS: f32 = 6.0;
const RING: f32 = 2.0;
const THUMBNAIL_RADIUS: f32 = 3.0;
const PLUS_ICON: i32 = 12;
const PLUS_LINE: f32 = 2.4;
const PLUS_INK: Color = Color { red: 0x1B, green: 0x1B, blue: 0x1B };
const LEAVE_ICON: i32 = 10;
const KNOB: i32 = 13;
const KNOB_INSET: i32 = 2;
const OUTLINE: f32 = 2.0;
const REMOVE_FILLS: [Tint; 2] = [
    Tint {
        color: Color { red: 0x14, green: 0x16, blue: 0x1A },
        opacity: 0xC8,
    },
    Tint::opaque(CLOSE_HOVER),
];
const REMOVE_ICON: i32 = 14;
const HOLE_FILL: Tint = Tint {
    color: Color { red: 0x8B, green: 0x93, blue: 0xA3 },
    opacity: 0x24,
};
const HOLE_LINE: Color = Color { red: 0x8B, green: 0x93, blue: 0xA3 };
const HOLE_DASH: Dashes = Dashes { width: 2.0, length: 6.0 };
const LANDING_EDGE: i32 = 2;
const CARRIED_RADIUS: f32 = 4.0;

impl ChromePainter {
    pub fn paint_join_panel(&self, scene: &mut Frame, origin: Point, chrome: &JoinChrome, thumbnails: &[Rc<Image>]) {
        let dc = scene.dc();
        let mut canvas = ChromeCanvas::new(scene, origin);

        if canvas.touches(chrome.panel) {
            with_viewport(dc, origin, || self.paint_join_parts(dc, &mut canvas, chrome, thumbnails));
        }
    }

    fn paint_join_parts(&self, dc: HDC, canvas: &mut ChromeCanvas, chrome: &JoinChrome, thumbnails: &[Rc<Image>]) {
        let colors = &self.window.column;
        let seam = Rect { right: chrome.panel.left + DIVIDER_PIXELS, ..chrome.panel };

        canvas.fill_rounded(chrome.panel, 0.0, Tint::opaque(colors.panel));
        canvas.fill_rounded(seam, 0.0, Tint::opaque(self.window.slab));
        canvas.fill_rounded(chrome.divider, 0.0, Tint::opaque(self.window.panel_line));
        self.paint_segments(dc, canvas, &chrome.ways);

        for (icon, area) in WAY_ICONS.into_iter().zip(&chrome.way_icons) {
            paint_lined(canvas, (icon, ICON_LINE), *area, Tint::opaque(self.window.text));
        }

        self.write(dc, &chrome.title, self.window.text);
        chrome.count.iter().for_each(|count| self.write(dc, count, colors.name));

        for (tile, thumbnail) in chrome.tiles.iter().zip(thumbnails) {
            self.paint_capture_tile(dc, canvas, tile, thumbnail);
        }

        self.paint_paste(dc, canvas, &chrome.paste);
        let look = [self.dial_look(), self.window.resting][usize::from(chrome.note.is_some())];
        self.paint_dial(dc, canvas, &chrome.gap, look);
        self.paint_even(dc, canvas, &chrome.even, look);
        chrome.note.iter().for_each(|note| self.write(dc, note, colors.name));
        chrome.reset.iter().for_each(|reset| self.paint_reset(dc, canvas, reset));
    }

    fn paint_capture_tile(&self, dc: HDC, canvas: &mut ChromeCanvas, tile: &CaptureTile, thumbnail: &Image) {
        let (radius, ring) = (self.scale.exact_px(TILE_RADIUS), self.scale.exact_px(RING));
        let place = centered(tile.area, Size { width: thumbnail.width, height: thumbnail.height });
        canvas.fill_rounded(tile.area, radius, Tint::opaque(self.window.groove));
        canvas.picture(thumbnail, place.origin(), self.scale.exact_px(THUMBNAIL_RADIUS));

        if let Some(plus) = tile.plus {
            canvas.outline_rounded(tile.area, radius, Tint::opaque(self.window.titles[1].zoom), ring);
            canvas.fill_rounded(plus, CIRCLE, Tint::opaque(WHITE));
            let icon = centered_square(plus, self.scale.px(PLUS_ICON));
            paint_lined(canvas, (icons::PLUS, PLUS_LINE), icon, Tint::opaque(PLUS_INK));
        }

        if let Some(badge) = &tile.place {
            canvas.outline_rounded(tile.area, radius, Tint::opaque(ACCENT), ring);
            canvas.fill_rounded(badge.area, CIRCLE, Tint::opaque(PRIMARY));
            self.paint_badge(dc, canvas, badge, tile.is_leaving);
        }
    }

    fn paint_badge(&self, dc: HDC, canvas: &mut ChromeCanvas, badge: &Label, is_leaving: bool) {
        if is_leaving {
            let icon = centered_square(badge.area, self.scale.px(LEAVE_ICON));
            return paint_lined(canvas, (icons::CLOSE, PLUS_LINE), icon, Tint::opaque(WHITE));
        }

        write_centered(dc, &badge.text, badge.area, self.font_of(badge), colorref(WHITE));
    }

    fn paint_paste(&self, dc: HDC, canvas: &mut ChromeCanvas, paste: &PasteButton) {
        let colors = &self.window.column;
        let ink = [colors.disabled, self.window.text][usize::from(paste.is_enabled)];
        let fill = [self.window.slab, colors.hover][usize::from(paste.is_enabled && paste.is_hovered)];
        canvas.fill_rounded(paste.area, self.scale.exact_px(PASTE_RADIUS), Tint::opaque(fill));
        paint_lined(canvas, (icons::PASTE, ICON_LINE), paste.icon, Tint::opaque(ink));
        self.write(dc, &paste.text, ink);
        paste.key.iter().for_each(|key| self.write(dc, key, self.window.slab_key));
    }

    fn paint_even(&self, dc: HDC, canvas: &mut ChromeCanvas, even: &Switch, look: DialLook) {
        let (side, inset) = (self.scale.px(KNOB), self.scale.px(KNOB_INSET));
        let left = [even.area.left + inset, even.area.right - inset - side][usize::from(even.is_on)];
        let knob = centered_square(Rect { left, right: left + side, ..even.area }, side);
        let track = [look.track, look.filled][usize::from(even.is_on)];
        self.write(dc, &even.name, look.name);
        canvas.fill_rounded(even.area, CIRCLE, Tint::opaque(track));
        canvas.fill_circle(knob, side as f32, Tint::opaque(look.knob));
    }

    pub fn paint_joined(&self, scene: &mut Frame, origin: Point, chrome: &JoinedChrome, carried: Option<&Image>) {
        let mut canvas = ChromeCanvas::new(scene, origin);

        if let Some(outlined) = chrome.outlined {
            canvas.outline_rounded(outlined, 0.0, Tint::opaque(ACCENT), self.scale.exact_px(OUTLINE));
        }

        if let Some(remove) = chrome.remove {
            self.paint_remove(&mut canvas, remove);
        }

        if let Some(hole) = chrome.hole {
            let dashes = Dashes {
                width: self.scale.exact_px(HOLE_DASH.width),
                length: self.scale.exact_px(HOLE_DASH.length),
            };
            canvas.fill_rounded(hole, 0.0, HOLE_FILL);
            canvas.outline_dashed(hole, self.scale.exact_px(CARRIED_RADIUS), Tint::opaque(HOLE_LINE), dashes);
        }

        if let Some(line) = chrome.line {
            canvas.fill_rounded(line.inflated(self.scale.px(LANDING_EDGE)), CIRCLE, Tint::opaque(WHITE));
            canvas.fill_rounded(line, CIRCLE, Tint::opaque(ACCENT));
        }

        if let Some((area, picture)) = chrome.carried.zip(carried) {
            let radius = self.scale.exact_px(CARRIED_RADIUS);
            self.cast_shadow(&mut canvas, area, radius);
            canvas.picture(picture, area.origin(), radius);
            canvas.outline_rounded(area, radius, Tint::opaque(ACCENT), self.scale.exact_px(OUTLINE));
        }
    }

    fn paint_remove(&self, canvas: &mut ChromeCanvas, button: RemoveButton) {
        let icon = centered_square(button.area, self.scale.px(REMOVE_ICON));
        canvas.fill_rounded(button.area, self.scale.exact_px(BOX_RADIUS), REMOVE_FILLS[usize::from(button.is_hovered)]);
        canvas.icon_lined(icons::CLOSE, icon, Tint::opaque(WHITE), self.scale.exact_px(CAPTION_LINE));
    }
}
