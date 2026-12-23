use super::{
    geometry::Scale,
    shapes::{FULL_OPACITY, Font, Ink, Shape, Sizes, Thickening, Tool},
    styles::{MAXIMUM_THICKNESS, MINIMUM_THICKNESS, Style},
};

const SIZE_PRESETS: [i32; 3] = [2, 4, 8];
const THICKNESS_STEP: i32 = 1;
const STEPS_PAST_ANY_SIZE: i32 = 1 << 20;
const STROKE_GROWTH: Growth = Growth { base: 0, per_thickness: 1 };
const TEXT_GROWTH: Growth = Growth { base: 10, per_thickness: 3 };
const BADGE_GROWTH: Growth = Growth { base: 14, per_thickness: 3 };

#[derive(Clone, Copy)]
struct Growth {
    base: i32,
    per_thickness: i32,
}

impl Growth {
    fn size(self, thickness: i32) -> i32 {
        self.base + thickness * self.per_thickness
    }

    fn sizes(self, scale: Scale) -> Sizes {
        let size = |thickness| scale.px(self.size(thickness));

        Sizes {
            step: scale.px(THICKNESS_STEP * self.per_thickness),
            least: size(MINIMUM_THICKNESS),
            most: size(MAXIMUM_THICKNESS),
        }
    }

    fn only(self, thickness: i32, scale: Scale) -> Sizes {
        let size = scale.px(self.size(thickness));

        Sizes { step: THICKNESS_STEP, least: size, most: size }
    }
}

pub fn ink(style: Style, scale: Scale) -> Ink {
    Ink {
        color: style.color,
        width: scale.px(style.thickness).max(MINIMUM_THICKNESS),
        opacity: FULL_OPACITY,
    }
}

pub fn font(style: Style, scale: Scale) -> Font {
    Font {
        color: style.color,
        height: scale.px(TEXT_GROWTH.size(style.thickness)),
    }
}

pub fn badge_diameter(style: Style, scale: Scale) -> i32 {
    scale.px(BADGE_GROWTH.size(style.thickness))
}

pub fn thickening(steps: i32, scale: Scale) -> Thickening {
    Thickening {
        steps,
        stroke: STROKE_GROWTH.sizes(scale),
        text: TEXT_GROWTH.sizes(scale),
        badge: BADGE_GROWTH.sizes(scale),
    }
}

pub fn exactly(thickness: i32, scale: Scale) -> [Thickening; 2] {
    [STEPS_PAST_ANY_SIZE, -STEPS_PAST_ANY_SIZE].map(|steps| Thickening {
        steps,
        stroke: STROKE_GROWTH.only(thickness, scale),
        text: TEXT_GROWTH.only(thickness, scale),
        badge: BADGE_GROWTH.only(thickness, scale),
    })
}

pub fn wheeled_thickness(thickness: i32, steps: i32) -> i32 {
    (thickness + steps * THICKNESS_STEP).clamp(MINIMUM_THICKNESS, MAXIMUM_THICKNESS)
}

pub fn preset_thickness(index: usize) -> Option<i32> {
    SIZE_PRESETS.get(index).copied()
}

pub fn nearest_preset(thickness: i32) -> Option<usize> {
    nearest(SIZE_PRESETS, thickness)
}

pub fn preset_of(shape: &dyn Shape, scale: Scale) -> Option<usize> {
    let growth = growth_of(shape.tool());

    nearest(SIZE_PRESETS.map(|preset| scale.px(growth.size(preset))), shape.thickness()?)
}

fn growth_of(tool: Tool) -> Growth {
    match tool {
        Tool::Text => TEXT_GROWTH,
        Tool::Badge => BADGE_GROWTH,
        Tool::Stroke(_) | Tool::Measure | Tool::Select => STROKE_GROWTH,
    }
}

fn nearest(sizes: [i32; 3], wanted: i32) -> Option<usize> {
    let distances = sizes.iter().map(|size| (size - wanted).abs());

    distances.enumerate().min_by_key(|(_, distance)| *distance).map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        geometry::{Point, Size},
        shapes::{Backing, Badge, Extras, PALETTE, Stroke, Text},
    };

    const STYLE: Style = Style {
        color: PALETTE[0],
        thickness: 4,
        backing: Backing::Bare,
        extras: Extras::NONE,
    };

    #[test]
    fn a_style_grows_its_ink_text_and_badge_with_the_screen_zoom() {
        let (plain, doubled) = (Scale::from_dpi(96), Scale::from_dpi(192));

        assert_eq!([ink(STYLE, plain).width, ink(STYLE, doubled).width], [4, 8]);
        assert_eq!([font(STYLE, plain).height, font(STYLE, doubled).height], [22, 44]);
        assert_eq!([badge_diameter(STYLE, plain), badge_diameter(STYLE, doubled)], [26, 52]);
    }

    #[test]
    fn the_wheel_stays_within_the_thinnest_and_thickest_and_lands_on_the_nearest_preset() {
        assert_eq!(wheeled_thickness(MAXIMUM_THICKNESS, 3), MAXIMUM_THICKNESS);
        assert_eq!(wheeled_thickness(MINIMUM_THICKNESS, -3), MINIMUM_THICKNESS);
        assert_eq!([3, 7, 20].map(nearest_preset), [Some(0), Some(2), Some(2)]);
        assert_eq!(preset_thickness(3), None);
    }

    fn drawn_at(preset: usize, scale: Scale) -> Vec<Box<dyn Shape>> {
        let style = Style { thickness: SIZE_PRESETS[preset], ..STYLE };
        let strokes = [
            Stroke::Pen,
            Stroke::Line,
            Stroke::Arrow,
            Stroke::Rectangle,
            Stroke::Ellipse,
            Stroke::Marker,
            Stroke::Pixelate,
            Stroke::Blur,
        ];
        let mut shapes: Vec<Box<dyn Shape>> =
            strokes.map(|stroke| stroke.start(Point::default(), ink(style, scale))).into();
        shapes.push(Box::new(Text::new(Point::default(), font(style, scale))));
        shapes.push(Box::new(Badge::new(Point::default(), 1, style.color, badge_diameter(style, scale))));

        shapes
    }

    #[test]
    fn every_shape_tells_its_preset_and_takes_the_exact_size_of_another_at_any_zoom() {
        let measure = |_: &str, height: i32| Size { width: height, height };

        for scale in [96, 120, 144, 168, 192, 240].map(Scale::from_dpi) {
            for (from, to) in [(0, 1), (0, 2), (1, 0), (1, 2), (2, 0), (2, 1)] {
                for (shape, wanted) in drawn_at(from, scale).iter().zip(drawn_at(to, scale)) {
                    let [up, down] = exactly(SIZE_PRESETS[to], scale);
                    let resized = shape.thickened(up, &measure).thickened(down, &measure);

                    assert_eq!(preset_of(shape.as_ref(), scale), Some(from), "{:?} {scale:?}", shape.tool());
                    assert_eq!(resized.thickness(), wanted.thickness(), "{:?} {scale:?}", shape.tool());
                }
            }
        }
    }
}
