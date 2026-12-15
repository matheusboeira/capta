use std::rc::Rc;

use super::ports::TextMeasure;
use crate::domain::{
    geometry::{Point, Rect},
    shapes::Color,
    texts::Texts,
    toolbar::Button,
};

pub struct ChromeText {
    pub measure: Rc<dyn TextMeasure>,
    pub texts: &'static Texts,
}

pub struct Chrome {
    pub outlined: Option<Rect>,
    pub grips: Option<Rect>,
    pub label: Option<Label>,
    pub toolbar_panel: Option<Rect>,
    pub toolbar: Vec<ToolbarItem>,
    pub size_preview: SizePreview,
    pub style: StylePreview,
    pub menu: Option<MenuChrome>,
    pub tip: Option<Label>,
    pub picked_outline: Option<Rect>,
    pub picked_handles: Vec<Rect>,
    pub hovered_outline: Option<Rect>,
    pub editing_box: Option<Rect>,
    pub window_outline: Option<Rect>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Loupe {
    pub panel: Rect,
    pub view: Rect,
    pub source: Rect,
    pub pixel: Point,
    pub picked_cell: Rect,
    pub lines: [Rect; 2],
    pub position: String,
    pub text_height: i32,
}

#[derive(Debug, PartialEq)]
pub struct Label {
    pub text: String,
    pub area: Rect,
    pub text_height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizePreview {
    Dots(Color),
    Letters,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StylePreview {
    pub color: Color,
    pub size: usize,
}

pub struct MenuChrome {
    pub panel: Rect,
    pub items: Vec<ToolbarItem>,
    pub labels: Vec<String>,
    pub text_height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToolbarItem {
    pub button: Button,
    pub area: Rect,
    pub is_active: bool,
    pub is_enabled: bool,
    pub is_hovered: bool,
    pub is_primary: bool,
}
