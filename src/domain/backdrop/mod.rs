mod oklab;
mod scenery;
mod shade;
mod wash;

pub use oklab::main_hue;
pub use scenery::Scenery;
pub use shade::{Card, FARTHEST_SPREADS, softened};
pub use wash::Wash;

use self::oklab::tone;
use super::{
    geometry::{Point, Rect, Size},
    shapes::Color,
};

pub const SWATCHES: usize = 9;
pub const OWN: usize = SWATCHES - 1;
pub const KINDS: [Kind; 2] = [Kind::Plain, Kind::Gradient];
pub const FORMATS: [Format; 4] = [Format::Free, Format::Wide, Format::Square, Format::Portrait];
pub const DIALS: [Dial; 3] = [Dial::Margin, Dial::Corner, Dial::Shadow];

const MOST_MARGIN: i32 = 160;
const MOST_CORNER: i32 = 40;
const MOST_SHADOW: i32 = 100;
const DIAL_ENDS: [i32; DIALS.len()] = [MOST_MARGIN, MOST_CORNER, MOST_SHADOW];
const FULL_TURN: i32 = 360;
const EIGHTHS: i32 = 8;
const HUE_WITH_NO_COLOR: i32 = 255;
pub const MOST_PIXELS: i64 = 64_000_000;
const SEPARATOR: &str = ",";
const NUMBERS: usize = 12;
const BRIGHTEST_COLOR: i32 = 0xFFFFFF;
const GREENS: std::ops::Range<i32> = 101..205;
const TO_THE_HUE_BESIDE: i32 = 25;
const FROM_THE_CAPTURE: usize = 3;

const PLAIN_TONES: [(f32, f32); FROM_THE_CAPTURE] = [(0.92, 0.04), (0.66, 0.14), (0.29, 0.05)];
const PLAIN_COLORS: [Color; OWN - FROM_THE_CAPTURE] =
    [color(0xFFFFFF), color(0xEADFCF), color(0xF6B797), color(0x5F7F6B), color(0x3B404A)];
const GRADIENT_TONES: [[(f32, f32); 2]; FROM_THE_CAPTURE] =
    [[(0.95, 0.03), (0.83, 0.08)], [(0.78, 0.12), (0.55, 0.16)], [(0.42, 0.08), (0.19, 0.035)]];
const GRADIENT_COLORS: [[Color; 2]; OWN - FROM_THE_CAPTURE] = [
    [color(0xFFE0BD), color(0xF0897F)],
    [color(0xE6EEF5), color(0xA3B9D9)],
    [color(0xA9D6A0), color(0x1D6A66)],
    [color(0xF9B3B5), color(0xA52C55)],
    [color(0x3A5078), color(0x0F121B)],
];
const FIRST_OWN_COLOR: Color = color(0x2A9D8F);
const FIRST_OWN_ENDS: [Color; 2] = [color(0xFFD98E), color(0xE4577A)];
const FIRST_TURN: i32 = 3;

const fn color(number: u32) -> Color {
    let [_, red, green, blue] = number.to_be_bytes();

    Color { red, green, blue }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Gradient,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Free,
    Wide,
    Square,
    Portrait,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dial {
    Margin,
    Corner,
    Shadow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paint {
    Plain(Color),
    Gradient { ends: [Color; 2], turn: i32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Backdrop {
    pub kind: Kind,
    pub swatches: [usize; KINDS.len()],
    pub own_color: Color,
    pub own_ends: [Color; 2],
    pub turn: i32,
    pub margin: i32,
    pub corner: i32,
    pub shadow: i32,
    pub format: Format,
    pub hue: i32,
}

impl Format {
    fn sides(self) -> Option<(i32, i32)> {
        [None, Some((16, 9)), Some((1, 1)), Some((4, 5))][self as usize]
    }
}

impl Paint {
    pub fn first(self) -> Color {
        match self {
            Paint::Plain(color) | Paint::Gradient { ends: [color, _], .. } => color,
        }
    }
}

impl Default for Backdrop {
    fn default() -> Backdrop {
        Backdrop {
            kind: Kind::Gradient,
            swatches: [0; KINDS.len()],
            own_color: FIRST_OWN_COLOR,
            own_ends: FIRST_OWN_ENDS,
            turn: FIRST_TURN,
            margin: 60,
            corner: 12,
            shadow: 60,
            format: Format::Free,
            hue: HUE_WITH_NO_COLOR,
        }
    }
}

impl Backdrop {
    pub fn on_a_picture_of(self, hue: Option<f32>) -> Backdrop {
        let hue = hue.map_or(HUE_WITH_NO_COLOR, |hue| hue.round() as i32 % FULL_TURN);

        Backdrop { hue, ..self }
    }

    pub fn swatch(&self) -> usize {
        self.swatches[self.kind as usize]
    }

    pub fn is_own(&self) -> bool {
        self.swatch() == OWN
    }

    pub fn with_swatch(mut self, swatch: usize) -> Backdrop {
        self.swatches[self.kind as usize] = swatch;

        self
    }

    pub fn turned(self) -> Backdrop {
        Backdrop { turn: (self.turn + 1) % EIGHTHS, ..self }
    }

    pub fn own(&self, end: usize) -> Color {
        match self.kind {
            Kind::Plain => self.own_color,
            Kind::Gradient => self.own_ends[end],
        }
    }

    pub fn with_own(mut self, end: usize, color: Color) -> Backdrop {
        match self.kind {
            Kind::Plain => self.own_color = color,
            Kind::Gradient => self.own_ends[end] = color,
        }

        self
    }

    pub fn reset(self) -> Backdrop {
        let Backdrop {
            own_color, own_ends, turn, margin, corner, shadow, format, ..
        } = Backdrop::default();
        let reset = Backdrop { margin, corner, shadow, format, ..self };

        match self.kind {
            _ if !self.is_own() => reset,
            Kind::Plain => Backdrop { own_color, ..reset },
            Kind::Gradient => Backdrop { own_ends, turn, ..reset },
        }
    }

    pub fn paint(&self) -> Paint {
        self.paint_of(self.swatch())
    }

    pub fn paint_of(&self, swatch: usize) -> Paint {
        match self.kind {
            Kind::Plain => Paint::Plain(self.plain(swatch)),
            Kind::Gradient => self.gradient(swatch),
        }
    }

    pub fn share(&self, dial: Dial) -> f32 {
        self.value(dial) as f32 / DIAL_ENDS[dial as usize] as f32
    }

    pub fn with_share(self, dial: Dial, share: f32) -> Backdrop {
        self.with_value(dial, (share * DIAL_ENDS[dial as usize] as f32).round() as i32)
    }

    pub fn stepped(self, dial: Dial, steps: i32) -> Backdrop {
        self.with_value(dial, self.value(dial) + steps)
    }

    fn value(&self, dial: Dial) -> i32 {
        [self.margin, self.corner, self.shadow][dial as usize]
    }

    fn with_value(self, dial: Dial, value: i32) -> Backdrop {
        let value = value.clamp(0, DIAL_ENDS[dial as usize]);

        match dial {
            Dial::Margin => Backdrop { margin: value, ..self },
            Dial::Corner => Backdrop { corner: value, ..self },
            Dial::Shadow => Backdrop { shadow: value, ..self },
        }
    }

    pub fn force(&self) -> f32 {
        self.shadow as f32 / MOST_SHADOW as f32
    }

    pub fn canvas(&self, card: Rect) -> Rect {
        let free = card.inflated(self.margin).size();
        let formed = self.format.sides().map(|sides| grown_to(sides, free));
        let size = formed.filter(|size| i64::from(size.width) * i64::from(size.height) <= MOST_PIXELS).unwrap_or(free);

        let corner = Point {
            x: card.left - (size.width - card.width()) / 2,
            y: card.top - (size.height - card.height()) / 2,
        };

        Rect::sized(corner, size)
    }

    pub fn written(&self) -> String {
        let numbers: [i64; NUMBERS] = [
            self.kind as i64,
            self.swatches[0] as i64,
            self.swatches[1] as i64,
            self.own_color.number().into(),
            self.own_ends[0].number().into(),
            self.own_ends[1].number().into(),
            self.turn.into(),
            self.margin.into(),
            self.corner.into(),
            self.shadow.into(),
            self.format as i64,
            self.hue.into(),
        ];

        numbers.map(|number| number.to_string()).join(SEPARATOR)
    }

    pub fn read(text: &str) -> Option<Backdrop> {
        let numbers: Vec<i32> = text.split(SEPARATOR).map(|number| number.parse().ok()).collect::<Option<_>>()?;
        let numbers = <[i32; NUMBERS]>::try_from(numbers).ok()?;
        let [kind, plain, gradient, own, from, to, turn, margin, corner, shadow, format, hue] = numbers;
        let within = |number: i32, most: i32| (0..=most).contains(&number).then_some(number);
        let swatch = |number: i32| within(number, OWN as i32).map(|swatch| swatch as usize);
        let color = |number: i32| within(number, BRIGHTEST_COLOR).map(|number| Color::from_bgra(number as u32));

        Some(Backdrop {
            kind: *KINDS.get(usize::try_from(kind).ok()?)?,
            swatches: [swatch(plain)?, swatch(gradient)?],
            own_color: color(own)?,
            own_ends: [color(from)?, color(to)?],
            turn: within(turn, EIGHTHS - 1)?,
            margin: within(margin, MOST_MARGIN)?,
            corner: within(corner, MOST_CORNER)?,
            shadow: within(shadow, MOST_SHADOW)?,
            format: *FORMATS.get(usize::try_from(format).ok()?)?,
            hue: within(hue, FULL_TURN - 1)?,
        })
    }

    fn plain(&self, swatch: usize) -> Color {
        let from_the_capture = PLAIN_TONES.iter().map(|(lightness, chroma)| tone(*lightness, *chroma, self.hue as f32));

        from_the_capture.chain(PLAIN_COLORS).nth(swatch).unwrap_or(self.own_color)
    }

    fn gradient(&self, swatch: usize) -> Paint {
        let hues = [hue_beside(self.hue), self.hue];
        let from_the_capture = GRADIENT_TONES.iter().map(|tones| {
            [0, 1].map(|end| {
                let (lightness, chroma) = tones[end];

                tone(lightness, chroma, hues[end] as f32)
            })
        });

        match from_the_capture.chain(GRADIENT_COLORS).nth(swatch) {
            Some(ends) => Paint::Gradient { ends, turn: FIRST_TURN },
            None => Paint::Gradient { ends: self.own_ends, turn: self.turn },
        }
    }
}

fn hue_beside(hue: i32) -> i32 {
    match GREENS.contains(&hue) {
        true => hue + TO_THE_HUE_BESIDE,
        false => hue - TO_THE_HUE_BESIDE,
    }
}

fn grown_to((across, down): (i32, i32), free: Size) -> Size {
    let rounded = |length: i32, times: i32, over: i32| {
        ((2 * i64::from(length) * i64::from(times) + i64::from(over)) / (2 * i64::from(over))) as i32
    };

    let is_too_tall = i64::from(free.width) * i64::from(down) < i64::from(free.height) * i64::from(across);

    match is_too_tall {
        true => Size { width: rounded(free.height, across, down), ..free },
        false => Size { height: rounded(free.width, down, across), ..free },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARD: Rect = Rect { left: 0, top: 0, right: 853, bottom: 533 };

    fn canvas_size(format: Format, card: Size) -> (i32, i32) {
        let canvas = Backdrop { format, ..Backdrop::default() }.canvas(Rect::sized(Point::default(), card));

        (canvas.width(), canvas.height())
    }

    #[test]
    fn the_margin_is_the_same_number_of_pixels_on_every_side_of_any_picture() {
        let page = Rect { bottom: 20_000, ..CARD };

        assert_eq!(Backdrop::default().canvas(CARD), CARD.inflated(60));
        assert_eq!(Backdrop::default().canvas(page), page.inflated(60));
        assert_eq!(Backdrop { margin: 0, ..Backdrop::default() }.canvas(CARD), CARD);
    }

    #[test]
    fn a_step_changes_a_dial_by_one_and_stops_at_its_ends() {
        let first = Backdrop::default();
        let stepped = |dial: Dial, steps: i32| first.stepped(dial, steps).value(dial);

        assert_eq!(DIALS.map(|dial| stepped(dial, 1)), [61, 13, 61]);
        assert_eq!(DIALS.map(|dial| stepped(dial, -1)), [59, 11, 59]);
        assert_eq!(DIALS.map(|dial| stepped(dial, 500)), DIAL_ENDS);
        assert_eq!(DIALS.map(|dial| stepped(dial, -500)), [0; 3]);
    }

    #[test]
    fn a_format_grows_only_the_side_that_lacks_and_keeps_the_picture_in_the_middle() {
        assert_eq!(canvas_size(Format::Square, CARD.size()), (973, 973));
        assert_eq!(canvas_size(Format::Wide, CARD.size()), (1161, 653));
        assert_eq!(canvas_size(Format::Portrait, CARD.size()), (973, 1216));

        let canvas = Backdrop { format: Format::Square, ..Backdrop::default() }.canvas(CARD);

        assert_eq!((CARD.left - canvas.left, canvas.right - CARD.right), (60, 60));
        assert_eq!((CARD.top - canvas.top, canvas.bottom - CARD.bottom), (220, 220));
    }

    #[test]
    fn a_very_long_page_takes_no_format_too_large() {
        let page = Size { width: 1000, height: 20_000 };

        assert_eq!(canvas_size(Format::Square, page), (1120, 20_120));
    }

    #[test]
    fn the_colors_of_the_capture_follow_its_hue_and_the_others_do_not() {
        let blue = Backdrop::default().on_a_picture_of(Some(255.0));
        let green = Backdrop::default().on_a_picture_of(Some(152.0));

        assert_eq!(blue.paint_of(0), Backdrop::default().on_a_picture_of(None).paint_of(0));
        assert!((0..3).all(|swatch| blue.paint_of(swatch) != green.paint_of(swatch)));
        assert!((3..SWATCHES).all(|swatch| blue.paint_of(swatch) == green.paint_of(swatch)));
    }

    #[test]
    fn plain_and_gradient_remember_their_own_swatch() {
        let plain = Backdrop { kind: Kind::Plain, ..Backdrop::default() }.with_swatch(4);
        let gradient = Backdrop { kind: Kind::Gradient, ..plain }.with_swatch(OWN);

        assert_eq!(plain.paint(), Paint::Plain(color(0xEADFCF)));
        assert_eq!(gradient.paint(), Paint::Gradient { ends: FIRST_OWN_ENDS, turn: FIRST_TURN });
        assert_eq!(Backdrop { kind: Kind::Plain, ..gradient }.swatch(), 4);
    }

    #[test]
    fn a_reset_brings_back_all_that_shows_and_keeps_the_swatch_and_the_colors_out_of_sight() {
        let black = color(0);
        let plain = Backdrop { kind: Kind::Plain, ..Backdrop::default() }.with_swatch(OWN).with_own(0, black);
        let mixed = Backdrop { kind: Kind::Gradient, ..plain }.with_swatch(OWN).with_own(1, black).turned();
        let changed = Backdrop {
            margin: 3,
            corner: 0,
            shadow: 5,
            format: Format::Square,
            ..mixed
        };
        let ready = changed.with_swatch(4);

        assert_eq!(changed.reset(), Backdrop { own_color: black, swatches: [OWN; 2], ..Backdrop::default() });
        assert_eq!(Backdrop { kind: Kind::Plain, ..changed }.reset().own_color, FIRST_OWN_COLOR);
        assert_eq!((ready.reset().swatch(), ready.reset().own_ends), (4, changed.own_ends));
        assert_eq!((ready.reset().margin, ready.reset().format), (Backdrop::default().margin, Format::Free));
    }

    #[test]
    fn eight_turns_bring_the_gradient_back() {
        let turned = (0..8).fold(Backdrop::default(), |backdrop, _| backdrop.turned());

        assert_eq!(turned, Backdrop::default());
    }

    #[test]
    fn a_backdrop_comes_back_as_it_was_written_and_a_broken_one_is_refused() {
        let chosen = Backdrop {
            kind: Kind::Plain,
            swatches: [OWN, 5],
            own_color: color(0xFFFFFF),
            margin: 40,
            shadow: 0,
            format: Format::Portrait,
            hue: 62,
            ..Backdrop::default()
        };

        assert_eq!(Backdrop::read(&chosen.written()), Some(chosen));

        for broken in ["", "1,2", "2,0,0,0,0,0,3,16,12,60,0,255", "0,9,0,0,0,0,3,16,12,60,0,255", "a"] {
            assert_eq!(Backdrop::read(broken), None, "{broken}");
        }
    }
}
