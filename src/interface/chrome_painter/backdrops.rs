use windows::Win32::Graphics::Gdi::HDC;

use super::{
    ACCENT, BLACK, BOX_RADIUS, ChromePainter, DialLook, HAIRLINE, MARK_LINE, PRIMARY, SEGMENT_RADIUS, THUMB_LINE,
    TRACK_RADIUS, WHITE, centered_square, with_viewport, write_centered, write_left,
};
use crate::{
    application::{
        backdrop_panel::{BackdropChrome, EditorChrome, FadeChrome, TILE_RADIUS, Tile},
        chrome::Label,
        panel_parts::{DialChrome, IconButton, ResetWord, Segments},
    },
    domain::{
        backdrop::{Paint, Wash},
        geometry::{Point, Rect, Size},
        image::Image,
        shapes::Color,
    },
    infrastructure::{
        chrome_canvas::{CIRCLE, ChromeCanvas, Tint},
        frame::Frame,
        gdi::colorref,
        icons,
    },
};

const DIVIDER_PIXELS: i32 = 1;
const CHOSEN_GAP: i32 = 2;
const CHOSEN_RING: i32 = 2;
const MINIATURE_RADIUS: f32 = 2.0;
const MINIATURE_SHADOW: Tint = Tint { color: BLACK, opacity: 0x16 };
const MINIATURE_SHADOW_STEPS: i32 = 3;
const SHADOW_DROP: i32 = 1;
const RAINBOW: f32 = 20.0;
const RAINBOW_DISC: f32 = 13.0;
const PLUS_ICON: i32 = 9;
const UNDERLINE: i32 = 1;
const UNDERLINE_GAP: i32 = 1;
const BUTTON_ICON: i32 = 15;
const TO_THE_RIGHT: i32 = 2;
const DEGREES_IN_AN_EIGHTH: i32 = 45;
const EIGHTHS_OF_THE_ARROW: i32 = 1;

impl ChromePainter {
    pub fn paint_backdrops(
        &self,
        scene: &mut Frame,
        origin: Point,
        chrome: &BackdropChrome,
        miniature: Option<&Image>,
    ) {
        let dc = scene.dc();
        let mut canvas = ChromeCanvas::new(scene, origin);

        if canvas.touches(chrome.panel) {
            with_viewport(dc, origin, || self.paint_backdrop_parts(dc, &mut canvas, chrome, miniature));
        }
    }

    fn paint_backdrop_parts(
        &self,
        dc: HDC,
        canvas: &mut ChromeCanvas,
        chrome: &BackdropChrome,
        miniature: Option<&Image>,
    ) {
        let colors = &self.window.column;
        let seam = Rect { right: chrome.panel.left + DIVIDER_PIXELS, ..chrome.panel };

        canvas.fill_rounded(chrome.panel, 0.0, Tint::opaque(colors.panel));
        canvas.fill_rounded(seam, 0.0, Tint::opaque(self.window.slab));
        self.paint_segments(dc, canvas, &chrome.kinds);
        chrome.words.iter().for_each(|line| self.write(dc, line, colors.name));
        chrome.tiles.iter().for_each(|tile| self.paint_backdrop_tile(canvas, tile, miniature));

        if let Some(editor) = &chrome.editor {
            self.paint_editor(dc, canvas, editor);
        }

        chrome.reset.iter().for_each(|reset| self.paint_reset(dc, canvas, reset));
        chrome.dials.iter().for_each(|dial| self.paint_dial(dc, canvas, dial, self.dial_look()));

        if let Some((name, formats)) = &chrome.format {
            self.write(dc, name, self.window.text);
            self.paint_segments(dc, canvas, formats);
        }
    }

    pub(super) fn write(&self, dc: HDC, label: &Label, color: Color) {
        write_left(dc, &label.text, label.area, self.font_of(label), colorref(color));
    }

    pub(super) fn paint_segments(&self, dc: HDC, canvas: &mut ChromeCanvas, segments: &Segments) {
        let radius = self.scale.exact_px(SEGMENT_RADIUS);
        canvas.fill_rounded(segments.track, self.scale.exact_px(TRACK_RADIUS), Tint::opaque(self.window.groove));

        for segment in &segments.items {
            let fill = match (segment.is_chosen, segment.is_hovered) {
                (true, _) => Some(Tint::opaque(self.window.raised)),
                (false, true) => Some(self.window.quiet_button),
                (false, false) => None,
            };

            let text = &segment.text;
            fill.iter().for_each(|fill| canvas.fill_rounded(segment.area, radius, *fill));
            write_centered(dc, &text.text, text.area, self.font_of(text), colorref(self.window.text));
        }
    }

    fn paint_backdrop_tile(&self, canvas: &mut ChromeCanvas, tile: &Tile, miniature: Option<&Image>) {
        let radius = self.scale.exact_px(TILE_RADIUS);
        let reach = self.scale.px(CHOSEN_GAP) + self.scale.px(CHOSEN_RING);

        if !canvas.touches(tile.area.inflated(reach)) {
            return;
        }

        canvas.picture(&washed(tile.paint, tile.area), tile.area.origin(), radius);

        if tile.is_chosen {
            let ring = self.scale.px(CHOSEN_RING) as f32;
            canvas.outline_rounded(tile.area.inflated(reach), radius + reach as f32, Tint::opaque(ACCENT), ring);
        }

        match tile.miniature {
            Some(place) => self.paint_miniature(canvas, place, miniature),
            None => self.paint_own_mark(canvas, tile.area),
        }
    }

    fn paint_miniature(&self, canvas: &mut ChromeCanvas, place: Rect, miniature: Option<&Image>) {
        let radius = self.scale.exact_px(MINIATURE_RADIUS);
        let below = place.translated(Point { x: 0, y: self.scale.px(SHADOW_DROP) });

        for step in 1..=self.scale.px(MINIATURE_SHADOW_STEPS) {
            canvas.fill_rounded(below.inflated(step), radius + step as f32, MINIATURE_SHADOW);
        }

        if let Some(picture) = miniature {
            canvas.picture_within(picture, place.origin(), (place, radius));
        }
    }

    fn paint_own_mark(&self, canvas: &mut ChromeCanvas, area: Rect) {
        let plus = centered_square(area, self.scale.px(PLUS_ICON));
        canvas.fill_rainbow(area, self.scale.exact_px(RAINBOW));
        canvas.fill_circle(area, self.scale.exact_px(RAINBOW_DISC), Tint::opaque(self.window.column.panel));
        canvas.icon(icons::PLUS, plus, Tint::opaque(self.window.text));
    }

    fn paint_editor(&self, dc: HDC, canvas: &mut ChromeCanvas, editor: &EditorChrome) {
        let colors = &self.window.column;
        let (radius, hairline) = (self.scale.exact_px(BOX_RADIUS), self.scale.exact_px(HAIRLINE));

        if let Some(fade) = &editor.fade {
            self.paint_fade(canvas, fade);
        }

        self.paint_shades(canvas, &editor.shades, BOX_RADIUS);
        canvas.outline_rounded(editor.code.area.inflated(1), radius, colors.swatch_edge, hairline);
        self.paint_field(dc, canvas, &editor.code, (Tint::opaque(self.window.groove), self.window.text));
        self.paint_pick(canvas, editor.pick, colors);
    }

    fn paint_fade(&self, canvas: &mut ChromeCanvas, fade: &FadeChrome) {
        let along = Paint::Gradient { ends: fade.ends, turn: TO_THE_RIGHT };
        canvas.picture(&washed(along, fade.bar), fade.bar.origin(), self.scale.exact_px(BOX_RADIUS));

        for (end, (stop, color)) in fade.stops.into_iter().zip(fade.ends).enumerate() {
            self.paint_stop(canvas, (stop, color), end == fade.chosen);
        }

        let ink = self.paint_icon_button(canvas, fade.turn);
        let icon = centered_square(fade.turn.area, self.scale.px(BUTTON_ICON));
        let degrees = (fade.eighths - EIGHTHS_OF_THE_ARROW) * DEGREES_IN_AN_EIGHTH;
        canvas.icon_turned(icons::ARROW, icon, ink, degrees as f32);
    }

    fn paint_stop(&self, canvas: &mut ChromeCanvas, (stop, color): (Rect, Color), is_chosen: bool) {
        let diameter = stop.width() as f32;
        let [ring, line] = [[BLACK, PRIMARY], [WHITE, WHITE]].map(|pair| Tint::opaque(pair[usize::from(is_chosen)]));
        let reach = self.scale.exact_px([HAIRLINE, THUMB_LINE][usize::from(is_chosen)]);
        canvas.fill_circle(stop, diameter + 2.0 * reach, ring);
        canvas.fill_circle(stop, diameter, line);
        canvas.fill_circle(stop, diameter - 2.0 * self.scale.exact_px(MARK_LINE), Tint::opaque(color));
    }

    pub(super) fn paint_reset(&self, dc: HDC, canvas: &mut ChromeCanvas, reset: &ResetWord) {
        let ink = [self.window.link, self.window.text][usize::from(reset.is_hovered)];
        let area = reset.word.area;
        let foot = area.center().y + reset.word.text_height / 2 + self.scale.px(UNDERLINE_GAP);
        let line = Rect { top: foot, bottom: foot + self.scale.px(UNDERLINE), ..area };
        self.write(dc, &reset.word, ink);
        canvas.fill_rounded(line, 0.0, Tint::opaque(ink));
    }

    fn paint_icon_button(&self, canvas: &mut ChromeCanvas, button: IconButton) -> Tint {
        let colors = &self.window.column;
        let radius = self.scale.exact_px(BOX_RADIUS);
        let fill = [colors.key, colors.hover][usize::from(button.is_enabled && button.is_hovered)];
        canvas.fill_rounded(button.area, radius, Tint::opaque(fill));
        canvas.outline_rounded(button.area, radius, colors.swatch_edge, self.scale.exact_px(HAIRLINE));

        Tint::opaque([colors.disabled, self.window.text][usize::from(button.is_enabled)])
    }

    pub(super) fn dial_look(&self) -> DialLook {
        DialLook {
            name: self.window.text,
            value: self.window.column.name,
            track: self.window.dial,
            filled: PRIMARY,
            knob: WHITE,
        }
    }

    pub(super) fn paint_dial(&self, dc: HDC, canvas: &mut ChromeCanvas, dial: &DialChrome, look: DialLook) {
        let filled = Rect { right: dial.thumb.center().x, ..dial.track };

        self.write(dc, &dial.name, look.name);
        canvas.fill_rounded(dial.track, CIRCLE, Tint::opaque(look.track));
        canvas.fill_rounded(filled, CIRCLE, Tint::opaque(look.filled));
        canvas.fill_circle(dial.thumb, dial.thumb.width() as f32, Tint::opaque(look.knob));
        self.write(dc, &dial.value, look.value);
    }
}

fn washed(paint: Paint, area: Rect) -> Image {
    let wash = Wash::new(paint, area);
    let Size { width, height } = area.size();
    let places = (area.top..area.bottom).flat_map(|y| (area.left..area.right).map(move |x| Point { x, y }));

    Image {
        width,
        height,
        bgra_pixels: places.map(|at| wash.pixel(at)).collect(),
    }
}
