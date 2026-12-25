use std::rc::Rc;

use super::{
    code_chip::CodeChip,
    color_panel::ColorChrome,
    cutting::CutChrome,
    ports::TextMeasure,
    size_form::{FormChrome, SizeBadge},
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    shapes::Color,
    texts::Texts,
    toolbar::{BarLook, Button},
};

pub const LABEL_TEXT_HEIGHT: i32 = 12;
pub const TIP_GAP: i32 = 6;

const LABEL_PADDING: Size = Size { width: 7, height: 4 };
const EDITOR_TIP_PADDING: Size = Size { width: 12, height: 7 };
const EDITOR_TIP_TEXT: f32 = 12.5;

pub struct ChromeText {
    pub measure: Rc<dyn TextMeasure>,
    pub texts: &'static Texts,
}

pub struct Chrome {
    pub look: BarLook,
    pub outlined: Option<Rect>,
    pub grips: Option<Rect>,
    pub label: Option<Label>,
    pub size_badge: Option<SizeBadge>,
    pub size_form: Option<FormChrome>,
    pub toolbar: Option<ToolbarChrome>,
    pub color_panel: Option<ColorChrome>,
    pub tip: Option<Label>,
    pub picked_outline: Option<Rect>,
    pub picked_handles: Vec<Rect>,
    pub pull_handle: Option<Rect>,
    pub hovered_outline: Option<Rect>,
    pub typing: Option<TypingChrome>,
    pub window_outline: Option<Rect>,
    pub measured_outline: Option<Rect>,
    pub found_outlines: Vec<Rect>,
    pub code_chip: Option<CodeChip>,
    pub gathered_frame: Option<Rect>,
    pub gathered_outlines: Vec<Rect>,
    pub marquee: Option<Rect>,
    pub guide: Option<Guide>,
    pub cut: Option<CutChrome>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TypingChrome {
    pub frame: Rect,
    pub grip: Rect,
    pub caret: Option<Rect>,
    pub ink: Color,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Guide {
    pub from: Point,
    pub to: Point,
    pub label: Label,
}

impl Guide {
    pub fn areas(&self, reach: i32) -> [Rect; 2] {
        [Rect::spanning(self.from, self.to).inflated(reach), self.label.area]
    }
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

#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub text: String,
    pub area: Rect,
    pub text_height: i32,
}

impl Label {
    pub fn translated(self, by: Point) -> Label {
        Label { area: self.area.translated(by), ..self }
    }

    pub fn starting_at(self, left: i32, beside: Rect) -> Label {
        let size = self.area.size();
        let top = beside.top + (beside.height() - size.height) / 2;

        Label { area: Rect::sized(Point { x: left, y: top }, size), ..self }
    }
}

pub fn label_size(text: &str, measure: &dyn TextMeasure, scale: Scale) -> Size {
    let measured = measure.measure(text, scale.px(LABEL_TEXT_HEIGHT));

    Size {
        width: measured.width + 2 * scale.px(LABEL_PADDING.width),
        height: measured.height + 2 * scale.px(LABEL_PADDING.height),
    }
}

pub fn editor_tip(text: String, measure: &dyn TextMeasure, scale: Scale) -> Label {
    let text_height = scale.nearest_px(EDITOR_TIP_TEXT);
    let measured = measure.measure(&text, text_height);

    let size = Size {
        width: measured.width + 2 * scale.px(EDITOR_TIP_PADDING.width),
        height: measured.height + 2 * scale.px(EDITOR_TIP_PADDING.height),
    };

    Label { text, area: Rect::sized(Point::default(), size), text_height }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolbarChrome {
    pub look: BarLook,
    pub panel: Rect,
    pub title: Option<OptionsTitle>,
    pub items: Vec<ToolbarItem>,
    pub dividers: Vec<Rect>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OptionsTitle {
    pub name: Label,
    pub key: Option<Label>,
}

impl ToolbarChrome {
    pub fn translated(&self, by: Point) -> ToolbarChrome {
        let moved = |item: &ToolbarItem| ToolbarItem { area: item.area.translated(by), ..item.clone() };

        ToolbarChrome {
            look: self.look,
            panel: self.panel.translated(by),
            title: self.title.as_ref().map(|title| title.translated(by)),
            items: self.items.iter().map(moved).collect(),
            dividers: self.dividers.iter().map(|divider| divider.translated(by)).collect(),
        }
    }
}

impl OptionsTitle {
    fn translated(&self, by: Point) -> OptionsTitle {
        let moved = |label: &Label| Label { area: label.area.translated(by), ..label.clone() };

        OptionsTitle { name: moved(&self.name), key: self.key.as_ref().map(moved) }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolbarItem {
    pub button: Button,
    pub area: Rect,
    pub is_active: bool,
    pub is_enabled: bool,
    pub is_hovered: bool,
    pub color: Option<Color>,
    pub text: Option<ItemText>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ItemText {
    pub words: String,
    pub height: i32,
}
