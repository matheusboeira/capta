use std::{ops::RangeInclusive, path::PathBuf, time::Duration};

use super::{
    geometry::Size,
    shapes::Color,
    sound::{SMALLER_SOUND_BITRATE, SOUND_BITRATE},
};

pub const DEFAULT_FILE_NAME: &str = "Captura {date} {time}";
pub const TOKENS: [Token; 2] = [Token::Date, Token::Time];
pub const PRINT_SCREEN: u16 = 0x2C;
pub const DELETE: u16 = 0x2E;
pub const NO_HOTKEY: Hotkey = Hotkey { key: 0, is_control: false, is_alt: false, is_shift: false };
pub const IMAGE_FORMATS: [ImageFormat; 2] = [ImageFormat::Png, ImageFormat::Jpeg];
pub const JPEG_QUALITIES: RangeInclusive<u8> = 10..=100;
pub const DEFAULT_JPEG_QUALITY: u8 = 90;
pub const SMALLER_SHARES: RangeInclusive<u8> = 10..=90;
pub const DEFAULT_SMALLER_SHARE: u8 = 50;
pub const COLOR_FORMATS: [ColorFormat; 3] = [ColorFormat::Hex, ColorFormat::Rgb, ColorFormat::Hsl];
pub const VIDEO_QUALITIES: [VideoQuality; 3] = [VideoQuality::Light, VideoQuality::Normal, VideoQuality::Sharp];
pub const FRAME_RATES: [FrameRate; 3] = [FrameRate::Fifteen, FrameRate::Thirty, FrameRate::Sixty];
pub const VIDEO_FORMATS: [VideoFormat; 3] = [VideoFormat::H264, VideoFormat::H265, VideoFormat::Av1];
pub const VIDEO_ENCODERS: [VideoEncoder; 2] = [VideoEncoder::Automatic, VideoEncoder::Processor];

const FALLBACK_FILE_NAME: &str = "capta";
const FORBIDDEN_IN_FILE_NAMES: &[char] = &['\\', '/', ':', '*', '?', '"', '<', '>', '|'];
const REPLACEMENT: char = '-';
const DATE_TOKEN: &str = "{date}";
const TIME_TOKEN: &str = "{time}";
const TOKEN_NAMES: [[&str; 2]; 2] = [["{data}", "{hora}"], [DATE_TOKEN, TIME_TOKEN]];
const FUNCTION_KEYS: RangeInclusive<u16> = 0x70..=0x87;
const KEY_SEPARATOR: &str = " + ";
const COMPACT_KEY_SEPARATOR: &str = "+";
const LETTER_A: u16 = 0x41;
const LETTER_G: u16 = 0x47;
const LETTER_S: u16 = 0x53;
const LETTER_W: u16 = 0x57;
const EXTENSIONS: [&str; 2] = ["png", "jpg"];
const COLOR_WRITERS: [fn(Color) -> String; 3] = [Color::hex, Color::rgb, Color::hsl];
const FRAMES_PER_SECOND: [u32; 3] = [15, 30, 60];
const RATES_BEFORE_THE_CHOICE: [FrameRate; 3] = [FrameRate::Fifteen, FrameRate::Thirty, FrameRate::Thirty];
const BITS_PER_THOUSAND_PIXELS: [u64; 3] = [50, 70, 150];
const BITS_PER_THOUSAND_DOUBLED_PIXELS: u64 = 40;
const MOST_PIXELS_TO_DOUBLE: u64 = 1_280 * 720;
const LONGEST_SIDE_TO_DOUBLE: i32 = 2_048;
const THOUSAND: u64 = 1_000;
const FORMAT_SHARES: [u64; 3] = [100, 70, 70];
const QUALITIES: [Qualities; 3] = [[65, 60, 70], [75, 70, 85], [80, 75, 90]];
const DOUBLED_QUALITIES: Qualities = [65, 65, 75];
const SECONDS_BETWEEN_WHOLE_PICTURES: u32 = 3;
const SECONDS_BETWEEN_WHOLE_PICTURES_OF_A_COPY: u32 = 10;
const FULL_HD_PIXELS: u64 = 1_920 * 1_080;
const FULL_HD_MINUTES: [KilobytesByFormat; 3] = [
    [[3_800, 11_000], [3_100, 6_000], [2_900, 5_000]],
    [[4_400, 22_400], [3_500, 10_000], [3_300, 7_500]],
    [[4_700, 40_000], [4_000, 16_000], [3_400, 9_000]],
];
const DOUBLED_FULL_HD_MINUTES: KilobytesByFormat = [[2_400, 30_000], [2_400, 25_000], [2_400, 28_000]];
const MOVING_SHARES: [u64; 3] = [80, 100, 150];
const HUNDRED: u64 = 100;
const SLIDER_STEP: i32 = 5;
const LOWEST_SMALLER_BITRATE: u64 = 32_000;
const BITS_PER_BYTE: u64 = 8;
const BITS_PER_KILOBYTE: u64 = 8_000;
const KILOBYTES_PER_MEGABYTE: u64 = 1_000;
const SECONDS_PER_MINUTE: u64 = 60;
const MILLISECONDS_PER_SECOND: u64 = 1_000;

pub const HOTKEY_COUNT: usize = 5;

pub type Hotkeys = [Hotkey; HOTKEY_COUNT];
pub type Qualities = [u32; VIDEO_FORMATS.len()];

type KilobytesByFormat = [[u64; 2]; VIDEO_FORMATS.len()];

pub const DEFAULT_HOTKEYS: Hotkeys =
    [control_shift(LETTER_S), control_shift(LETTER_A), control_shift(LETTER_W), control_shift(LETTER_G), CONTROL_ALT_G];

pub const PRINT_SCREEN_HOTKEYS: Hotkeys = [
    Hotkey {
        key: PRINT_SCREEN,
        is_control: false,
        is_alt: false,
        is_shift: false,
    },
    Hotkey {
        key: PRINT_SCREEN,
        is_control: false,
        is_alt: false,
        is_shift: true,
    },
    Hotkey {
        key: PRINT_SCREEN,
        is_control: false,
        is_alt: true,
        is_shift: false,
    },
    control_shift(LETTER_G),
    CONTROL_ALT_G,
];

const CONTROL_ALT_G: Hotkey = Hotkey {
    key: LETTER_G,
    is_control: true,
    is_alt: true,
    is_shift: false,
};

const fn control_shift(key: u16) -> Hotkey {
    Hotkey { key, is_control: true, is_alt: false, is_shift: true }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    Date,
    Time,
}

impl Token {
    pub fn text(self, language: Language) -> &'static str {
        TOKEN_NAMES[language as usize][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    pub key: u16,
    pub is_control: bool,
    pub is_alt: bool,
    pub is_shift: bool,
}

impl Hotkey {
    pub fn is_held_with_nothing(self) -> bool {
        !(self.is_control || self.is_alt || self.is_shift)
    }

    pub fn is_usable(self) -> bool {
        self.is_control || self.is_alt || self.key == PRINT_SCREEN || FUNCTION_KEYS.contains(&self.key)
    }

    pub fn label(self, key_name: &str) -> String {
        self.keycaps(key_name).join(KEY_SEPARATOR)
    }

    pub fn compact_label(self, key_name: &str) -> String {
        self.keycaps(key_name).join(COMPACT_KEY_SEPARATOR)
    }

    pub fn keycaps(self, key_name: &str) -> Vec<String> {
        if self == NO_HOTKEY {
            return Vec::new();
        }

        let held = [(self.is_control, "Ctrl"), (self.is_alt, "Alt"), (self.is_shift, "Shift")];
        let modifiers = held.into_iter().filter(|(is_held, _)| *is_held).map(|(_, name)| name);

        modifiers.chain([key_name]).map(String::from).collect()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    Portuguese,
    English,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageFormat {
    #[default]
    Png,
    Jpeg,
}

impl ImageFormat {
    pub fn extension(self) -> &'static str {
        EXTENSIONS[self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorFormat {
    #[default]
    Hex,
    Rgb,
    Hsl,
}

impl ColorFormat {
    pub fn write(self, color: Color) -> String {
        COLOR_WRITERS[self as usize](color)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VideoQuality {
    Light,
    #[default]
    Normal,
    Sharp,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum FrameRate {
    Fifteen,
    #[default]
    Thirty,
    Sixty,
}

impl FrameRate {
    pub fn per_second(self) -> u32 {
        FRAMES_PER_SECOND[self as usize]
    }

    pub fn from_before_the_choice(quality: VideoQuality) -> FrameRate {
        RATES_BEFORE_THE_CHOICE[quality as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VideoFormat {
    #[default]
    H264,
    H265,
    Av1,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VideoEncoder {
    #[default]
    Automatic,
    Processor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VideoPlan {
    pub size: Size,
    pub frames_per_second: u32,
    pub bitrate: u32,
    pub qualities: Qualities,
    pub seconds_between_whole_pictures: u32,
    pub format: VideoFormat,
    pub encoder: VideoEncoder,
    pub is_doubled: bool,
    pub survives_a_crash: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordingOptions {
    pub quality: VideoQuality,
    pub rate: FrameRate,
    pub marks_clicks: bool,
    pub sounds: [bool; 2],
}

pub fn smaller_bytes(bytes: u64, share: u8) -> u64 {
    bytes * u64::from(share) / HUNDRED
}

pub fn jpeg_quality(value: i32) -> u8 {
    Slider::JpegQuality.clamped(value)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub language: Language,
    pub shows_copy: bool,
    pub notifies: bool,
    pub checks_updates: bool,
    pub installs_updates: bool,
    pub remembers_area: bool,
    pub shows_loupe: bool,
    pub asks_where_to_save: bool,
    pub captures_cursor: bool,
    pub detects_elements: bool,
    pub keeps_copies: bool,
    pub keeps_drawings: bool,
    pub folder: Option<PathBuf>,
    pub file_name: String,
    pub format: ImageFormat,
    pub jpeg_quality: u8,
    pub shrinks_zoomed: bool,
    pub color_format: ColorFormat,
    pub hotkeys: Hotkeys,
    pub video_quality: VideoQuality,
    pub video_rate: FrameRate,
    pub video_format: VideoFormat,
    pub video_encoder: VideoEncoder,
    pub video_folder: Option<PathBuf>,
    pub smaller_share: u8,
    pub hears_computer: bool,
    pub hears_microphone: bool,
    pub marks_clicks: bool,
}

pub struct Original {
    pub bytes: u64,
    pub length: Duration,
    pub has_sound: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            language: Language::default(),
            shows_copy: true,
            notifies: true,
            checks_updates: true,
            installs_updates: true,
            remembers_area: false,
            shows_loupe: false,
            asks_where_to_save: true,
            captures_cursor: false,
            detects_elements: true,
            keeps_copies: true,
            keeps_drawings: true,
            folder: None,
            file_name: DEFAULT_FILE_NAME.into(),
            format: ImageFormat::default(),
            jpeg_quality: DEFAULT_JPEG_QUALITY,
            shrinks_zoomed: false,
            color_format: ColorFormat::default(),
            hotkeys: DEFAULT_HOTKEYS,
            video_quality: VideoQuality::default(),
            video_rate: FrameRate::default(),
            video_format: VideoFormat::default(),
            video_encoder: VideoEncoder::default(),
            video_folder: None,
            smaller_share: DEFAULT_SMALLER_SHARE,
            hears_computer: true,
            hears_microphone: false,
            marks_clicks: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Startup {
    #[default]
    Off,
    On,
    TurnedOffByWindows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    ShowsCopy,
    Notifies,
    ChecksUpdates,
    InstallsUpdates,
    RemembersArea,
    ShowsLoupe,
    AsksWhereToSave,
    CapturesCursor,
    DetectsElements,
    KeepsCopies,
    KeepsDrawings,
    ShrinksZoomed,
    HearsComputer,
    HearsMicrophone,
    MarksClicks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Folder,
    FileName,
    Format,
    JpegQuality,
    ColorFormat,
    Hotkey(usize),
    VideoQuality,
    VideoRate,
    VideoFormat,
    VideoEncoder,
    VideoFolder,
    SmallerShare,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slider {
    JpegQuality,
    SmallerShare,
}

impl Slider {
    pub fn range(self) -> RangeInclusive<u8> {
        match self {
            Slider::JpegQuality => JPEG_QUALITIES,
            Slider::SmallerShare => SMALLER_SHARES,
        }
    }

    pub fn clamped(self, value: i32) -> u8 {
        let range = self.range();

        value.clamp(i32::from(*range.start()), i32::from(*range.end())) as u8
    }

    pub fn nudged(self, value: u8, steps: i32) -> u8 {
        self.clamped(i32::from(value) + steps * SLIDER_STEP)
    }

    pub fn value_in(self, settings: &mut Settings) -> &mut u8 {
        match self {
            Slider::JpegQuality => &mut settings.jpeg_quality,
            Slider::SmallerShare => &mut settings.smaller_share,
        }
    }
}

impl Settings {
    pub fn is_default(&self, field: Field) -> bool {
        self.with_default(field) == *self
    }

    pub fn with_default(&self, field: Field) -> Settings {
        let default = Settings::default();
        let mut reset = self.clone();

        match field {
            Field::Folder => reset.folder = default.folder,
            Field::FileName => reset.file_name = default.file_name,
            Field::Format => reset.format = default.format,
            Field::JpegQuality => reset.jpeg_quality = default.jpeg_quality,
            Field::ColorFormat => reset.color_format = default.color_format,
            Field::Hotkey(index) => reset.hotkeys = with_default_hotkey(reset.hotkeys, index),
            Field::VideoQuality => reset.video_quality = default.video_quality,
            Field::VideoRate => reset.video_rate = default.video_rate,
            Field::VideoFormat => reset.video_format = default.video_format,
            Field::VideoEncoder => reset.video_encoder = default.video_encoder,
            Field::VideoFolder => reset.video_folder = default.video_folder,
            Field::SmallerShare => reset.smaller_share = default.smaller_share,
        }

        reset
    }

    pub fn sounds(&self) -> [bool; 2] {
        [self.hears_computer, self.hears_microphone]
    }

    pub fn sound_bitrate(&self) -> u32 {
        [0, SOUND_BITRATE][usize::from(self.sounds().contains(&true))]
    }

    pub fn recording_options(&self) -> RecordingOptions {
        RecordingOptions {
            quality: self.video_quality,
            rate: self.video_rate,
            marks_clicks: self.marks_clicks,
            sounds: self.sounds(),
        }
    }

    pub fn megabytes_a_minute(&self, area: Size) -> [u64; 2] {
        let plan = self.recording_plan(area);
        let of_full_hd = [FULL_HD_MINUTES[self.video_quality as usize], DOUBLED_FULL_HD_MINUTES];
        let [still, moving] = of_full_hd[usize::from(plan.is_doubled)][plan.format as usize];
        let moving = moving * MOVING_SHARES[self.video_rate as usize] / HUNDRED;
        let sound = u64::from(self.sound_bitrate()) * SECONDS_PER_MINUTE / BITS_PER_KILOBYTE;

        let [still, moving] = [still, moving].map(|picture| {
            let kilobytes = picture * pixels_in(plan.size) / FULL_HD_PIXELS + sound;

            (kilobytes / KILOBYTES_PER_MEGABYTE).max(1)
        });

        [still, moving.max(still + 1)]
    }

    pub fn recording_plan(&self, area: Size) -> VideoPlan {
        let plan = VideoPlan {
            survives_a_crash: true,
            ..self.video_plan(area, self.video_rate.per_second())
        };

        if self.video_quality != VideoQuality::Sharp || !can_be_doubled(area) {
            return plan;
        }

        let size = Size { width: 2 * area.width, height: 2 * area.height };

        VideoPlan {
            is_doubled: true,
            survives_a_crash: true,
            ..self.doubled_video_plan(size, plan.frames_per_second)
        }
    }

    pub fn doubled_video_plan(&self, size: Size, frames_per_second: u32) -> VideoPlan {
        let bitrate = self.bitrate(size, frames_per_second, BITS_PER_THOUSAND_DOUBLED_PIXELS);

        VideoPlan {
            bitrate,
            qualities: DOUBLED_QUALITIES,
            ..self.video_plan(size, frames_per_second)
        }
    }

    pub fn video_plan(&self, size: Size, frames_per_second: u32) -> VideoPlan {
        VideoPlan {
            size,
            frames_per_second,
            bitrate: self.bitrate(size, frames_per_second, BITS_PER_THOUSAND_PIXELS[self.video_quality as usize]),
            qualities: QUALITIES[self.video_quality as usize],
            seconds_between_whole_pictures: SECONDS_BETWEEN_WHOLE_PICTURES,
            format: self.recorded_format(),
            encoder: self.video_encoder,
            is_doubled: false,
            survives_a_crash: false,
        }
    }

    pub fn recorded_format(&self) -> VideoFormat {
        match (self.video_format, self.video_encoder) {
            (VideoFormat::Av1, VideoEncoder::Processor) => VideoFormat::H264,
            (chosen, _) => chosen,
        }
    }

    fn bitrate(&self, size: Size, frames_per_second: u32, bits_per_thousand_pixels: u64) -> u32 {
        let bits = pixels_in(size) * u64::from(frames_per_second) * bits_per_thousand_pixels / THOUSAND;
        let shared = bits * FORMAT_SHARES[self.recorded_format() as usize] / HUNDRED;

        shared.min(u64::from(u32::MAX)) as u32
    }

    pub fn smaller_video_plan(
        &self,
        size: Size,
        frames_per_second: u32,
        (original, quality): (Original, u32),
    ) -> VideoPlan {
        let smaller_bits = smaller_bytes(original.bytes, self.smaller_share) * BITS_PER_BYTE * MILLISECONDS_PER_SECOND;
        let sound_bits = u64::from(original.has_sound) * u64::from(SMALLER_SOUND_BITRATE);
        let bits = (smaller_bits / (original.length.as_millis() as u64).max(1)).saturating_sub(sound_bits);

        VideoPlan {
            size,
            frames_per_second,
            bitrate: bits.clamp(LOWEST_SMALLER_BITRATE, u64::from(u32::MAX)) as u32,
            qualities: [quality; VIDEO_FORMATS.len()],
            seconds_between_whole_pictures: SECONDS_BETWEEN_WHOLE_PICTURES_OF_A_COPY,
            format: VideoFormat::H264,
            encoder: self.video_encoder,
            is_doubled: false,
            survives_a_crash: false,
        }
    }

    pub fn switched(&mut self, switch: Switch) -> &mut bool {
        match switch {
            Switch::ShowsCopy => &mut self.shows_copy,
            Switch::Notifies => &mut self.notifies,
            Switch::ChecksUpdates => &mut self.checks_updates,
            Switch::InstallsUpdates => &mut self.installs_updates,
            Switch::RemembersArea => &mut self.remembers_area,
            Switch::ShowsLoupe => &mut self.shows_loupe,
            Switch::AsksWhereToSave => &mut self.asks_where_to_save,
            Switch::CapturesCursor => &mut self.captures_cursor,
            Switch::DetectsElements => &mut self.detects_elements,
            Switch::KeepsCopies => &mut self.keeps_copies,
            Switch::KeepsDrawings => &mut self.keeps_drawings,
            Switch::ShrinksZoomed => &mut self.shrinks_zoomed,
            Switch::HearsComputer => &mut self.hears_computer,
            Switch::HearsMicrophone => &mut self.hears_microphone,
            Switch::MarksClicks => &mut self.marks_clicks,
        }
    }
}

fn pixels_in(size: Size) -> u64 {
    size.width.max(0) as u64 * size.height.max(0) as u64
}

fn can_be_doubled(area: Size) -> bool {
    pixels_in(area) <= MOST_PIXELS_TO_DOUBLE && area.width.max(area.height) <= LONGEST_SIDE_TO_DOUBLE
}

fn with_default_hotkey(hotkeys: Hotkeys, index: usize) -> Hotkeys {
    std::array::from_fn(|slot| [hotkeys[slot], DEFAULT_HOTKEYS[slot]][usize::from(slot == index)])
}

const FEBRUARY: u16 = 2;
const DECEMBER: u16 = 12;
const SHORT_MONTHS: [u16; 4] = [4, 6, 9, 11];
const DAYS_IN_FEBRUARY: u16 = 28;
const DAYS_IN_A_SHORT_MONTH: u16 = 30;
const DAYS_IN_A_MONTH: u16 = 31;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moment {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
}

impl Moment {
    pub fn is_same_day(self, other: Moment) -> bool {
        self.date() == other.date()
    }

    pub fn is_the_day_before(self, other: Moment) -> bool {
        self.next_date() == other.date()
    }

    fn date(self) -> (u16, u16, u16) {
        (self.year, self.month, self.day)
    }

    fn next_date(self) -> (u16, u16, u16) {
        match (self.day < days_in(self.year, self.month), self.month < DECEMBER) {
            (true, _) => (self.year, self.month, self.day + 1),
            (false, true) => (self.year, self.month + 1, 1),
            (false, false) => (self.year + 1, 1, 1),
        }
    }
}

fn days_in(year: u16, month: u16) -> u16 {
    let is_leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));

    match month {
        FEBRUARY if is_leap => DAYS_IN_FEBRUARY + 1,
        FEBRUARY => DAYS_IN_FEBRUARY,
        _ if SHORT_MONTHS.contains(&month) => DAYS_IN_A_SHORT_MONTH,
        _ => DAYS_IN_A_MONTH,
    }
}

pub fn file_name(pattern: &str, at: Moment) -> String {
    let date = format!("{:04}-{:02}-{:02}", at.year, at.month, at.day);
    let time = format!("{:02}-{:02}-{:02}", at.hour, at.minute, at.second);
    let timed = with_tokens_of(Language::English, pattern).replace(DATE_TOKEN, &date).replace(TIME_TOKEN, &time);
    let safe: String = timed.chars().map(|unit| if is_forbidden(unit) { REPLACEMENT } else { unit }).collect();
    let trimmed = safe.trim().trim_end_matches('.');

    match trimmed.is_empty() {
        true => FALLBACK_FILE_NAME.into(),
        false => trimmed.into(),
    }
}

pub fn with_tokens_of(language: Language, pattern: &str) -> String {
    let named = |name: String, token: Token| {
        let every_name = TOKEN_NAMES.iter().map(|names| names[token as usize]);

        every_name.fold(name, |name, other| name.replace(other, token.text(language)))
    };

    TOKENS.into_iter().fold(pattern.to_owned(), named)
}

fn is_forbidden(unit: char) -> bool {
    unit.is_control() || FORBIDDEN_IN_FILE_NAMES.contains(&unit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changed() -> Settings {
        Settings {
            language: Language::English,
            shows_copy: false,
            notifies: false,
            folder: Some(PathBuf::from("D:\\Capturas")),
            file_name: "tela {time}".into(),
            jpeg_quality: 70,
            hotkeys: [0, 2, 2, 3, 4].map(|index| DEFAULT_HOTKEYS[index]),
            ..Settings::default()
        }
    }

    #[test]
    fn the_day_before_is_found_across_months_years_and_leap_days() {
        let on = |year: u16, month: u16, day: u16| Moment { year, month, day, hour: 23, ..Moment::default() };

        assert!(on(2026, 12, 15).is_the_day_before(on(2026, 12, 16)));
        assert!(on(2026, 11, 30).is_the_day_before(on(2026, 12, 1)));
        assert!(on(2026, 12, 31).is_the_day_before(on(2027, 1, 1)));
        assert!(
            on(2028, 2, 28).is_the_day_before(on(2028, 2, 29)) && on(2027, 2, 28).is_the_day_before(on(2027, 3, 1))
        );
        assert!(
            !on(2028, 2, 28).is_the_day_before(on(2028, 3, 1)) && !on(2026, 12, 14).is_the_day_before(on(2026, 12, 16))
        );
    }

    #[test]
    fn a_field_away_from_its_default_is_told_apart_from_one_at_it() {
        let settings = changed();

        assert!(!settings.is_default(Field::Folder));
        assert!(!settings.is_default(Field::FileName) && !settings.is_default(Field::Hotkey(1)));
        assert!(settings.is_default(Field::Hotkey(2)));
        assert!(Settings::default().is_default(Field::Hotkey(0)));
    }

    #[test]
    fn resetting_a_field_brings_back_its_default_and_nothing_else() {
        let reset = changed().with_default(Field::Hotkey(1));

        assert_eq!(reset.hotkeys, DEFAULT_HOTKEYS);
        assert_eq!(reset.language, Language::English);
        assert_eq!(changed().with_default(Field::Folder), Settings { folder: None, ..changed() });
        assert_eq!(changed().with_default(Field::Hotkey(5)), changed());
    }

    const MOMENT: Moment = Moment {
        year: 2026,
        month: 12,
        day: 9,
        hour: 14,
        minute: 32,
        second: 5,
    };

    #[test]
    fn the_default_name_spells_out_the_date_and_time() {
        assert_eq!(file_name(DEFAULT_FILE_NAME, MOMENT), "Captura 2026-12-09 14-32-05");
    }

    #[test]
    fn date_and_time_go_anywhere_in_the_name() {
        assert_eq!(file_name("shot {date} at {time}", MOMENT), "shot 2026-12-09 at 14-32-05");
    }

    #[test]
    fn names_with_the_old_portuguese_tokens_still_get_the_date_and_time() {
        assert_eq!(file_name("Captura {data} {hora} {date}", MOMENT), "Captura 2026-12-09 14-32-05 2026-12-09");
    }

    #[test]
    fn a_name_is_shown_with_the_tokens_of_the_language_whichever_it_was_written_with() {
        let mixed = "Captura {data} {time}";

        assert_eq!(with_tokens_of(Language::Portuguese, mixed), "Captura {data} {hora}");
        assert_eq!(with_tokens_of(Language::English, mixed), DEFAULT_FILE_NAME);
        assert_eq!(Token::Time.text(Language::Portuguese), "{hora}");
    }

    #[test]
    fn a_row_with_no_hotkey_reads_as_nothing() {
        assert!(NO_HOTKEY.keycaps("#0").is_empty() && NO_HOTKEY.compact_label("#0").is_empty());
        assert!(!NO_HOTKEY.is_usable());
    }

    #[test]
    fn characters_windows_refuses_in_names_are_replaced() {
        assert_eq!(file_name("a/b:c?{time}", MOMENT), "a-b-c-14-32-05");
    }

    #[test]
    fn a_hotkey_reads_with_its_modifiers_first() {
        let hotkey = Hotkey { key: 0x41, is_control: true, is_alt: false, is_shift: true };

        assert_eq!(hotkey.label("A"), "Ctrl + Shift + A");
        assert_eq!(hotkey.compact_label("A"), "Ctrl+Shift+A");
        assert_eq!(hotkey.keycaps("A"), ["Ctrl", "Shift", "A"]);
        assert_eq!(PRINT_SCREEN_HOTKEYS[0].label("PrtSc"), "PrtSc");
    }

    #[test]
    fn a_hotkey_that_would_eat_typing_is_not_usable() {
        let plain = |key| Hotkey { key, is_control: false, is_alt: false, is_shift: false };

        assert!(!plain(0x41).is_usable());
        assert!(!Hotkey { is_shift: true, ..plain(0x41) }.is_usable());
        assert!(Hotkey { is_control: true, ..plain(0x41) }.is_usable());
        assert!(plain(0x74).is_usable());
        assert!(DEFAULT_HOTKEYS.iter().chain(&PRINT_SCREEN_HOTKEYS).all(|hotkey| hotkey.is_usable()));
    }

    #[test]
    fn png_is_the_default_format_and_each_format_names_its_extension() {
        assert_eq!(Settings::default().format, ImageFormat::Png);
        assert_eq!(IMAGE_FORMATS.map(ImageFormat::extension), ["png", "jpg"]);
    }

    #[test]
    fn hex_is_the_default_color_format_and_each_format_writes_the_color_its_own_way() {
        let orange = Color { red: 0xF9, green: 0x73, blue: 0x16 };

        assert_eq!(Settings::default().color_format, ColorFormat::Hex);

        assert_eq!(
            COLOR_FORMATS.map(|format| format.write(orange)),
            ["#F97316", "rgb(249, 115, 22)", "hsl(25, 95%, 53%)"]
        );
    }

    #[test]
    fn the_jpeg_quality_stays_between_its_lowest_and_highest_and_moves_in_steps_of_five() {
        assert_eq!(jpeg_quality(0), 10);
        assert_eq!(jpeg_quality(250), 100);
        assert_eq!(jpeg_quality(73), 73);
        assert_eq!(Slider::JpegQuality.nudged(90, 1), 95);
        assert_eq!(Slider::JpegQuality.nudged(98, 1), 100);
        assert_eq!(Slider::JpegQuality.nudged(12, -1), 10);
    }

    #[test]
    fn a_better_quality_draws_a_better_picture_at_the_rate_chosen() {
        const FULL_HD: Size = Size { width: 1920, height: 1080 };
        let choices = [(VideoQuality::Light, FrameRate::Fifteen), (VideoQuality::Normal, FrameRate::Thirty)];
        let sharp = (VideoQuality::Sharp, FrameRate::Thirty);
        let plans = [choices[0], choices[1], sharp].map(|(video_quality, video_rate)| {
            Settings { video_quality, video_rate, ..Settings::default() }.recording_plan(FULL_HD)
        });

        assert_eq!(Settings::default().video_quality, VideoQuality::Normal);
        assert_eq!(plans.map(|plan| plan.frames_per_second), [15, 30, 30]);
        assert_eq!(plans.map(|plan| plan.qualities), [[65, 60, 70], [75, 70, 85], [80, 75, 90]]);
        assert!(plans.iter().all(|plan| plan.seconds_between_whole_pictures == 3));
        assert!(plans.iter().all(|plan| !plan.is_doubled && plan.size == FULL_HD));
    }

    #[test]
    fn a_minute_weighs_by_the_area_the_quality_the_rate_and_the_sound() {
        const AREA: Size = Size { width: 1280, height: 720 };
        const FULL_HD: Size = Size { width: 1920, height: 1080 };
        let with = |video_quality, video_rate| Settings { video_quality, video_rate, ..Settings::default() };
        let by_quality = VIDEO_QUALITIES.map(|quality| with(quality, FrameRate::Thirty).megabytes_a_minute(AREA));
        let by_rate = FRAME_RATES.map(|rate| with(VideoQuality::Normal, rate).megabytes_a_minute(AREA));
        let silent = Settings {
            hears_computer: false,
            ..with(VideoQuality::Normal, FrameRate::Thirty)
        };

        assert_eq!(by_quality, [[2, 5], [2, 10], [5, 54]]);
        assert_eq!(by_rate, [[2, 8], [2, 10], [2, 15]]);
        assert_eq!(silent.megabytes_a_minute(AREA), [1, 9]);
        assert_eq!(Settings::default().megabytes_a_minute(FULL_HD), [5, 23]);
        assert_eq!(Settings::default().megabytes_a_minute(Size { width: 4, height: 4 }), [1, 2]);
    }

    #[test]
    fn the_frame_rate_is_chosen_apart_from_the_quality() {
        const AREA: Size = Size { width: 700, height: 400 };
        let plan_at = |video_rate| Settings { video_rate, ..Settings::default() }.recording_plan(AREA);
        let plans = FRAME_RATES.map(plan_at);

        assert_eq!(Settings::default().video_rate, FrameRate::Thirty);
        assert_eq!(plans.map(|plan| plan.frames_per_second), [15, 30, 60]);
        assert_eq!(plans[2].bitrate, 2 * plans[1].bitrate);
        assert_eq!(VIDEO_QUALITIES.map(FrameRate::from_before_the_choice).map(FrameRate::per_second), [15, 30, 30]);
    }

    #[test]
    fn a_sharp_recording_of_a_small_area_doubles_each_pixel_so_its_colors_stay_whole() {
        let sharp = Settings { video_quality: VideoQuality::Sharp, ..Settings::default() };
        let small = sharp.recording_plan(Size { width: 982, height: 444 });
        let is_doubled = |width, height| sharp.recording_plan(Size { width, height }).is_doubled;

        assert_eq!((small.size, small.is_doubled), (Size { width: 1964, height: 888 }, true));
        assert_eq!(small.bitrate, 1964 * 888 * 30 * 40 / 1_000);
        assert!(is_doubled(1280, 720) && is_doubled(2048, 200));
        assert!(!is_doubled(1282, 720) && !is_doubled(2050, 200) && !is_doubled(1920, 1080));
        assert!(!Settings::default().recording_plan(Size { width: 982, height: 444 }).is_doubled);
        assert!(!sharp.doubled_video_plan(small.size, 30).is_doubled);
        assert_eq!(sharp.doubled_video_plan(small.size, 30).bitrate, small.bitrate);
    }

    #[test]
    fn h265_spends_fewer_bits_and_mp4_h264_with_any_encoder_is_the_default() {
        const FULL_HD: Size = Size { width: 1920, height: 1080 };
        let h265 = Settings { video_format: VideoFormat::H265, ..Settings::default() }.recording_plan(FULL_HD);
        let h264 = Settings::default().recording_plan(FULL_HD);

        assert_eq!((h264.format, h264.encoder), (VideoFormat::H264, VideoEncoder::Automatic));
        assert_eq!(u64::from(h265.bitrate) * 100 / u64::from(h264.bitrate), 70);
        assert_eq!(Settings::default().recording_plan(Size { width: -4, height: 10 }).bitrate, 0);
    }

    #[test]
    fn av1_needs_the_graphics_card_so_with_the_processor_alone_the_recording_is_in_h264() {
        const FULL_HD: Size = Size { width: 1920, height: 1080 };
        let av1 = Settings { video_format: VideoFormat::Av1, ..Settings::default() };
        let by_the_processor = Settings { video_encoder: VideoEncoder::Processor, ..av1.clone() };
        let plans = [av1.recording_plan(FULL_HD), by_the_processor.recording_plan(FULL_HD)];

        assert_eq!(plans.map(|plan| plan.format), [VideoFormat::Av1, VideoFormat::H264]);
        assert_eq!([av1.megabytes_a_minute(FULL_HD), by_the_processor.megabytes_a_minute(FULL_HD)], [[4, 8], [5, 23]]);
    }

    #[test]
    fn a_name_left_empty_falls_back_to_the_app_name() {
        assert_eq!(file_name("  . ", MOMENT), FALLBACK_FILE_NAME);
    }

    #[test]
    fn a_smaller_copy_keeps_its_size_and_aims_at_a_share_of_the_original_always_in_h264() {
        let settings = Settings {
            video_format: VideoFormat::H265,
            smaller_share: 50,
            ..Settings::default()
        };
        let size = Size { width: 1920, height: 1080 };
        let original = |bytes, seconds, has_sound| Original { bytes, length: Duration::from_secs(seconds), has_sound };
        let plan = settings.smaller_video_plan(size, 30, (original(24_000_000, 48, false), 60));
        let tiny = settings.smaller_video_plan(size, 15, (original(1_000, 60, true), 60));
        let with_sound = settings.smaller_video_plan(size, 30, (original(24_000_000, 48, true), 60));

        assert_eq!((plan.size, plan.frames_per_second, plan.format), (size, 30, VideoFormat::H264));
        assert_eq!((plan.qualities, plan.seconds_between_whole_pictures), ([60; 3], 10));
        assert_eq!(plan.bitrate, 2_000_000);
        assert_eq!(tiny.bitrate, 32_000);
        assert_eq!(with_sound.bitrate, 2_000_000 - SMALLER_SOUND_BITRATE);
        assert_eq!(Settings::default().smaller_share, 50);
        assert_eq!(smaller_bytes(24_300_000, 60), 14_580_000);
    }

    #[test]
    fn each_slider_stays_inside_its_range_and_moves_in_steps_of_five() {
        let mut settings = Settings::default();

        assert_eq!([Slider::SmallerShare.clamped(0), Slider::SmallerShare.clamped(95)], [10, 90]);
        assert_eq!(Slider::SmallerShare.nudged(60, -2), 50);
        *Slider::SmallerShare.value_in(&mut settings) = 40;
        assert_eq!(settings.smaller_share, 40);
        assert!(!settings.is_default(Field::SmallerShare));
        assert_eq!(settings.with_default(Field::SmallerShare).smaller_share, 50);
    }
}
