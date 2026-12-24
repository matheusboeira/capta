use super::{
    page::{Control, HINT_HEIGHT, HINT_TOP, Look, Page, ROW_HEIGHT, RowButton, TRAILING_GAP, TextStyle},
    ports::ReaderInstaller,
};
use crate::domain::{
    geometry::Rect,
    reader_parts::{PartStatus, READER, READER_PARTS, ReaderPart},
    texts::{PLACEHOLDER, ReaderTexts},
};

const LINE_STEP: i32 = HINT_HEIGHT + 1;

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
    fn hint(&self, resting: [&'static str; 2], texts: &ReaderTexts) -> (&'static str, TextStyle) {
        if self.access == Access::NeedsReader {
            return (texts.needs_reader, TextStyle::Hint);
        }

        match self.status {
            PartStatus::Missing => (resting[0], TextStyle::Hint),
            PartStatus::Installed => (resting[1], TextStyle::Hint),
            PartStatus::Downloading(_) if self.index == READER => (resting[0], TextStyle::Hint),
            PartStatus::Downloading(_) => (texts.cancels, TextStyle::Hint),
            PartStatus::NotDownloaded => (texts.not_downloaded, TextStyle::Warning),
            PartStatus::NotRemoved => (texts.not_removed, TextStyle::Warning),
        }
    }

    fn state_without_a_button(&self, texts: &ReaderTexts) -> Option<String> {
        let is_offered = matches!(self.status, PartStatus::Missing | PartStatus::NotDownloaded);

        if self.index != READER || is_offered {
            return None;
        }

        Some(if self.status.is_installed() { texts.ready.into() } else { self.button(texts) })
    }

    fn button(&self, texts: &ReaderTexts) -> String {
        match self.status {
            PartStatus::Missing | PartStatus::NotDownloaded => {
                texts.download.replace(PLACEHOLDER, &self.part.megabytes().to_string())
            }
            PartStatus::Downloading(percent) => texts.downloading.replace(PLACEHOLDER, &percent.to_string()),
            PartStatus::Installed | PartStatus::NotRemoved => texts.remove.into(),
        }
    }

    fn veiled(&self, row: Rect, button: Rect) -> Option<Rect> {
        match self.access {
            Access::Free => None,
            Access::Waiting => Some(button),
            Access::NeedsReader => Some(row),
        }
    }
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

        let card = self.reader_card(top, reader, texts);

        if extras.is_empty() {
            return;
        }

        let group = self.group(self.next_group_top(card), texts.extras_group, extras.len() as i32);

        for (index, extra) in (0..).zip(extras) {
            self.part_row(self.row_at(group, index), extra, [texts.missing, texts.ready], texts);
        }
    }

    fn reader_card(&mut self, top: i32, reader: &PartRow, texts: &ReaderTexts) -> Rect {
        let [first, rest @ ..] = texts.hint;
        let card = self.card(top, self.px(ROW_HEIGHT + rest.len() as i32 * LINE_STEP));
        let button = self.part_row(card, reader, [first, first], texts);

        for (index, line) in (1..).zip(rest) {
            let area = self.card_line(card, HINT_TOP + index * LINE_STEP, HINT_HEIGHT);
            self.text(Rect { right: button.left - self.px(TRAILING_GAP), ..area }, line, TextStyle::Hint);
        }

        card
    }

    fn part_row(&mut self, row: Rect, part: &PartRow, resting: [&'static str; 2], texts: &ReaderTexts) -> Rect {
        let title = part.part.name(self.settings.language);
        let lines = [(title, TextStyle::Title), part.hint(resting, texts)];

        if let Some(state) = part.state_without_a_button(texts) {
            return self.row_with_state(row, lines, &state);
        }

        let button = RowButton {
            glyph: None,
            label: &part.button(texts),
            control: (part.access == Access::Free).then_some(Control::ReaderPart(part.index)),
        };

        let button_area = self.row_with_button(row, lines, &button);

        if let Some(veiled) = part.veiled(row, button_area) {
            self.add(veiled, Look::Veil, None);
        }

        button_area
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
        },
        domain::{
            geometry::{Scale, Size},
            release::UpdateStatus,
            settings::Settings,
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
            starts_with_windows: true,
            folder: "",
            video_folder: "",
            preview: "",
            hotkeys: &Default::default(),
            recording: None,
            taken: Default::default(),
            update: UpdateStatus::Unknown,
            about: &About::default(),
            reader: statuses,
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

        assert_eq!(part_controls(&page), (FIRST_EXTRA..READER_PARTS.len()).collect::<Vec<_>>());
        assert_eq!(texts_in(&page, PORTUGUESE.reader.ready, TextStyle::Hint).len(), 1);
        assert!(matches!(label_of(&page, FIRST_EXTRA), Look::Button(label) if label.starts_with("Baixar (")));
        assert!(veils(&page).is_empty());
    }

    #[test]
    fn while_a_part_downloads_only_its_button_answers() {
        let page = page_with(&every_part_but(FIRST_EXTRA, PartStatus::Downloading(43), PartStatus::Installed));

        assert_eq!(part_controls(&page), [FIRST_EXTRA]);
        assert_eq!(label_of(&page, FIRST_EXTRA), &Look::Button("Baixando 43%".into()));
        assert_eq!(texts_in(&page, PORTUGUESE.reader.cancels, TextStyle::Hint).len(), 1);
        assert_eq!(veils(&page).len(), READER_PARTS.len() - 2);
    }

    #[test]
    fn the_download_of_the_reader_shows_how_far_it_is_and_cannot_be_stopped() {
        let page = page_with(&every_part_but(READER, PartStatus::Downloading(43), PartStatus::Missing));
        let progress = texts_in(&page, "Baixando 43%", TextStyle::Hint)[0];
        let card = page.iter().find(|piece| piece.look == Look::Card).unwrap().area;

        assert!(part_controls(&page).is_empty());
        assert!(texts_in(&page, PORTUGUESE.reader.cancels, TextStyle::Hint).is_empty());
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
        let bottom_of_seven = cards[1].top + 7 * scale.px(ROW_HEIGHT);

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
