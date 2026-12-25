use super::{
    bar::Bar,
    bar_hover::Hovered,
    chrome::{ToolbarChrome, ToolbarItem},
    private_spots::{DataSearch, HIDING},
};
use crate::domain::{
    assembly::Seam,
    drawing_sizes::{nearest_preset, preset_of},
    geometry::{Rect, Scale},
    layers::Layers,
    shapes::{Backing, Color, Extra, Extras, PALETTE, Shape, Tool},
    styles::Style,
    toolbar::{BarLook, Button, LastChoices, Layout, Place, Subject, has_color},
    writing::Writing,
};

pub struct ToolbarView<'a> {
    pub bar: &'a Bar,
    pub scale: Scale,
    pub choices: LastChoices,
    pub tool: Option<Tool>,
    pub subject: Option<Subject>,
    pub style: Style,
    pub restyled: Option<&'a dyn Shape>,
    pub layers: &'a Layers,
    pub search: Option<DataSearch>,
    pub hovered: Option<Hovered>,
    pub shows_backdrops: bool,
    pub shows_joining: bool,
    pub seam: Seam,
    pub writing: Option<&'a Writing>,
}

impl ToolbarView<'_> {
    pub fn layout(&self, place: &Place) -> Layout {
        match self.subject.filter(|subject| subject.tool == HIDING).zip(self.search) {
            Some((subject, search)) => self.bar.layout_about_data(search, self.choices, subject, place),
            None => self.bar.layout(self.choices, self.subject, place),
        }
    }

    pub fn chrome(&self, place: &Place) -> ToolbarChrome {
        let layout = self.layout(place);
        let title = self.subject.zip(layout.title).map(|(subject, area)| self.bar.title(subject, area));

        ToolbarChrome {
            look: self.bar.look(),
            panel: layout.panel,
            title,
            items: layout.buttons.iter().map(|(button, area)| self.item(*button, *area)).collect(),
            dividers: layout.dividers,
        }
    }

    pub fn is_enabled(&self, button: Button) -> bool {
        match button {
            Button::Undo => self.layers.can_undo() || self.writing.is_some_and(Writing::can_undo),
            Button::Redo => self.writing.map_or(self.layers.can_redo(), Writing::can_redo),
            Button::Backdrop | Button::Join | Button::Tool(Tool::Strip) => self.bar.look() == BarLook::Column,
            Button::DefaultSeam => self.seam != Seam::default(),
            Button::FindData => self.search != Some(DataSearch::Reading),
            Button::Scroll | Button::Record => self.bar.offers(button) && self.layers.shapes().is_empty(),
            _ => true,
        }
    }

    pub fn own_color(&self) -> Color {
        [self.choices.own_color(), self.shown_color()][usize::from(self.is_active(Button::AnyColor))]
    }

    pub fn shown_backing(&self) -> Backing {
        self.restyled.and_then(Shape::editable_text).map_or(self.style.backing, |text| text.backing())
    }

    pub fn shown_extras(&self) -> Extras {
        self.restyled.and_then(Shape::extras).unwrap_or(self.style.extras)
    }

    fn item(&self, button: Button, area: Rect) -> ToolbarItem {
        ToolbarItem {
            button,
            area,
            is_active: self.is_active(button),
            is_enabled: self.is_enabled(button),
            is_hovered: self.hovered == Some((button, area)),
            color: self.item_color(button),
            text: match button {
                Button::FindData | Button::HideData => self.search.and_then(|search| self.bar.text_about_data(search)),
                _ => self.bar.text_on(button),
            },
        }
    }

    fn item_color(&self, button: Button) -> Option<Color> {
        let (tool, color) = match button {
            Button::Tool(tool) => (tool, self.choices.style_of(tool).color),
            Button::Size(_) => (self.subject?.tool, self.shown_color()),
            Button::AnyColor => return Some(self.own_color()),
            _ => return None,
        };

        has_color(tool).then_some(color)
    }

    pub fn is_active(&self, button: Button) -> bool {
        match button {
            Button::Tool(tool) => self.tool == Some(tool),
            Button::Variant(tool) => self.subject.map(|subject| subject.tool) == Some(tool),
            Button::Color(index) => PALETTE.get(index) == Some(&self.shown_color()),
            Button::AnyColor => !PALETTE.contains(&self.shown_color()),
            Button::Backdrop => self.shows_backdrops,
            Button::Join => self.shows_joining,
            Button::Seam(seam) => self.seam == seam,
            Button::Backing(backing) => self.shown_backing() == backing,
            Button::Extra(extra) => self.shown_extras().has(extra),
            Button::Round(is_round) => self.shown_extras().has(Extra::Round) == is_round,
            Button::Size(index) | Button::Zoom(index) => self.shown_size() == Some(index),
            _ => false,
        }
    }

    fn shown_color(&self) -> Color {
        self.restyled.and_then(Shape::color).unwrap_or(self.style.color)
    }

    fn shown_size(&self) -> Option<usize> {
        let own = self.restyled.and_then(|shape| preset_of(shape, self.scale));

        own.or_else(|| nearest_preset(self.subject?.tool, self.style.thickness))
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;
    use crate::{
        application::{chrome::ChromeText, ports::TextMeasure},
        domain::{
            geometry::{Point, Scale, Size},
            shapes::Badge,
            texts::PORTUGUESE,
        },
    };

    struct NoWidth;

    impl TextMeasure for NoWidth {
        fn measure(&self, _text: &str, height: i32) -> Size {
            Size { width: 0, height }
        }
    }

    fn view<'a>(bar: &'a Bar, restyled: Option<&'a dyn Shape>, layers: &'a Layers) -> ToolbarView<'a> {
        let choices = LastChoices::default();

        ToolbarView {
            bar,
            scale: Scale::from_dpi(96),
            choices,
            tool: None,
            subject: None,
            style: choices.style_of(Tool::Badge),
            restyled,
            layers,
            search: None,
            hovered: None,
            shows_backdrops: false,
            shows_joining: false,
            seam: Seam::Bare,
            writing: None,
        }
    }

    #[test]
    fn the_picked_shape_shows_its_own_color_and_undo_waits_for_a_drawing() {
        let bar = Bar::new(Scale::from_dpi(96), &ChromeText { measure: Rc::new(NoWidth), texts: &PORTUGUESE });
        let badge = Badge::new(Point::default(), 1, PALETTE[4], 20);
        let picked: &dyn Shape = &badge;
        let (empty, drawn) = (Layers::default(), Layers::starting_with(vec![Rc::new(badge.clone())], None, None));

        assert!(view(&bar, Some(picked), &drawn).is_active(Button::Color(4)));
        assert!(!view(&bar, None, &drawn).is_active(Button::Color(4)));
        assert!(!view(&bar, None, &empty).is_enabled(Button::Undo));
        assert!(view(&bar, None, &empty).is_enabled(Button::Scroll));
        assert!(!view(&bar, None, &drawn).is_enabled(Button::Scroll));
    }
}
