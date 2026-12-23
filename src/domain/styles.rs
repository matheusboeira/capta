use super::shapes::{Backing, Color, Extras, PALETTE, Stroke, Tool};

pub const MINIMUM_THICKNESS: i32 = 1;
pub const MAXIMUM_THICKNESS: i32 = 20;
pub const FIRST_OWN_COLOR: Color = Color { red: 0x00, green: 0xA6, blue: 0x95 };
pub const BACKINGS: [Backing; 3] = [Backing::Bare, Backing::Plate, Backing::Outline];

const OWN_COLOR_MARK: u32 = 0x100_0000;
const FIRST_STYLE: Style = Style {
    color: PALETTE[0],
    thickness: 4,
    backing: Backing::Bare,
    extras: Extras::NONE,
};
const FIRST_MARKER_STYLE: Style = Style { color: PALETTE[1], ..FIRST_STYLE };
const FIRST_LENS_STYLE: Style = Style { thickness: 3, ..FIRST_STYLE };

pub const TOOL_ORDER: [Tool; 12] = [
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
    Tool::Stroke(Stroke::Magnifier),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub color: Color,
    pub thickness: i32,
    pub backing: Backing,
    pub extras: Extras,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StyleChange {
    pub color: Option<Color>,
    pub thickness: Option<i32>,
    pub backing: Option<Backing>,
    pub extras: Option<Extras>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolStyles([Style; TOOL_ORDER.len()]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StyleNumbers {
    pub color: u32,
    pub thickness: i32,
    pub backing: usize,
    pub extras: u8,
}

impl Style {
    pub fn changed(self, by: StyleChange) -> Style {
        Style {
            color: by.color.unwrap_or(self.color),
            thickness: by.thickness.unwrap_or(self.thickness),
            backing: by.backing.unwrap_or(self.backing),
            extras: by.extras.unwrap_or(self.extras),
        }
    }
}

impl Default for ToolStyles {
    fn default() -> ToolStyles {
        ToolStyles([FIRST_STYLE; TOOL_ORDER.len()])
            .with(Tool::Stroke(Stroke::Marker), FIRST_MARKER_STYLE)
            .with(Tool::Stroke(Stroke::Magnifier), FIRST_LENS_STYLE)
    }
}

impl ToolStyles {
    pub fn from_numbers(numbers: &[StyleNumbers]) -> ToolStyles {
        let first = ToolStyles::default().0;

        let kept = |position: usize| {
            let numbers = numbers.get(position)?;

            Some(Style {
                color: color_numbered(numbers.color)?,
                thickness: numbers.thickness.clamp(MINIMUM_THICKNESS, MAXIMUM_THICKNESS),
                backing: BACKINGS.get(numbers.backing).copied().unwrap_or_default(),
                extras: Extras::from_bits(numbers.extras),
            })
        };

        ToolStyles(std::array::from_fn(|position| kept(position).unwrap_or(first[position])))
    }

    pub fn numbers(self) -> [StyleNumbers; TOOL_ORDER.len()] {
        self.0.map(|style| StyleNumbers {
            color: number_of(style.color),
            thickness: style.thickness,
            backing: style.backing as usize,
            extras: style.extras.bits(),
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

fn number_of(color: Color) -> u32 {
    let swatch = PALETTE.iter().position(|swatch| *swatch == color);

    swatch.map_or(OWN_COLOR_MARK | color.number(), |index| index as u32)
}

fn color_numbered(number: u32) -> Option<Color> {
    let is_own = number & OWN_COLOR_MARK != 0;

    if is_own { Some(Color::from_bgra(number)) } else { PALETTE.get(number as usize).copied() }
}

fn position_of(tool: Tool) -> usize {
    TOOL_ORDER.iter().position(|ordered| *ordered == tool).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::Extra;

    const ARROW: Tool = Tool::Stroke(Stroke::Arrow);
    const MARKER: Tool = Tool::Stroke(Stroke::Marker);

    fn numbers(color: u32, thickness: i32) -> StyleNumbers {
        StyleNumbers { color, thickness, backing: 9, extras: 0 }
    }

    #[test]
    fn the_marker_starts_yellow_and_every_other_tool_red() {
        let styles = ToolStyles::default();
        let others = TOOL_ORDER.into_iter().filter(|tool| *tool != MARKER);

        assert_eq!(styles.of(MARKER).color, PALETTE[1]);
        assert!(others.into_iter().all(|tool| styles.of(tool).color == PALETTE[0]));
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
        let two_heads = Extras::NONE.toggled(Extra::TwoHeads);
        let styles = ToolStyles::default()
            .with(
                ARROW,
                Style {
                    color: PALETTE[5],
                    thickness: 13,
                    extras: two_heads,
                    ..FIRST_STYLE
                },
            )
            .with(Tool::Text, plated)
            .with(MARKER, Style { color: Color::from_bgra(0x1A_73E8), ..FIRST_STYLE });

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
