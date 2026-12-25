use std::rc::Rc;

use super::{
    chrome::{ChromeText, ItemText, Label, OptionsTitle, TIP_GAP},
    ports::TextMeasure,
    private_spots::{DataSearch, HIDING},
    tips::{name_and_key, tip_text},
};
use crate::domain::{
    drawing_sizes::{LENS, preset_thickness},
    geometry::{Point, Rect, Scale, Size},
    styles::TOOL_ORDER,
    texts::Texts,
    toolbar::{
        self, Anchor, BarLook, Button, Contents, EFFECTS, Floating, LastChoices, Layout, Metrics, Options, OptionsEnd,
        Place, Placement, Subject,
    },
};

const BUTTON: i32 = 30;
const OPTION: i32 = 28;
const SWATCH: i32 = 28;
const GROUP_GAP: i32 = 9;
const OPTION_GAP: i32 = 15;
const TITLE_GAP: i32 = 8;
const PADDING: i32 = 3;
const OPTIONS_HEIGHT: i32 = 34;
const OPTIONS_LEFT: i32 = 5;
const OPTIONS_RIGHT: i32 = 7;
const DIVIDER: Size = Size { width: 1, height: 18 };
const DISTANCE: i32 = 10;
const COLUMN_TITLE_HEIGHT: f32 = 11.5;
const TEXT_HEIGHT: i32 = 12;
const WORD_PADDING: i32 = 9;
const KEY_GAP: i32 = 6;
const KEY_WIDTH: i32 = 22;
const KEY_HEIGHT: i32 = 18;
const MOST_DATA_COUNTED: DataSearch = DataSearch::Found(88);

pub struct Bar {
    scale: Scale,
    measure: Rc<dyn TextMeasure>,
    texts: &'static Texts,
    metrics: Metrics,
    placement: Box<dyn Placement>,
}

impl Bar {
    pub fn new(scale: Scale, text: &ChromeText) -> Bar {
        let words = |button: Button| {
            let (name, _) = name_and_key(tip_text(button, text.texts));

            text.measure.measure(name, scale.px(TEXT_HEIGHT)).width
        };

        let metrics = Metrics {
            button: scale.px(BUTTON),
            option: scale.px(OPTION),
            color: scale.px(SWATCH),
            size: scale.px(SWATCH),
            effects: EFFECTS.map(|effect| words(Button::Variant(effect)) + 2 * scale.px(WORD_PADDING)),
            group_gap: scale.px(GROUP_GAP),
            option_gap: scale.px(OPTION_GAP),
            title_gap: scale.px(TITLE_GAP),
            padding: scale.px(PADDING),
            options_height: scale.px(OPTIONS_HEIGHT),
            options_left: scale.px(OPTIONS_LEFT),
            options_right: scale.px(OPTIONS_RIGHT),
            least_width: 0,
            divider: Size {
                width: scale.px(DIVIDER.width),
                height: scale.px(DIVIDER.height),
            },
            distance: scale.px(DISTANCE),
        };

        let bar = Bar {
            scale,
            measure: Rc::clone(&text.measure),
            texts: text.texts,
            metrics,
            placement: Box::new(Floating),
        };

        bar.settled()
    }

    pub fn at(self, placement: Box<dyn Placement>) -> Bar {
        Bar { placement, ..self }.settled()
    }

    fn settled(self) -> Bar {
        let loose = Bar { metrics: Metrics { least_width: 0, ..self.metrics }, ..self };
        let least_width = loose.widest();

        Bar { metrics: Metrics { least_width, ..loose.metrics }, ..loose }
    }

    fn widest(&self) -> i32 {
        let subjects =
            TOOL_ORDER.into_iter().flat_map(|tool| [false, true].map(|is_picked| Subject { tool, is_picked }));
        let contents = subjects.map(|subject| self.contents(LastChoices::default(), Some(subject)));
        let in_hand = Subject { tool: HIDING, is_picked: false };
        let hiding = self.contents_about_data(MOST_DATA_COUNTED, LastChoices::default(), in_hand);

        contents.chain([hiding]).map(|contents| toolbar::width_of(&contents, &self.metrics)).max().unwrap_or_default()
    }

    pub fn offers(&self, button: Button) -> bool {
        self.placement.endings().concat().contains(&button)
    }

    pub fn look(&self) -> BarLook {
        self.placement.look()
    }

    pub fn layout(&self, choices: LastChoices, subject: Option<Subject>, place: &Place) -> Layout {
        self.placement.layout(&self.contents(choices, subject), place, &self.metrics)
    }

    pub fn layout_about_data(
        &self,
        search: DataSearch,
        choices: LastChoices,
        subject: Subject,
        place: &Place,
    ) -> Layout {
        self.placement.layout(&self.contents_about_data(search, choices, subject), place, &self.metrics)
    }

    pub fn reach(&self, place: &Place) -> Rect {
        self.placement.reach(&self.contents(LastChoices::default(), None), place, &self.metrics)
    }

    pub fn tip_origin(&self, anchor: Anchor, tip: Size, bounds: Rect) -> Point {
        self.placement.tip_origin(anchor, tip, self.scale.px(TIP_GAP), bounds)
    }

    pub fn notice_origin(&self, beside: Rect, notice: Size, bounds: Rect) -> Point {
        self.placement.notice_origin(beside, notice, self.scale.px(TIP_GAP), bounds)
    }

    pub fn title(&self, subject: Subject, area: Rect) -> OptionsTitle {
        if self.look() == BarLook::Column {
            let text_height = self.scale.nearest_px(COLUMN_TITLE_HEIGHT);
            let text = self.texts.strip.seam;
            let left = area.left + (area.width() - self.measure.measure(text, text_height).width) / 2;
            let name = Label { text: text.into(), area: Rect { left, ..area }, text_height };

            return OptionsTitle { name, key: None };
        }

        let (name, key) = self.name_and_key(subject);
        let text_height = self.scale.px(TEXT_HEIGHT);
        let name_area = Rect { right: area.left + self.width_of(name), ..area };
        let key_height = self.scale.px(KEY_HEIGHT);
        let key_top = area.top + (area.height() - key_height) / 2;
        let key_area = Rect {
            left: area.right - self.scale.px(KEY_WIDTH),
            top: key_top,
            right: area.right,
            bottom: key_top + key_height,
        };
        let label = |text: &str, area| Label { text: text.into(), area, text_height };

        OptionsTitle {
            name: label(name, name_area),
            key: key.map(|key| label(key, key_area)),
        }
    }

    pub fn text_on(&self, button: Button) -> Option<ItemText> {
        let words = match button {
            Button::Variant(tool) if EFFECTS.contains(&tool) => name_and_key(tip_text(button, self.texts)).0.into(),
            Button::Zoom(index) => format!("{}×", preset_thickness(LENS, index)?),
            _ => return None,
        };

        self.written_on(button, words)
    }

    fn written_on(&self, button: Button, words: String) -> Option<ItemText> {
        let height = self.scale.px(self.placement.word_height(button));

        self.placement.phrased(button, words).map(|words| ItemText { words, height })
    }

    fn contents(&self, choices: LastChoices, subject: Option<Subject>) -> Contents {
        let options = subject.map(|subject| Options {
            at_the_end: OptionsEnd::Title,
            end_width: self.title_width(subject),
            slots: toolbar::option_slots(subject),
        });

        Contents {
            tools: toolbar::tool_groups(choices),
            endings: self.placement.endings().iter().map(|group| group.to_vec()).collect(),
            options,
        }
    }

    fn contents_about_data(&self, search: DataSearch, choices: LastChoices, subject: Subject) -> Contents {
        let options = Options {
            at_the_end: OptionsEnd::Button(search.button()),
            end_width: self.width_of(&self.words_about_data(search)) + 2 * self.scale.px(WORD_PADDING),
            slots: toolbar::option_slots(subject),
        };

        Contents {
            options: Some(options),
            ..self.contents(choices, Some(subject))
        }
    }

    pub fn text_about_data(&self, search: DataSearch) -> Option<ItemText> {
        self.written_on(search.button(), self.words_about_data(search))
    }

    fn words_about_data(&self, search: DataSearch) -> String {
        match search {
            DataSearch::Ready => self.texts.private_data.find.into(),
            DataSearch::Reading => self.texts.private_data.finding.into(),
            DataSearch::Found(1) => self.texts.hide_one.into(),
            DataSearch::Found(data) => format!("{} {data} {}", self.texts.hide_all[0], self.texts.hide_all[1]),
        }
    }

    fn title_width(&self, subject: Subject) -> i32 {
        let (name, key) = self.name_and_key(subject);
        let beside_name = self.scale.px(KEY_GAP) + self.scale.px(KEY_WIDTH);

        self.width_of(name) + key.map_or(0, |_| beside_name)
    }

    fn name_and_key(&self, subject: Subject) -> (&'static str, Option<&'static str>) {
        let (name, key) = name_and_key(tip_text(Button::Tool(subject.tool), self.texts));

        (name, key.filter(|_| !subject.is_picked))
    }

    fn width_of(&self, text: &str) -> i32 {
        self.measure.measure(text, self.scale.px(TEXT_HEIGHT)).width
    }
}
