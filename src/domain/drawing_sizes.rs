use super::{
    geometry::Scale,
    shapes::{FULL_OPACITY, Font, Ink, Sizes, Thickening},
    styles::{MAXIMUM_THICKNESS, MINIMUM_THICKNESS, Style},
};

const SIZE_PRESETS: [i32; 3] = [2, 4, 8];
const THICKNESS_STEP: i32 = 1;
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

pub fn wheeled_thickness(thickness: i32, steps: i32) -> i32 {
    (thickness + steps * THICKNESS_STEP).clamp(MINIMUM_THICKNESS, MAXIMUM_THICKNESS)
}

pub fn preset_thickness(index: usize) -> Option<i32> {
    SIZE_PRESETS.get(index).copied()
}

pub fn nearest_preset(thickness: i32) -> Option<usize> {
    let distances = SIZE_PRESETS.iter().map(|preset| (preset - thickness).abs());

    distances.enumerate().min_by_key(|(_, distance)| *distance).map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shapes::{Backing, Extras, PALETTE};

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
}
