use super::{
    chrome::{LABEL_TEXT_HEIGHT, Label},
    ports::TextMeasure,
    session::Ending,
};
use crate::domain::{
    code_content::CodeContent,
    geometry::{Point, Rect, Scale, Size},
    links::{Doubt, Link},
    texts::{OTHER_PLACEHOLDER, PLACEHOLDER, Texts},
};

const HEIGHT: i32 = 36;
const DOUBTFUL_HEIGHT: i32 = 48;
const START: i32 = 12;
const END: i32 = 5;
const GAP: i32 = 8;
const ICON: i32 = 16;
const LINES_GAP: i32 = 2;
const BUTTON_PADDING: i32 = 12;
const WIDEST_TEXT: i32 = 236;
const MOST_LETTERS: usize = 120;
const CUT: &str = "…";
const BEFORE_THE_VALUE: &str = " · ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeAction {
    Open,
    Copy,
}

impl CodeAction {
    pub fn ending(self) -> Ending {
        match self {
            CodeAction::Open => Ending::OpenLink,
            CodeAction::Copy => Ending::CopyCode,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipKind {
    Link,
    Doubtful,
    Payment,
    Text,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChipButton {
    pub action: CodeAction,
    pub label: Label,
    pub is_primary: bool,
    pub is_hovered: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CodeChip {
    pub kind: ChipKind,
    pub panel: Rect,
    pub icon: Rect,
    pub name: Label,
    pub rest: Label,
    pub doubt: Option<Label>,
    pub buttons: Vec<ChipButton>,
}

pub struct ChipLook<'a> {
    pub scale: Scale,
    pub plain: &'a dyn TextMeasure,
    pub strong: &'a dyn TextMeasure,
    pub texts: &'static Texts,
}

struct Words {
    kind: ChipKind,
    name: String,
    rest: String,
    doubt: Option<String>,
    buttons: Vec<(CodeAction, &'static str, bool)>,
}

impl CodeChip {
    pub fn hovering(mut self, action: Option<CodeAction>) -> CodeChip {
        self.buttons.iter_mut().for_each(|button| button.is_hovered = action == Some(button.action));

        self
    }

    pub fn action_at(&self, at: Point) -> Option<CodeAction> {
        self.buttons.iter().find(|button| button.label.area.contains(at)).map(|button| button.action)
    }

    pub fn placed(self, code: Rect, stage: Rect, taken: &[Rect], gap: i32) -> CodeChip {
        let Size { width, height } = self.panel.size();
        let left = (code.center().x - width / 2).min(stage.right - gap - width).max(stage.left + gap);
        let at = |top: i32| Rect::sized(Point { x: left, y: top }, Size { width, height });
        let [below, above, over] = [code.bottom + gap, code.top - gap - height, code.bottom - gap - height].map(at);
        let is_free = |place: &Rect| {
            place.union(stage) == stage && taken.iter().all(|taken| taken.intersection(*place).is_none())
        };
        let place = [below, above].into_iter().find(is_free).unwrap_or(over);

        self.moved(place.origin())
    }

    fn moved(self, by: Point) -> CodeChip {
        let moved = |label: Label| Label { area: label.area.translated(by), ..label };

        CodeChip {
            panel: self.panel.translated(by),
            icon: self.icon.translated(by),
            name: moved(self.name),
            rest: moved(self.rest),
            doubt: self.doubt.map(moved),
            buttons: self
                .buttons
                .into_iter()
                .map(|button| ChipButton { label: moved(button.label), ..button })
                .collect(),
            ..self
        }
    }
}

impl ChipLook<'_> {
    pub fn chip(&self, content: &CodeContent) -> CodeChip {
        let words = self.words(content);
        let height = self.scale.px([HEIGHT, DOUBTFUL_HEIGHT][usize::from(words.doubt.is_some())]);
        let icon = self.scale.px(ICON);
        let left = self.scale.px(START) + icon + self.scale.px(GAP);
        let lines = 1 + i32::from(words.doubt.is_some());
        let line = self.plain.measure(CUT, self.text_height()).height;
        let top = (height - lines * line - (lines - 1) * self.scale.px(LINES_GAP)) / 2;
        let name = self.label(words.name, self.strong, Point { x: left, y: top });
        let rest = self.label(words.rest, self.plain, Point { x: name.area.right, y: top });
        let below = Point { x: left, y: top + line + self.scale.px(LINES_GAP) };
        let doubt = words.doubt.map(|doubt| self.label(doubt, self.plain, below));
        let texts_end = doubt.as_ref().map_or(rest.area.right, |doubt| doubt.area.right.max(rest.area.right));
        let buttons = self.buttons(&words.buttons, Point { x: texts_end, y: height / 2 });
        let end = buttons.last().map_or(texts_end, |button| button.label.area.right) + self.scale.px(END);
        let corner = Point { x: self.scale.px(START), y: (height - icon) / 2 };

        CodeChip {
            kind: words.kind,
            panel: Rect::sized(Point::default(), Size { width: end, height }),
            icon: Rect::sized(corner, Size { width: icon, height: icon }),
            name,
            rest,
            doubt,
            buttons,
        }
    }

    fn buttons(&self, buttons: &[(CodeAction, &'static str, bool)], after: Point) -> Vec<ChipButton> {
        let mut left = after.x;
        let height = self.scale.px(HEIGHT) - 2 * self.scale.px(END);

        let placed = |(action, words, is_primary): &(CodeAction, &'static str, bool)| {
            let width = self.plain.measure(words, self.text_height()).width + 2 * self.scale.px(BUTTON_PADDING);
            let corner = Point { x: left + self.scale.px(GAP), y: after.y - height / 2 };
            let area = Rect::sized(corner, Size { width, height });
            left = area.right;

            ChipButton {
                action: *action,
                label: Label { text: (*words).into(), area, text_height: self.text_height() },
                is_primary: *is_primary,
                is_hovered: false,
            }
        };

        buttons.iter().map(placed).collect()
    }

    fn label(&self, text: String, measure: &dyn TextMeasure, corner: Point) -> Label {
        let size = measure.measure(&text, self.text_height());

        Label {
            text,
            area: Rect::sized(corner, size),
            text_height: self.text_height(),
        }
    }

    fn text_height(&self) -> i32 {
        self.scale.px(LABEL_TEXT_HEIGHT)
    }

    fn words(&self, content: &CodeContent) -> Words {
        let room = self.scale.px(WIDEST_TEXT);
        let texts = &self.texts.codes;

        match content {
            CodeContent::Link(link) => self.words_of_a_link(link, room),
            CodeContent::Payment(payment) => {
                let value = payment.value(self.texts.decimal_mark);
                let rest = value.map(|value| format!("{BEFORE_THE_VALUE}{value}")).unwrap_or_default();

                Words {
                    kind: ChipKind::Payment,
                    name: self.cut(&payment.payee, room - self.width(&rest, self.plain), self.strong),
                    rest,
                    doubt: None,
                    buttons: vec![(CodeAction::Copy, texts.copy_payment, true)],
                }
            }
            CodeContent::Text(text) => Words {
                kind: ChipKind::Text,
                name: self.cut(text, room, self.strong),
                rest: String::new(),
                doubt: None,
                buttons: vec![(CodeAction::Copy, texts.copy, true)],
            },
        }
    }

    fn words_of_a_link(&self, link: &Link, room: i32) -> Words {
        let texts = &self.texts.codes;
        let name = self.cut_at_the_start(&link.host, room, self.strong);
        let rest = self.cut(&link.rest, room - self.width(&name, self.strong), self.plain);
        let doubt = link.doubt.as_ref().map(|doubt| self.doubt_in_words(doubt));
        let [open, copy] = [(CodeAction::Open, texts.open, true), (CodeAction::Copy, texts.copy, false)];

        match doubt {
            None => Words {
                kind: ChipKind::Link,
                name,
                rest,
                doubt,
                buttons: vec![open, copy],
            },
            Some(_) => {
                let anyway = (CodeAction::Open, texts.open_anyway, false);

                Words {
                    kind: ChipKind::Doubtful,
                    name,
                    rest,
                    doubt,
                    buttons: vec![copy, anyway],
                }
            }
        }
    }

    fn doubt_in_words(&self, doubt: &Doubt) -> String {
        let texts = &self.texts.codes;
        let room = self.scale.px(WIDEST_TEXT) / 2;

        match doubt {
            Doubt::MixedLetters => texts.mixed_letters.into(),
            Doubt::OnlyANumber => texts.only_a_number.into(),
            Doubt::OtherSite { opens, shows } => {
                let [opens, shows] = [opens, shows].map(|site| self.cut_at_the_start(site, room, self.plain));

                texts.other_site.replace(PLACEHOLDER, &opens).replace(OTHER_PLACEHOLDER, &shows)
            }
        }
    }

    fn width(&self, text: &str, measure: &dyn TextMeasure) -> i32 {
        measure.measure(text, self.text_height()).width
    }

    fn cut(&self, text: &str, room: i32, measure: &dyn TextMeasure) -> String {
        let letters: Vec<char> = text.chars().take(MOST_LETTERS).collect();
        let first = |count: usize| letters[..count].iter().collect::<String>() + CUT;

        self.fitting(text, letters.len(), room, (measure, &first))
    }

    fn cut_at_the_start(&self, text: &str, room: i32, measure: &dyn TextMeasure) -> String {
        let letters: Vec<char> = text.chars().collect();
        let last = |count: usize| CUT.to_owned() + &letters[letters.len() - count..].iter().collect::<String>();

        self.fitting(text, letters.len().min(MOST_LETTERS), room, (measure, &last))
    }

    fn fitting(
        &self,
        text: &str,
        most: usize,
        room: i32,
        (measure, cut_to): (&dyn TextMeasure, &dyn Fn(usize) -> String),
    ) -> String {
        if text.len() <= MOST_LETTERS && self.width(text, measure) <= room {
            return text.into();
        }

        let counts: Vec<usize> = (1..=most).collect();
        let kept = counts.partition_point(|count| self.width(&cut_to(*count), measure) <= room);

        if kept == 0 { String::new() } else { cut_to(kept) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::texts::PORTUGUESE;

    const PIX: &str = "00020126580014br.gov.bcb.pix0136123e4567-e12b-12d3-a456-426655440000520400005303986540525.005802BR5913Padaria Teste6009SAO PAULO62070503***6304ABCD";
    const LETTER: i32 = 6;
    const MARGIN: i32 = 8;

    struct SixAndSixteen;

    impl TextMeasure for SixAndSixteen {
        fn measure(&self, text: &str, _height: i32) -> Size {
            Size { width: text.chars().count() as i32 * LETTER, height: 16 }
        }
    }

    fn chip(text: &str) -> CodeChip {
        let measure = SixAndSixteen;
        let look = ChipLook {
            scale: Scale::from_dpi(96),
            plain: &measure,
            strong: &measure,
            texts: &PORTUGUESE,
        };

        look.chip(&CodeContent::of(text))
    }

    fn told(chip: &CodeChip) -> (&str, &str, Option<&str>) {
        (&chip.name.text, &chip.rest.text, chip.doubt.as_ref().map(|doubt| doubt.text.as_str()))
    }

    fn buttons(chip: &CodeChip) -> Vec<(&str, bool)> {
        chip.buttons.iter().map(|button| (button.label.text.as_str(), button.is_primary)).collect()
    }

    #[test]
    fn a_link_shows_its_site_and_offers_to_open_it_first() {
        let chip = chip("https://exemplo.com/cardapio");

        assert_eq!(told(&chip), ("exemplo.com", "/cardapio", None));
        assert_eq!(buttons(&chip), [("Abrir", true), ("Copiar", false)]);
        assert_eq!(chip.panel.height(), HEIGHT);
        assert_eq!(chip.rest.area.left, chip.name.area.right);
    }

    #[test]
    fn a_doubtful_link_says_why_and_opening_it_is_the_last_choice() {
        let told_of = |address: &str| told(&chip(address)).2.map(str::to_owned);
        let doubtful = chip("https://exemplo.net/banco-teste.com/entrar");

        assert_eq!(told(&doubtful).2, Some("Abre exemplo.net, não banco-teste.com"));
        assert_eq!(buttons(&doubtful), [("Copiar", false), ("Abrir mesmo assim", false)]);
        assert_eq!((doubtful.kind, doubtful.panel.height()), (ChipKind::Doubtful, DOUBTFUL_HEIGHT));
        assert_eq!(told_of("https://ex\u{435}mplo.com/"), Some("O nome mistura letras de outro alfabeto".into()));
        assert_eq!(told_of("http://203.0.113.7/entrar"), Some("Só um número, sem nome de site".into()));
    }

    #[test]
    fn a_site_too_long_keeps_its_end_which_says_where_the_link_goes() {
        let long = format!("https://{}.exemplo.net/entrar", "banco.".repeat(12).trim_end_matches('.'));
        let chip = chip(&long);

        assert!(chip.name.text.starts_with(CUT) && chip.name.text.ends_with(".exemplo.net"), "{}", chip.name.text);
        assert!(chip.name.area.width() <= WIDEST_TEXT);
    }

    #[test]
    fn a_long_address_or_text_is_cut_at_its_end_to_fit() {
        let link = chip(&format!("https://exemplo.com/{}", "a".repeat(400)));
        let text = chip(&"Mesa 12, sala dos fundos. ".repeat(40));

        assert!(link.rest.text.ends_with(CUT) && text.name.text.ends_with(CUT));
        assert!(link.rest.area.right - link.name.area.left <= WIDEST_TEXT);
        assert!(text.name.area.width() <= WIDEST_TEXT);
        assert_eq!(buttons(&text), [("Copiar", true)]);
    }

    #[test]
    fn a_pix_says_who_receives_and_never_cuts_the_value() {
        let long = PIX.replace("5913Padaria Teste", &format!("5950{}", "Padaria ".repeat(7).split_at(50).0));

        assert_eq!(told(&chip(PIX)), ("Padaria Teste", " · R$ 25,00", None));
        assert_eq!(buttons(&chip(PIX)), [("Copiar código", true)]);
        assert_eq!(chip(&long).rest.text, " · R$ 25,00");
        assert!(chip(&long).name.text.ends_with(CUT));
    }

    #[test]
    fn the_chip_goes_under_the_code_then_above_it_then_over_it() {
        let stage = Rect { left: 0, top: 0, right: 1000, bottom: 600 };
        let place = |code: Rect, taken: &[Rect]| chip("https://exemplo.com").placed(code, stage, taken, MARGIN).panel;
        let code = Rect { left: 400, top: 200, right: 600, bottom: 400 };
        let toolbar = Rect { left: 0, top: 420, right: 1000, bottom: 460 };
        let label = Rect { left: 0, top: 170, right: 1000, bottom: 190 };

        assert_eq!(place(code, &[]).top, 408);
        assert_eq!(place(code, &[toolbar]).bottom, 192);
        assert_eq!(place(code, &[toolbar, label]).bottom, 392);
        assert_eq!(place(code.translated(Point { x: 0, y: 190 }), &[]).bottom, 382);
        assert_eq!(place(code.translated(Point { x: 395, y: 0 }), &[]).right, 992);
        assert_eq!(place(code.translated(Point { x: -400, y: 0 }), &[]).left, 8);
        assert!((place(code, &[]).center().x - code.center().x).abs() <= 1);
    }

    #[test]
    fn a_press_finds_the_button_under_it_also_after_the_chip_moved() {
        let stage = Rect { left: 0, top: 0, right: 1000, bottom: 600 };
        let code = Rect { left: 400, top: 200, right: 600, bottom: 400 };
        let chip = chip("https://exemplo.com").placed(code, stage, &[], MARGIN);
        let actions = chip.buttons.iter().map(|button| chip.action_at(button.label.area.center()));

        assert_eq!(actions.collect::<Vec<_>>(), [Some(CodeAction::Open), Some(CodeAction::Copy)]);
        assert_eq!(chip.action_at(chip.icon.center()), None);
        assert!(chip.buttons.iter().all(|button| button.label.area.union(chip.panel) == chip.panel));
    }
}
