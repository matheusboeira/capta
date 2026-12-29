use super::{
    page::{BUTTON_TEXT, Control, HAIRLINE, Look, Page, RowButton, TITLE_HEIGHT, TextStyle, Words},
    ports::ReaderInstaller,
    settings_page::GAP,
};
use crate::domain::{
    geometry::{Rect, Size},
    reader_parts::{PartStatus, READER, READER_PARTS, ReaderPart},
    texts::{PLACEHOLDER, ReaderTexts},
};

const READER_ROW: i32 = 92;
const EXTRA_ROW: i32 = 54;
const READY_MARK: i32 = 15;
const READY_GAP: i32 = 6;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Access {
    Free,
    Waiting,
    NeedsReader,
}

struct PartRow {
    index: usize,
    part: &'static ReaderPart,
    status: PartStatus,
    access: Access,
}

impl PartRow {
    fn hint(&self, texts: &ReaderTexts) -> (String, TextStyle) {
        let plain = |hint: &str| (hint.to_owned(), TextStyle::Hint);

        match (self.access, self.status) {
            (Access::NeedsReader, _) => plain(texts.needs_reader),
            (_, PartStatus::Downloading(percent)) => (progress(percent, texts), TextStyle::Progress),
            (_, PartStatus::NotDownloaded) => (texts.not_downloaded.into(), TextStyle::Warning),
            (_, PartStatus::NotRemoved) => (texts.not_removed.into(), TextStyle::Warning),
            (_, PartStatus::Installed) => plain(texts.installed),
            (Access::Waiting, PartStatus::Missing) => plain(texts.waits),
            (Access::Free, PartStatus::Missing) => plain(texts.missing),
        }
    }

    fn button(&self, texts: &ReaderTexts) -> RowButton {
        let label = match self.status {
            PartStatus::Missing | PartStatus::NotDownloaded => {
                texts.download.replace(PLACEHOLDER, &self.part.megabytes().to_string())
            }
            PartStatus::Downloading(_) => texts.cancel.into(),
            PartStatus::Installed | PartStatus::NotRemoved => texts.remove.into(),
        };

        RowButton {
            look: Look::Button(label),
            control: (self.access == Access::Free).then_some(Control::ReaderPart(self.index)),
        }
    }
}

fn progress(percent: u8, texts: &ReaderTexts) -> String {
    texts.downloading.replace(PLACEHOLDER, &percent.to_string())
}

pub fn press(installer: &dyn ReaderInstaller, part: usize) {
    let Some(status) = installer.statuses().get(part).copied() else {
        return;
    };

    match status {
        PartStatus::Missing | PartStatus::NotDownloaded => installer.download(part),
        _ if part == READER => {}
        PartStatus::Downloading(_) => installer.cancel(),
        PartStatus::Installed | PartStatus::NotRemoved => installer.remove(part),
    }
}

pub fn bring_the_reader(installer: &dyn ReaderInstaller) -> bool {
    press(installer, READER);

    installer.statuses().get(READER).is_some_and(|status| !status.is_installed())
}

fn rows_of(statuses: &[PartStatus]) -> Vec<PartRow> {
    let has_reader = statuses.get(READER).is_some_and(|reader| reader.is_installed());
    let is_busy = statuses.iter().any(|status| status.is_downloading());

    let access = |index: usize, status: PartStatus| {
        if index != READER && !has_reader {
            return Access::NeedsReader;
        }

        [Access::Free, Access::Waiting][usize::from(is_busy && !status.is_downloading())]
    };

    let parts = READER_PARTS.iter().zip(statuses.iter().copied()).enumerate();

    parts.map(|(index, (part, status))| PartRow { index, part, status, access: access(index, status) }).collect()
}

impl Page<'_> {
    pub(super) fn reader(&mut self, top: i32, statuses: &[PartStatus], texts: &ReaderTexts) {
        let rows = rows_of(statuses);

        let Some((reader, extras)) = rows.split_first() else {
            return;
        };

        let card = self.rows(top, &[READER_ROW]);
        self.reader_row(card.rows[0], reader, texts);

        if extras.is_empty() {
            return;
        }

        let heights = vec![EXTRA_ROW; extras.len()];
        let group = self.group(self.after_a_space(card.card, GAP), texts.extras_group, &heights);

        for (row, extra) in group.rows.iter().zip(extras) {
            let (hint, style) = extra.hint(texts);
            let words = [hint.as_str()];
            let words = Words::new(extra.part.name(self.settings.language), &words).styled(style);
            self.row_with_button(*row, &words, extra.button(texts));
        }
    }

    fn reader_row(&mut self, row: Rect, reader: &PartRow, texts: &ReaderTexts) {
        let words = Words::new(reader.part.name(self.settings.language), &texts.hint);

        match reader.status {
            PartStatus::Missing => {
                self.row_with_button(row, &words, reader.button(texts));
            }
            PartStatus::NotDownloaded => {
                let failed = Words { hints: vec![texts.not_downloaded], ..words };
                self.row_with_button(row, &failed.styled(TextStyle::Warning), reader.button(texts));
            }
            PartStatus::Downloading(percent) => {
                let state = self.state(row, &progress(percent, texts), TextStyle::Progress);
                self.words_beside(state, row, &words);
            }
            PartStatus::Installed | PartStatus::NotRemoved => {
                let state = self.ready(row, texts);
                self.words_beside(state, row, &words);
            }
        }
    }

    fn state(&mut self, row: Rect, text: &str, style: TextStyle) -> Rect {
        let width = self.width_of(text, BUTTON_TEXT) + self.px(HAIRLINE);
        let area = self.trailing(row, Size { width, height: self.px(TITLE_HEIGHT) });
        self.text(area, text, style);

        area
    }

    fn ready(&mut self, row: Rect, texts: &ReaderTexts) -> Rect {
        let words = self.state(row, texts.ready, TextStyle::Ready);
        let side = self.px(READY_MARK);
        let right = words.left - self.px(READY_GAP);
        let top = words.top + (words.height() - side) / 2;
        let mark = Rect { left: right - side, top, right, bottom: top + side };
        self.add(mark, Look::ReadyMark, None);

        Rect { left: mark.left, ..words }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::{
        application::{
            page::{Piece, Tab, area_of, controls},
            ports::TextMeasure,
            settings_page::{About, PageState, client_size, pieces},
            update::Installation,
        },
        domain::{
            geometry::{Scale, Size},
            release::UpdateStatus,
            settings::{Settings, Startup},
            texts::PORTUGUESE,
        },
    };

    const FIRST_EXTRA: usize = 1;
    const STANDARD_DPI: i32 = 96;

    struct SixPixelsPerCharacter;

    impl TextMeasure for SixPixelsPerCharacter {
        fn measure(&self, text: &str, height: i32) -> Size {
            Size { width: 6 * text.chars().count() as i32, height }
        }
    }

    fn page_with(statuses: &[PartStatus]) -> Vec<Piece> {
        let state = PageState {
            tab: Tab::Text,
            settings: &Settings::default(),
            startup: Startup::On,
            asking: None,
            kept_copies: 0,
            folder: "",
            video_folder: "",
            preview: "",
            hotkeys: &Default::default(),
            recording: None,
            wants_a_modifier: false,
            taken: Default::default(),
            update: UpdateStatus::Unknown,
            installation: Installation::Idle,
            about: &About::default(),
            reader: statuses,
            card: None,
        };

        pieces(&state, &PORTUGUESE, Scale::from_dpi(STANDARD_DPI), &SixPixelsPerCharacter)
    }

    fn every_part(status: PartStatus) -> Vec<PartStatus> {
        vec![status; READER_PARTS.len()]
    }

    fn every_part_but(part: usize, status: PartStatus, others: PartStatus) -> Vec<PartStatus> {
        let mut statuses = every_part(others);
        statuses[part] = status;

        statuses
    }

    fn download_of_the_reader() -> Look {
        Look::Button(format!("Baixar ({} MB)", READER_PARTS[READER].megabytes()))
    }

    fn part_controls(page: &[Piece]) -> Vec<usize> {
        let part = |control: Control| match control {
            Control::ReaderPart(index) => Some(index),
            _ => None,
        };

        controls(page).into_iter().filter_map(part).collect()
    }

    fn label_of(page: &[Piece], part: usize) -> &Look {
        &page.iter().find(|piece| piece.control == Some(Control::ReaderPart(part))).unwrap().look
    }

    fn texts_in(page: &[Piece], wanted: &str, style: TextStyle) -> Vec<Rect> {
        let look = Look::Text(wanted.into(), style);

        page.iter().filter(|piece| piece.look == look).map(|piece| piece.area).collect()
    }

    fn veils(page: &[Piece]) -> Vec<Rect> {
        page.iter().filter(|piece| piece.look == Look::Veil).map(|piece| piece.area).collect()
    }

    #[test]
    fn without_the_reader_only_its_button_answers_and_every_extra_is_dimmed() {
        let page = page_with(&every_part(PartStatus::Missing));
        let extras = READER_PARTS.len() - FIRST_EXTRA;

        assert_eq!(part_controls(&page), [READER]);
        assert_eq!(label_of(&page, READER), &download_of_the_reader());
        assert_eq!(veils(&page).len(), extras);
        assert_eq!(texts_in(&page, PORTUGUESE.reader.needs_reader, TextStyle::Hint).len(), extras);
    }

    #[test]
    fn once_the_reader_is_there_it_stays_and_every_extra_can_be_downloaded() {
        let page = page_with(&every_part_but(READER, PartStatus::Installed, PartStatus::Missing));
        let ready = texts_in(&page, PORTUGUESE.reader.ready, TextStyle::Ready)[0];
        let mark = page.iter().find(|piece| piece.look == Look::ReadyMark).unwrap().area;

        assert_eq!(part_controls(&page), (FIRST_EXTRA..READER_PARTS.len()).collect::<Vec<_>>());
        assert!(mark.right < ready.left && (mark.top + mark.bottom - ready.top - ready.bottom).abs() <= 1);
        assert!(matches!(label_of(&page, FIRST_EXTRA), Look::Button(label) if label.starts_with("Baixar (")));
        assert!(veils(&page).is_empty());
    }

    #[test]
    fn while_a_part_downloads_only_its_button_answers_and_the_others_say_they_wait() {
        let mut statuses = every_part_but(FIRST_EXTRA, PartStatus::Downloading(43), PartStatus::Missing);
        statuses[READER] = PartStatus::Installed;
        let page = page_with(&statuses);
        let others = READER_PARTS.len() - 2;

        assert_eq!(part_controls(&page), [FIRST_EXTRA]);
        assert_eq!(label_of(&page, FIRST_EXTRA), &Look::Button("Cancelar".into()));
        assert_eq!(texts_in(&page, "Baixando, 43%", TextStyle::Progress).len(), 1);
        assert_eq!(texts_in(&page, "Espera o outro download terminar", TextStyle::Hint).len(), others);
        assert_eq!(veils(&page).len(), others);
    }

    #[test]
    fn the_download_of_the_reader_shows_how_far_it_is_and_cannot_be_stopped() {
        let page = page_with(&every_part_but(READER, PartStatus::Downloading(43), PartStatus::Missing));
        let progress = texts_in(&page, "Baixando, 43%", TextStyle::Progress)[0];
        let card = page.iter().find(|piece| piece.look == Look::Card).unwrap().area;

        assert!(part_controls(&page).is_empty());
        assert!(progress.right < card.right && progress.top > card.top && progress.bottom < card.bottom);
    }

    #[test]
    fn a_failure_shows_in_the_row_of_its_part_and_offers_the_same_again() {
        let not_downloaded = page_with(&every_part_but(READER, PartStatus::NotDownloaded, PartStatus::Missing));
        let not_removed = page_with(&every_part_but(FIRST_EXTRA, PartStatus::NotRemoved, PartStatus::Installed));
        let warning = texts_in(&not_removed, PORTUGUESE.reader.not_removed, TextStyle::Warning)[0];
        let button = area_of(&not_removed, Control::ReaderPart(FIRST_EXTRA)).unwrap();

        assert_eq!(texts_in(&not_downloaded, PORTUGUESE.reader.not_downloaded, TextStyle::Warning).len(), 1);
        assert_eq!(label_of(&not_downloaded, READER), &download_of_the_reader());
        assert_eq!(label_of(&not_removed, FIRST_EXTRA), &Look::Button("Remover".into()));
        assert!(warning.top < button.bottom && warning.bottom > button.top && warning.right < button.left);
    }

    #[test]
    fn every_line_of_the_reader_stays_in_its_card_and_clear_of_the_button() {
        let page = page_with(&every_part(PartStatus::Missing));
        let card = page.iter().find(|piece| piece.look == Look::Card).unwrap().area;
        let button = area_of(&page, Control::ReaderPart(READER)).unwrap();
        let lines = PORTUGUESE.reader.hint.map(|line| texts_in(&page, line, TextStyle::Hint)[0]);

        assert!(lines.iter().all(|line| line.right < button.left && line.bottom < card.bottom));
        assert!(lines.windows(2).all(|pair| pair[0].bottom <= pair[1].top));
        assert_eq!(button.top + button.bottom, card.top + card.bottom);
    }

    #[test]
    fn seven_extras_fit_in_the_window() {
        let scale = Scale::from_dpi(STANDARD_DPI);
        let page = page_with(&every_part(PartStatus::Installed));
        let cards: Vec<Rect> = page.iter().filter(|piece| piece.look == Look::Card).map(|piece| piece.area).collect();
        let bottom_of_seven = cards[1].top + 7 * scale.px(EXTRA_ROW + HAIRLINE);

        assert!(bottom_of_seven < client_size(scale).height);
    }

    struct Pressed {
        statuses: [PartStatus; 2],
        asked: RefCell<Vec<&'static str>>,
    }

    impl ReaderInstaller for Pressed {
        fn statuses(&self) -> Vec<PartStatus> {
            self.statuses.to_vec()
        }

        fn download(&self, _part: usize) {
            self.asked.borrow_mut().push("download");
        }

        fn cancel(&self) {
            self.asked.borrow_mut().push("cancel");
        }

        fn remove(&self, _part: usize) {
            self.asked.borrow_mut().push("remove");
        }
    }

    #[test]
    fn a_press_does_what_the_button_says() {
        let asked = |status: PartStatus, part: usize| {
            let installer = Pressed {
                statuses: [PartStatus::Installed, status],
                asked: RefCell::default(),
            };
            press(&installer, part);

            installer.asked.into_inner()
        };

        assert_eq!(asked(PartStatus::Missing, FIRST_EXTRA), ["download"]);
        assert_eq!(asked(PartStatus::NotDownloaded, FIRST_EXTRA), ["download"]);
        assert_eq!(asked(PartStatus::Downloading(43), FIRST_EXTRA), ["cancel"]);
        assert_eq!(asked(PartStatus::Installed, FIRST_EXTRA), ["remove"]);
        assert_eq!(asked(PartStatus::NotRemoved, FIRST_EXTRA), ["remove"]);
        assert!(asked(PartStatus::Missing, FIRST_EXTRA + 1).is_empty());
    }

    #[test]
    fn the_reader_is_brought_only_while_it_is_not_there_and_never_stopped_or_removed() {
        let brought = |status: PartStatus| {
            let installer = Pressed {
                statuses: [status, PartStatus::Missing],
                asked: RefCell::default(),
            };
            let is_coming = bring_the_reader(&installer);

            (is_coming, installer.asked.into_inner())
        };

        assert_eq!(brought(PartStatus::Missing), (true, vec!["download"]));
        assert_eq!(brought(PartStatus::NotDownloaded), (true, vec!["download"]));
        assert_eq!(brought(PartStatus::Downloading(43)), (true, vec![]));
        assert_eq!(brought(PartStatus::Installed), (false, vec![]));
        assert_eq!(brought(PartStatus::NotRemoved), (false, vec![]));
    }
}
