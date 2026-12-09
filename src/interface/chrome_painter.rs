use std::rc::Rc;

use windows::Win32::{
    Foundation::COLORREF,
    Graphics::Gdi::{
        DC_BRUSH, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DrawFocusRect, FrameRect, GetStockObject, HBRUSH,
        HDC, HFONT, RestoreDC, SaveDC, SetBkMode, SetDCBrushColor, SetTextColor, SetViewportOrgEx, TRANSPARENT,
    },
};

use crate::{
    application::chrome::{Chrome, Label, ToolbarItem},
    domain::{
        geometry::{Point, Rect, Scale},
        shapes::{Color, PALETTE, Stroke, Tool},
        toolbar::Button,
    },
    infrastructure::{
        chrome_canvas::{CIRCLE, ChromeCanvas, Tint},
        fonts::Fonts,
        frame::Frame,
        gdi::{colorref, draw_text, win_rect, with_selected},
        icons::{self, Icon},
    },
};

const ACCENT: Color = Color { red: 0x3B, green: 0x82, blue: 0xF6 };
const PANEL: Color = Color { red: 0x1F, green: 0x1F, blue: 0x1F };
const LIGHT: Color = Color { red: 0xFF, green: 0xFF, blue: 0xFF };
const DISABLED: Color = Color { red: 0x6B, green: 0x6B, blue: 0x6B };
const EDGE: Tint = Tint { color: LIGHT, opacity: 0x1F };
const DIVIDER: Tint = Tint { color: LIGHT, opacity: 0x24 };
const HOVER: Tint = Tint { color: LIGHT, opacity: 0x24 };
const HOVERED_OUTLINE: Tint = Tint { color: ACCENT, opacity: 0x99 };
const SWATCH_EDGE: Tint = Tint { color: LIGHT, opacity: 0x4D };
const PANEL_RADIUS: f32 = 10.0;
const BUTTON_RADIUS: f32 = 6.0;
const LABEL_RADIUS: f32 = 6.0;
const HAIRLINE: f32 = 1.0;
const RING_WIDTH: f32 = 1.5;
const HANDLE_EDGE: f32 = 1.5;
const OUTLINE_RADIUS: f32 = 4.0;
const PICKED_OUTLINE_WIDTH: f32 = 2.0;
const HOVERED_OUTLINE_WIDTH: f32 = 1.0;
const ICON_SIZE: i32 = 18;
const SWATCH_SIZE: i32 = 14;
const RING_SIZE: i32 = 20;
const DIVIDER_INSET: i32 = 6;
const DIVIDER_WIDTH: i32 = 1;

pub struct ChromePainter {
    fonts: Rc<Fonts>,
    scale: Scale,
}

impl ChromePainter {
    pub fn new(fonts: Rc<Fonts>, scale: Scale) -> ChromePainter {
        ChromePainter { fonts, scale }
    }

    pub fn paint(&self, scene: &mut Frame, origin: Point, chrome: &Chrome) {
        let dc = scene.dc();
        let saved = unsafe { SaveDC(dc) };

        unsafe {
            let _ = SetViewportOrgEx(dc, -origin.x, -origin.y, None);
            SetBkMode(dc, TRANSPARENT);
        }

        self.paint_parts(dc, &mut ChromeCanvas::new(scene, origin), chrome);
        let _ = unsafe { RestoreDC(dc, saved) };
    }

    fn paint_parts(&self, dc: HDC, canvas: &mut ChromeCanvas, chrome: &Chrome) {
        self.paint_outlines(canvas, chrome);
        outline(dc, chrome.border, colorref(ACCENT));

        for handle in &chrome.handles {
            self.paint_handle(canvas, *handle);
        }

        self.paint_label(dc, canvas, &chrome.label);
        self.paint_toolbar(canvas, chrome);

        if let Some(tip) = &chrome.tip {
            self.paint_label(dc, canvas, tip);
        }

        if let Some(area) = chrome.editing_box {
            let _ = unsafe { DrawFocusRect(dc, &win_rect(area)) };
        }
    }

    fn paint_outlines(&self, canvas: &mut ChromeCanvas, chrome: &Chrome) {
        let radius = self.scale.exact_px(OUTLINE_RADIUS);

        if let Some(area) = chrome.hovered_outline {
            canvas.outline_rounded(area, radius, HOVERED_OUTLINE, self.scale.exact_px(HOVERED_OUTLINE_WIDTH));
        }

        if let Some(area) = chrome.picked_outline {
            canvas.outline_rounded(area, radius, Tint::opaque(ACCENT), self.scale.exact_px(PICKED_OUTLINE_WIDTH));
        }

        for handle in &chrome.picked_handles {
            self.paint_handle(canvas, *handle);
        }
    }

    fn paint_handle(&self, canvas: &mut ChromeCanvas, handle: Rect) {
        canvas.fill_rounded(handle, CIRCLE, Tint::opaque(LIGHT));
        canvas.outline_rounded(handle, CIRCLE, Tint::opaque(ACCENT), self.scale.exact_px(HANDLE_EDGE));
    }

    fn paint_label(&self, dc: HDC, canvas: &mut ChromeCanvas, label: &Label) {
        let radius = self.scale.exact_px(LABEL_RADIUS);
        canvas.fill_rounded(label.area, radius, Tint::opaque(PANEL));
        canvas.outline_rounded(label.area, radius, EDGE, self.scale.exact_px(HAIRLINE));
        write_centered(dc, &label.text, label.area, self.fonts.font(label.text_height), colorref(LIGHT));
    }

    fn paint_toolbar(&self, canvas: &mut ChromeCanvas, chrome: &Chrome) {
        if let Some(panel) = chrome.toolbar_panel {
            let radius = self.scale.exact_px(PANEL_RADIUS);
            canvas.fill_rounded(panel, radius, Tint::opaque(PANEL));
            canvas.outline_rounded(panel, radius, EDGE, self.scale.exact_px(HAIRLINE));
        }

        for divider in self.dividers(&chrome.toolbar) {
            canvas.fill_rounded(divider, 0.0, DIVIDER);
        }

        for item in &chrome.toolbar {
            self.paint_item(canvas, item);
        }
    }

    fn dividers(&self, items: &[ToolbarItem]) -> Vec<Rect> {
        let pairs = items.windows(2).map(|pair| (pair[0].area, pair[1].area));

        pairs.filter(|(left, right)| left.right < right.left).map(|(left, right)| self.divider(left, right)).collect()
    }

    fn divider(&self, left: Rect, right: Rect) -> Rect {
        let width = self.scale.px(DIVIDER_WIDTH).max(DIVIDER_WIDTH);
        let inset = self.scale.px(DIVIDER_INSET);
        let x = (left.right + right.left - width) / 2;

        Rect {
            left: x,
            top: left.top + inset,
            right: x + width,
            bottom: left.bottom - inset,
        }
    }

    fn paint_item(&self, canvas: &mut ChromeCanvas, item: &ToolbarItem) {
        if item.is_hovered && item.is_enabled && !item.is_active {
            canvas.fill_rounded(item.area, self.scale.exact_px(BUTTON_RADIUS), HOVER);
        }

        match icon(item.button) {
            Some(icon) => self.paint_button(canvas, item, icon),
            None => self.paint_swatch(canvas, item),
        }
    }

    fn paint_button(&self, canvas: &mut ChromeCanvas, item: &ToolbarItem, icon: Icon) {
        if item.is_active {
            canvas.fill_rounded(item.area, self.scale.exact_px(BUTTON_RADIUS), Tint::opaque(ACCENT));
        }

        let color = if item.is_enabled { LIGHT } else { DISABLED };
        canvas.icon(icon, centered_square(item.area, self.scale.px(ICON_SIZE)), Tint::opaque(color));
    }

    fn paint_swatch(&self, canvas: &mut ChromeCanvas, item: &ToolbarItem) {
        let Button::Color(index) = item.button else {
            return;
        };

        let Some(color) = PALETTE.get(index) else {
            return;
        };

        let swatch = centered_square(item.area, self.scale.px(SWATCH_SIZE));
        canvas.fill_rounded(swatch, CIRCLE, Tint::opaque(*color));
        canvas.outline_rounded(swatch, CIRCLE, SWATCH_EDGE, self.scale.exact_px(HAIRLINE));

        if item.is_active {
            let ring = centered_square(item.area, self.scale.px(RING_SIZE));
            canvas.outline_rounded(ring, CIRCLE, Tint::opaque(LIGHT), self.scale.exact_px(RING_WIDTH));
        }
    }
}

fn icon(button: Button) -> Option<Icon> {
    match button {
        Button::Tool(Tool::Stroke(Stroke::Pen)) => Some(icons::PEN),
        Button::Tool(Tool::Stroke(Stroke::Line)) => Some(icons::LINE),
        Button::Tool(Tool::Stroke(Stroke::Arrow)) => Some(icons::ARROW),
        Button::Tool(Tool::Stroke(Stroke::Rectangle)) => Some(icons::RECTANGLE),
        Button::Tool(Tool::Stroke(Stroke::Marker)) => Some(icons::MARKER),
        Button::Tool(Tool::Stroke(Stroke::Pixelate)) => Some(icons::PIXELATE),
        Button::Tool(Tool::Text) => Some(icons::TEXT),
        Button::Color(_) => None,
        Button::Undo => Some(icons::UNDO),
        Button::Redo => Some(icons::REDO),
        Button::Copy => Some(icons::COPY),
        Button::Save => Some(icons::SAVE),
        Button::Close => Some(icons::CLOSE),
    }
}

fn centered_square(area: Rect, side: i32) -> Rect {
    let left = area.left + (area.width() - side) / 2;
    let top = area.top + (area.height() - side) / 2;

    Rect { left, top, right: left + side, bottom: top + side }
}

fn outline(dc: HDC, area: Rect, color: COLORREF) {
    unsafe {
        SetDCBrushColor(dc, color);
        FrameRect(dc, &win_rect(area), HBRUSH(GetStockObject(DC_BRUSH).0));
    }
}

fn write_centered(dc: HDC, text: &str, area: Rect, font: HFONT, color: COLORREF) {
    let mut bounds = win_rect(area);
    let format = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
    unsafe { SetTextColor(dc, color) };
    with_selected(dc, font.into(), || draw_text(dc, text, &mut bounds, format));
}

#[cfg(test)]
mod tests {
    use windows::Win32::{Foundation::POINT, Graphics::Gdi::GetViewportOrgEx};

    use super::*;
    use crate::{domain::geometry::Size, infrastructure::fonts::TEXT_FACE};

    #[test]
    fn painting_leaves_the_scene_origin_where_it_was() {
        let mut scene = Frame::blank(Size { width: 10, height: 10 }).unwrap();
        let fonts = Rc::new(Fonts::new(TEXT_FACE).unwrap());
        let painter = ChromePainter::new(fonts, Scale::from_dpi(96));
        let area = Rect { left: 50, top: 60, right: 60, bottom: 70 };
        let label = Label { text: "10 × 10".into(), area, text_height: 12 };

        let chrome = Chrome {
            border: area,
            handles: Vec::new(),
            label,
            toolbar_panel: Some(area),
            toolbar: Vec::new(),
            tip: None,
            picked_outline: None,
            picked_handles: Vec::new(),
            hovered_outline: None,
            editing_box: None,
        };

        let mut origin = POINT { x: 1, y: 1 };
        painter.paint(&mut scene, area.origin(), &chrome);
        let _ = unsafe { GetViewportOrgEx(scene.dc(), &mut origin) };

        assert_eq!((origin.x, origin.y), (0, 0));
    }

    #[test]
    fn a_swatch_is_a_centered_square_inside_its_button() {
        let button = Rect { left: 0, top: 0, right: 20, bottom: 30 };

        assert_eq!(centered_square(button, 12), Rect { left: 4, top: 9, right: 16, bottom: 21 });
    }
}
