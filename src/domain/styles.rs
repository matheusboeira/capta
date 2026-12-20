use super::shapes::{Backing, Color, PALETTE, Stroke, Tool};

pub const MINIMUM_THICKNESS: i32 = 1;
pub const MAXIMUM_THICKNESS: i32 = 20;
pub const BACKINGS: [Backing; 2] = [Backing::Bare, Backing::Plate];

const FIRST_STYLE: Style = Style { color: PALETTE[0], thickness: 4, backing: Backing::Bare };
const FIRST_MARKER_STYLE: Style = Style { color: PALETTE[1], ..FIRST_STYLE };

pub const TOOL_ORDER: [Tool; 11] = [
    Tool::Stroke(Stroke::Pen),
    Tool::Stroke(Stroke::Line),
    Tool::Stroke(Stroke::Arrow),
    Tool::Stroke(Stroke::Rectangle),
    Tool::Stroke(Stroke::Ellipse),
    Tool::Stroke(Stroke::Marker),
    Tool::Stroke(Stroke::Pixelate),
    Tool::Stroke(Stroke::Spotlight),
    Tool::Text,
    Tool::Badge,
    Tool::Stroke(Stroke::Blur),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub color: Color,
    pub thickness: i32,
    pub backing: Backing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StyleChange {
    pub color: Option<Color>,
    pub thickness: Option<i32>,
    pub backing: Option<Backing>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolStyles([Style; TOOL_ORDER.len()]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StyleNumbers {
    pub color: usize,
    pub thickness: i32,
    pub backing: usize,
}

impl Style {
    pub fn changed(self, by: StyleChange) -> Style {
        Style {
            color: by.color.unwrap_or(self.color),
            thickness: by.thickness.unwrap_or(self.thickness),
            backing: by.backing.unwrap_or(self.backing),
        }
    }
}

impl Default for ToolStyles {
    fn default() -> ToolStyles {
        ToolStyles([FIRST_STYLE; TOOL_ORDER.len()]).with(Tool::Stroke(Stroke::Marker), FIRST_MARKER_STYLE)
    }
}

impl ToolStyles {
    pub fn from_numbers(numbers: &[StyleNumbers]) -> ToolStyles {
        let first = ToolStyles::default().0;

        let kept = |position: usize| {
            let numbers = numbers.get(position)?;

            Some(Style {
                color: *PALETTE.get(numbers.color)?,
                thickness: numbers.thickness.clamp(MINIMUM_THICKNESS, MAXIMUM_THICKNESS),
                backing: BACKINGS.get(numbers.backing).copied().unwrap_or_default(),
            })
        };

        ToolStyles(std::array::from_fn(|position| kept(position).unwrap_or(first[position])))
    }

    pub fn numbers(self) -> [StyleNumbers; TOOL_ORDER.len()] {
        let swatch = |color: Color| PALETTE.iter().position(|swatch| *swatch == color).unwrap_or_default();

        self.0.map(|style| StyleNumbers {
            color: swatch(style.color),
            thickness: style.thickness,
            backing: style.backing as usize,
        })
    }

    pub fn of(self, tool: Tool) -> Style {
        self.0[position_of(tool)]
    }

    pub fn with(mut self, tool: Tool, style: Style) -> ToolStyles {
        self.0[position_of(tool)] = style;

        self
    }
}

fn position_of(tool: Tool) -> usize {
    TOOL_ORDER.iter().position(|ordered| *ordered == tool).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ARROW: Tool = Tool::Stroke(Stroke::Arrow);
    const MARKER: Tool = Tool::Stroke(Stroke::Marker);

    fn numbers(color: usize, thickness: i32) -> StyleNumbers {
        StyleNumbers { color, thickness, backing: 9 }
    }

    #[test]
    fn the_marker_starts_yellow_and_every_other_tool_red() {
        let styles = ToolStyles::default();
        let others = TOOL_ORDER.into_iter().filter(|tool| *tool != MARKER);

        assert_eq!(styles.of(MARKER).color, PALETTE[1]);
        assert!(others.into_iter().all(|tool| styles.of(tool) == FIRST_STYLE));
    }

    #[test]
    fn a_style_changes_only_its_own_tool() {
        let thick_blue = Style { color: PALETTE[3], thickness: 8, ..FIRST_STYLE };
        let styles = ToolStyles::default().with(ARROW, thick_blue);

        assert_eq!(styles.of(ARROW), thick_blue);
        assert_eq!(styles.of(MARKER), ToolStyles::default().of(MARKER));
    }

    #[test]
    fn styles_survive_being_written_as_numbers() {
        let plated = Style { backing: Backing::Plate, ..FIRST_STYLE };
        let styles = ToolStyles::default()
            .with(ARROW, Style { color: PALETTE[5], thickness: 13, ..FIRST_STYLE })
            .with(Tool::Text, plated);

        assert_eq!(ToolStyles::from_numbers(&styles.numbers()), styles);
    }

    #[test]
    fn numbers_out_of_range_or_missing_fall_back_to_usable_styles() {
        let styles = ToolStyles::from_numbers(&[numbers(99, 8), numbers(2, 500), numbers(2, -3)]);

        assert_eq!(styles.of(Tool::Stroke(Stroke::Pen)), FIRST_STYLE);
        assert_eq!(
            styles.of(Tool::Stroke(Stroke::Line)),
            Style {
                color: PALETTE[2],
                thickness: MAXIMUM_THICKNESS,
                ..FIRST_STYLE
            }
        );
        assert_eq!(styles.of(ARROW).thickness, MINIMUM_THICKNESS);
        assert_eq!(styles.of(MARKER), FIRST_MARKER_STYLE);
    }
}
