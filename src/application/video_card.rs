use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use super::{
    copied_card::{card_width, picture_in_well, preview_well},
    recording::clock,
};
use crate::domain::{
    geometry::{Point, Rect, Scale, Size},
    gif::fits_a_gif,
    input::Cursor,
    texts::{PLACEHOLDER, Texts},
};

pub const BADGE_TEXT: i32 = 11;
pub const CHECK_MARK: i32 = 14;

const PADDING: i32 = 6;
const FOOTER_GAP: i32 = 6;
const BUTTON: Size = Size { width: 30, height: 28 };
const BUTTON_GAP: i32 = 2;
const BUTTON_RIGHT: i32 = 2;
const TEXT_LEFT: i32 = 8;
const TEXT_LINE: i32 = 16;
const CHECK_GAP: i32 = 4;
const ROW_GAP: i32 = 8;
const ROW_HEIGHT: i32 = 32;
const ROW_SPACING: i32 = 6;
const CANCEL_WIDTH: i32 = 36;
const GIF_WIDTH: i32 = 60;
const MARGIN: i32 = 12;
const SHOWN_MS: u32 = 5000;
const BADGE_HEIGHT: i32 = 18;
const BADGE_PADDING: i32 = 6;
const BADGE_INSET: i32 = 6;
const SURE_SHARE: f32 = 0.05;
const MILLISECONDS_PER_SECOND: f32 = 1000.0;
const BYTES_PER_MEGABYTE: f64 = 1_000_000.0;
const SMALLEST_MEGABYTES: f64 = 0.1;
const HUNDRED: u64 = 100;
const PERCENT: f32 = 100.0;
const BEFORE: &str = "{before}";
const AFTER: &str = "{after}";
const SHARE: &str = "{share}";
const DETAILS_SEPARATOR: &str = " · ";
const FOOTER_WHILE_MAKING: [VideoAction; 1] = [VideoAction::Folder];
const FOOTER: [VideoAction; 3] = [VideoAction::Edit, VideoAction::Folder, VideoAction::Close];

pub struct RecordedVideo {
    pub path: PathBuf,
    pub size: Size,
    pub length: Duration,
    pub bytes: u64,
    pub smaller_bytes: u64,
    pub smaller_share: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoCopy {
    Smaller,
    Gif,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoAction {
    Shrink,
    MakeGif,
    Cancel,
    CopyMade,
    CopyOriginal,
    Retry,
    Edit,
    Folder,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowLook {
    Primary,
    Quiet,
    Dimmed,
}

#[derive(Clone, Debug, PartialEq)]
enum Stage {
    Ready,
    Making { copy: VideoCopy, done: f32 },
    Made { copy: VideoCopy, file: PathBuf, bytes: u64, is_copied: bool },
    Failed { copy: VideoCopy },
}

pub struct VideoCard {
    video: RecordedVideo,
    picture: Size,
    scale: Scale,
    texts: &'static Texts,
    clock_width: i32,
    pointer: Option<Point>,
    shown_ms: u32,
    making_ms: u32,
    stage: Stage,
}

impl VideoCard {
    pub fn new(
        video: RecordedVideo,
        picture: Size,
        scale: Scale,
        texts: &'static Texts,
        clock_width: i32,
    ) -> VideoCard {
        VideoCard {
            video,
            picture,
            scale,
            texts,
            clock_width,
            pointer: None,
            shown_ms: 0,
            making_ms: 0,
            stage: Stage::Ready,
        }
    }

    pub fn size(&self) -> Size {
        Size {
            width: card_width(self.scale),
            height: self.row().bottom + self.scale.px(PADDING),
        }
    }

    pub fn place_in(&self, work: Rect) -> Rect {
        let (size, margin) = (self.size(), self.scale.px(MARGIN));

        let corner = Point {
            x: work.right - margin - size.width,
            y: work.bottom - margin - size.height,
        };

        Rect::sized(corner, size)
    }

    pub fn preview(&self) -> Rect {
        preview_well(self.picture, self.scale)
    }

    pub fn picture(&self) -> Rect {
        picture_in_well(self.picture, self.scale)
    }

    pub fn clock(&self) -> String {
        clock(self.video.length)
    }

    pub fn badge(&self) -> Rect {
        let (picture, inset) = (self.picture(), self.scale.px(BADGE_INSET));
        let size = Size {
            width: self.clock_width + 2 * self.scale.px(BADGE_PADDING),
            height: self.scale.px(BADGE_HEIGHT),
        };

        Rect::sized(
            Point {
                x: picture.right - inset - size.width,
                y: picture.bottom - inset - size.height,
            },
            size,
        )
    }

    fn footer(&self) -> &'static [VideoAction] {
        match self.stage {
            Stage::Making { .. } => &FOOTER_WHILE_MAKING,
            _ => &FOOTER,
        }
    }

    fn footer_button(&self, from_the_right: i32) -> Rect {
        let size = Size {
            width: self.scale.px(BUTTON.width),
            height: self.scale.px(BUTTON.height),
        };
        let gap = self.scale.px(BUTTON_GAP);
        let row_end = card_width(self.scale) - self.scale.px(PADDING) - self.scale.px(BUTTON_RIGHT);

        let corner = Point {
            x: row_end + gap - from_the_right * (size.width + gap),
            y: self.preview().bottom + self.scale.px(FOOTER_GAP),
        };

        Rect::sized(corner, size)
    }

    fn footer_buttons(&self) -> Vec<(VideoAction, Rect)> {
        let footer = self.footer();
        let count = footer.len() as i32;

        footer.iter().enumerate().map(|(index, action)| (*action, self.footer_button(count - index as i32))).collect()
    }

    fn row(&self) -> Rect {
        let padding = self.scale.px(PADDING);
        let top = self.footer_button(1).bottom + self.scale.px(ROW_GAP);

        Rect {
            left: padding,
            top,
            right: card_width(self.scale) - padding,
            bottom: top + self.scale.px(ROW_HEIGHT),
        }
    }

    pub fn row_buttons(&self) -> Vec<(VideoAction, Rect)> {
        let (row, spacing) = (self.row(), self.scale.px(ROW_SPACING));

        match self.stage {
            Stage::Ready => {
                let gif = Rect { left: row.right - self.scale.px(GIF_WIDTH), ..row };

                vec![(VideoAction::Shrink, Rect { right: gif.left - spacing, ..row }), (VideoAction::MakeGif, gif)]
            }
            Stage::Failed { .. } => vec![(VideoAction::Retry, row)],
            Stage::Making { .. } => {
                vec![(VideoAction::Cancel, Rect { left: row.right - self.scale.px(CANCEL_WIDTH), ..row })]
            }
            Stage::Made { .. } => {
                let middle = row.left + (row.width() - spacing) / 2;

                vec![
                    (VideoAction::CopyMade, Rect { right: middle, ..row }),
                    (VideoAction::CopyOriginal, Rect { left: middle + spacing, ..row }),
                ]
            }
        }
    }

    pub fn progress(&self) -> Option<(Rect, f32)> {
        let Stage::Making { done, .. } = self.stage else {
            return None;
        };

        let row = self.row();
        let right = row.right - self.scale.px(CANCEL_WIDTH) - self.scale.px(ROW_SPACING);

        Some((Rect { right, ..row }, done))
    }

    pub fn progress_text(&self) -> String {
        let done = self.progress().map_or(0.0, |(_, done)| done);

        format!("{}%", (done * PERCENT).floor() as u32)
    }

    pub fn icon_buttons(&self) -> Vec<(VideoAction, Rect)> {
        self.footer_buttons()
    }

    fn buttons(&self) -> Vec<(VideoAction, Rect)> {
        let mut buttons = self.footer_buttons();
        buttons.extend(self.row_buttons());

        buttons
    }

    pub fn action_at(&self, at: Point) -> Option<VideoAction> {
        self.buttons().into_iter().find(|(_, area)| area.contains(at)).map(|(action, _)| action)
    }

    pub fn row_label(&self, action: VideoAction) -> &'static str {
        match action {
            VideoAction::Shrink => self.texts.shrink,
            VideoAction::MakeGif => self.texts.gif,
            VideoAction::CopyMade => self.texts.copy_made[self.copy_in_hand() as usize],
            VideoAction::CopyOriginal => self.texts.copy_original,
            VideoAction::Retry => self.texts.shrink_retry,
            VideoAction::Cancel | VideoAction::Edit | VideoAction::Folder | VideoAction::Close => "",
        }
    }

    pub fn row_look(&self, action: VideoAction) -> RowLook {
        match action {
            VideoAction::Shrink => RowLook::Primary,
            VideoAction::MakeGif => [RowLook::Dimmed, RowLook::Quiet][usize::from(self.fits_a_gif())],
            VideoAction::CopyMade => [RowLook::Quiet, RowLook::Primary][usize::from(self.has_copied_what_it_made())],
            VideoAction::CopyOriginal => {
                [RowLook::Primary, RowLook::Quiet][usize::from(self.has_copied_what_it_made())]
            }
            _ => RowLook::Quiet,
        }
    }

    pub fn copy_asked_by(&self, action: VideoAction) -> Option<VideoCopy> {
        match action {
            VideoAction::Shrink => Some(VideoCopy::Smaller),
            VideoAction::MakeGif => self.fits_a_gif().then_some(VideoCopy::Gif),
            VideoAction::Retry => Some(self.copy_in_hand()),
            _ => None,
        }
    }

    fn copy_in_hand(&self) -> VideoCopy {
        match self.stage {
            Stage::Making { copy, .. } | Stage::Made { copy, .. } | Stage::Failed { copy } => copy,
            Stage::Ready => VideoCopy::Smaller,
        }
    }

    fn fits_a_gif(&self) -> bool {
        fits_a_gif(self.video.length.as_millis() as i64)
    }

    fn has_copied_what_it_made(&self) -> bool {
        matches!(self.stage, Stage::Made { is_copied: true, .. })
    }

    pub fn check_mark(&self) -> Option<Rect> {
        let hovers_an_icon =
            matches!(self.hovered(), Some(VideoAction::Edit | VideoAction::Folder | VideoAction::Close));
        let shows = self.has_copied_what_it_made() && !hovers_an_icon;
        let (line, side) = (self.label_line(0), self.scale.px(CHECK_MARK));

        shows.then(|| {
            Rect::sized(Point { x: line.left, y: line.center().y - side / 2 }, Size { width: side, height: side })
        })
    }

    fn label_line(&self, index: i32) -> Rect {
        let line = self.scale.px(TEXT_LINE);
        let left = self.scale.px(PADDING) + self.scale.px(TEXT_LEFT);
        let first_button = self.footer_button(self.footer().len() as i32);
        let top = first_button.center().y - line + index * line;

        Rect { left, top, right: first_button.left, bottom: top + line }
    }

    pub fn labels(&self) -> [(String, Rect); 2] {
        let [first, second] = self.words();
        let mut first_line = self.label_line(0);

        if let Some(check) = self.check_mark() {
            first_line.left = check.right + self.scale.px(CHECK_GAP);
        }

        [(first, first_line), (second, self.label_line(1))]
    }

    fn words(&self) -> [String; 2] {
        let texts = self.texts;
        let hovered = self.hovered();

        let [status, details] = match &self.stage {
            Stage::Ready if hovered == Some(VideoAction::Shrink) => {
                let estimate = megabytes(self.video.smaller_bytes, texts);
                let hint = texts.shrink_hint.replace(PLACEHOLDER, &self.video.smaller_share.to_string());
                return [hint, texts.shrink_estimate.replace(PLACEHOLDER, &estimate)];
            }
            Stage::Ready if hovered == Some(VideoAction::MakeGif) => {
                return texts.gif_hints[usize::from(self.fits_a_gif())].map(String::from);
            }
            Stage::Ready => [texts.video_copied.into(), self.details()],
            Stage::Making { copy, done } => [texts.making[*copy as usize].into(), self.time_left_words(*done)],
            Stage::Made { copy, bytes, is_copied, .. } => [
                [texts.original_copied, texts.made[*copy as usize]][usize::from(*is_copied)].into(),
                self.made_details(*copy, *bytes),
            ],
            Stage::Failed { copy } => [texts.not_made[*copy as usize].into(), texts.original_still_copied.into()],
        };

        let named = match hovered {
            Some(VideoAction::Edit) => Some(texts.video_editor.edit),
            Some(VideoAction::Folder) => Some(texts.open_folder),
            Some(VideoAction::Close) => Some(texts.card_actions[3]),
            Some(VideoAction::Cancel) => Some(texts.record_cancel),
            _ => None,
        };

        [named.map_or(status, String::from), details]
    }

    fn details(&self) -> String {
        let size = self.video.size;

        [self.clock(), format!("{} × {}", size.width, size.height), megabytes(self.video.bytes, self.texts)]
            .join(DETAILS_SEPARATOR)
    }

    fn made_details(&self, copy: VideoCopy, bytes: u64) -> String {
        let before = self.video.bytes.max(1);
        let share = HUNDRED.saturating_sub(bytes * HUNDRED / before);

        self.texts.made_details[copy as usize]
            .replace(AFTER, &megabytes(bytes, self.texts))
            .replace(BEFORE, &megabytes(self.video.bytes, self.texts))
            .replace(SHARE, &share.to_string())
    }

    fn time_left_words(&self, done: f32) -> String {
        if done < SURE_SHARE {
            return self.texts.shrink_starting.into();
        }

        let seconds = self.making_ms as f32 * (1.0 - done) / done / MILLISECONDS_PER_SECOND;

        self.texts.shrink_time_left.replace(PLACEHOLDER, &(seconds.ceil().max(1.0) as u32).to_string())
    }

    pub fn time_left(&self) -> f32 {
        SHOWN_MS.saturating_sub(self.shown_ms) as f32 / SHOWN_MS as f32
    }

    pub fn pass(&mut self, elapsed_ms: u32) -> bool {
        if self.is_making() {
            self.making_ms = self.making_ms.saturating_add(elapsed_ms);
            return false;
        }

        if self.pointer.is_none() {
            self.shown_ms += elapsed_ms;
        }

        self.shown_ms >= SHOWN_MS
    }

    pub fn point_at(&mut self, pointer: Option<Point>) -> bool {
        let before = self.hovered();
        self.pointer = pointer;

        self.hovered() != before
    }

    pub fn hovered(&self) -> Option<VideoAction> {
        self.pointer.and_then(|at| self.action_at(at))
    }

    pub fn is_making(&self) -> bool {
        matches!(self.stage, Stage::Making { .. })
    }

    pub fn start_making(&mut self, copy: VideoCopy) {
        self.stage = Stage::Making { copy, done: 0.0 };
        self.making_ms = 0;
    }

    pub fn advance(&mut self, reached: f32) {
        if let Stage::Making { done, .. } = &mut self.stage {
            *done = reached.clamp(0.0, 1.0);
        }
    }

    pub fn made(&mut self, file: PathBuf, bytes: u64) {
        self.stage = Stage::Made { copy: self.copy_in_hand(), file, bytes, is_copied: true };
        self.shown_ms = 0;
    }

    pub fn failed(&mut self) {
        self.stage = Stage::Failed { copy: self.copy_in_hand() };
        self.shown_ms = 0;
    }

    pub fn cancel(&mut self) {
        self.stage = Stage::Ready;
        self.shown_ms = 0;
    }

    pub fn copy(&mut self, made: bool) {
        if let Stage::Made { is_copied, .. } = &mut self.stage {
            *is_copied = made;
        }

        self.shown_ms = 0;
    }

    pub fn original(&self) -> &Path {
        &self.video.path
    }

    pub fn made_file(&self) -> Option<&Path> {
        match &self.stage {
            Stage::Made { file, .. } => Some(file),
            _ => None,
        }
    }

    pub fn copied_file(&self) -> &Path {
        match &self.stage {
            Stage::Made { file, is_copied: true, .. } => file,
            _ => &self.video.path,
        }
    }

    pub fn video_size(&self) -> Size {
        self.video.size
    }

    pub fn length(&self) -> Duration {
        self.video.length
    }

    pub fn is_dragged_from(&self, at: Point) -> bool {
        self.preview().contains(at)
    }

    pub fn cursor_at(&self, at: Point) -> Cursor {
        let presses = self.action_at(at).is_some_and(|action| self.row_look(action) != RowLook::Dimmed);

        match (self.is_dragged_from(at), presses) {
            (true, _) => Cursor::Move,
            (false, true) => Cursor::Hand,
            (false, false) => Cursor::Arrow,
        }
    }
}

pub fn megabytes(bytes: u64, texts: &Texts) -> String {
    let amount = (bytes as f64 / BYTES_PER_MEGABYTE).max(SMALLEST_MEGABYTES);
    let written = format!("{amount:.1}").replace('.', texts.decimal_mark);

    texts.megabytes.replace(PLACEHOLDER, &written)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{settings::Language, texts::texts};

    const WORK: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1032 };

    fn video() -> RecordedVideo {
        RecordedVideo {
            path: PathBuf::from("C:\\Videos\\Gravação.mp4"),
            size: Size { width: 1920, height: 1080 },
            length: Duration::from_secs(42),
            bytes: 24_300_000,
            smaller_bytes: 14_580_000,
            smaller_share: 60,
        }
    }

    fn card() -> VideoCard {
        VideoCard::new(
            video(),
            Size { width: 1920, height: 1080 },
            Scale::from_dpi(96),
            texts(Language::Portuguese),
            26,
        )
    }

    fn button(card: &VideoCard, action: VideoAction) -> Option<Rect> {
        card.buttons().into_iter().find(|(shown, _)| *shown == action).map(|(_, area)| area)
    }

    fn words(card: &VideoCard) -> [String; 2] {
        card.labels().map(|(text, _)| text)
    }

    fn hover(card: &mut VideoCard, action: VideoAction) {
        let at = button(card, action).unwrap().center();
        card.point_at(Some(at));
    }

    #[test]
    fn the_card_matches_the_copied_card_and_adds_a_full_width_row_below_the_words() {
        let card = card();
        let row = card.row_buttons();
        let place = card.place_in(WORK);

        assert_eq!(card.size().width, 280);
        assert_eq!((WORK.right - place.right, WORK.bottom - place.bottom), (12, 12));
        assert_eq!(
            row.iter().map(|(action, _)| *action).collect::<Vec<_>>(),
            [VideoAction::Shrink, VideoAction::MakeGif]
        );
        assert_eq!([row[0].1.left, row[0].1.right, row[1].1.left, row[1].1.right], [6, 208, 214, 274]);
        assert_eq!([row[0].1.height(), row[1].1.height()], [32, 32]);
        assert!(card.labels().iter().all(|(_, line)| line.bottom < row[0].1.top));
        assert_eq!(card.size().height - row[0].1.bottom, 6);
        assert!(card.badge().right < card.picture().right && card.badge().bottom < card.picture().bottom);
        assert_eq!(card.clock(), "00:42");
    }

    #[test]
    fn the_words_say_what_was_copied_and_explain_the_button_under_the_pointer() {
        let mut card = card();
        assert_eq!(words(&card), ["Gravação copiada", "00:42 · 1920 × 1080 · 24,3 MB"]);

        hover(&mut card, VideoAction::Shrink);
        assert_eq!(words(&card), ["Cópia menor, 60% do tamanho", "fica com uns 14,6 MB · o original fica"]);

        hover(&mut card, VideoAction::Folder);
        assert_eq!(words(&card)[0], "Abrir a pasta");

        hover(&mut card, VideoAction::Close);
        assert_eq!(words(&card)[0], "Fechar");
        assert_eq!(card.cursor_at(button(&card, VideoAction::Close).unwrap().center()), Cursor::Hand);
        assert_eq!(card.cursor_at(card.preview().center()), Cursor::Move);
    }

    #[test]
    fn while_shrinking_the_card_stays_shows_the_share_done_and_offers_only_cancel_and_the_folder() {
        let mut card = card();
        card.start_making(VideoCopy::Smaller);
        assert_eq!(words(&card), ["Comprimindo a gravação", "calculando quanto falta"]);
        assert!(!card.pass(60_000));

        card.advance(0.25);
        let (bar, done) = card.progress().unwrap();
        let cancel = button(&card, VideoAction::Cancel).unwrap();

        assert_eq!(done, 0.25);
        assert_eq!(card.progress_text(), "25%");
        assert_eq!((bar.right + 6, cancel.width()), (cancel.left, 36));
        assert_eq!(button(&card, VideoAction::Close), None);
        assert!(button(&card, VideoAction::Folder).is_some());
        assert_eq!(words(&card)[1], "faltam uns 180 s");

        hover(&mut card, VideoAction::Cancel);
        assert_eq!(words(&card)[0], "Cancelar");

        card.cancel();
        assert_eq!(card.row_buttons()[0].0, VideoAction::Shrink);
    }

    #[test]
    fn when_shrunk_both_copies_can_be_copied_and_the_copied_one_is_the_blue_button() {
        let mut card = card();
        card.start_making(VideoCopy::Smaller);
        card.pass(4_000);
        card.made(PathBuf::from("C:\\Videos\\Gravação (menor).mp4"), 5_200_000);

        let row: Vec<VideoAction> = card.row_buttons().into_iter().map(|(action, _)| action).collect();
        assert_eq!(row, [VideoAction::CopyMade, VideoAction::CopyOriginal]);
        assert_eq!(words(&card), ["Cópia menor copiada", "5,2 MB · era 24,3 MB · −79%"]);
        assert_eq!(card.row_look(VideoAction::CopyMade), RowLook::Primary);
        assert!(card.check_mark().is_some());
        assert_eq!(card.copied_file(), Path::new("C:\\Videos\\Gravação (menor).mp4"));

        card.copy(false);
        assert_eq!(words(&card)[0], "Original copiado");
        assert_eq!(card.row_look(VideoAction::CopyOriginal), RowLook::Primary);
        assert_eq!(card.row_look(VideoAction::CopyMade), RowLook::Quiet);
        assert!(card.check_mark().is_none());
        assert_eq!(card.copied_file(), Path::new("C:\\Videos\\Gravação.mp4"));

        let [small, original] = [card.row_buttons()[0].1, card.row_buttons()[1].1];
        assert_eq!((original.left - small.right, small.width(), original.width()), (6, 131, 131));
    }

    #[test]
    fn a_gif_is_made_and_copied_like_the_smaller_copy_and_the_video_can_be_copied_back() {
        let mut card = card();
        hover(&mut card, VideoAction::MakeGif);
        assert_eq!(words(&card), ["GIF sem som, repete sozinho", "até 960 px, 15 quadros/s"]);
        assert_eq!(card.copy_asked_by(VideoAction::MakeGif), Some(VideoCopy::Gif));

        card.point_at(None);
        card.start_making(VideoCopy::Gif);
        assert_eq!(words(&card), ["Fazendo o GIF", "calculando quanto falta"]);

        card.made(PathBuf::from("C:\\Videos\\Gravação.gif"), 2_200_000);
        assert_eq!(words(&card), ["GIF copiado", "2,2 MB · o vídeo tem 24,3 MB"]);
        assert_eq!(card.row_label(VideoAction::CopyMade), "Copiar o GIF");
        assert_eq!(card.copied_file(), Path::new("C:\\Videos\\Gravação.gif"));

        card.copy(false);
        assert_eq!(words(&card)[0], "Original copiado");
        assert_eq!(card.copied_file(), Path::new("C:\\Videos\\Gravação.mp4"));
    }

    #[test]
    fn a_recording_over_a_minute_dims_the_gif_and_says_what_to_do() {
        let long = RecordedVideo { length: Duration::from_secs(80), ..video() };
        let size = Size { width: 1920, height: 1080 };
        let mut card = VideoCard::new(long, size, Scale::from_dpi(96), texts(Language::Portuguese), 26);
        let gif = button(&card, VideoAction::MakeGif).unwrap().center();
        hover(&mut card, VideoAction::MakeGif);

        assert_eq!(words(&card), ["GIF só até 1 minuto", "corte antes no lápis"]);
        assert_eq!(card.row_look(VideoAction::MakeGif), RowLook::Dimmed);
        assert_eq!((card.cursor_at(gif), card.copy_asked_by(VideoAction::MakeGif)), (Cursor::Arrow, None));
    }

    #[test]
    fn a_gif_that_fails_is_the_one_tried_again() {
        let mut card = card();
        card.start_making(VideoCopy::Gif);
        card.failed();

        assert_eq!(words(&card), ["Não foi possível fazer o GIF", "o original continua copiado"]);
        assert_eq!(card.copy_asked_by(VideoAction::Retry), Some(VideoCopy::Gif));
    }

    #[test]
    fn a_failure_keeps_the_original_and_offers_to_try_again() {
        let mut card = card();
        card.start_making(VideoCopy::Smaller);
        card.failed();

        assert_eq!(words(&card), ["Não foi possível comprimir", "o original continua copiado"]);
        assert_eq!(card.row_buttons()[0].0, VideoAction::Retry);
        assert_eq!(card.copied_file(), Path::new("C:\\Videos\\Gravação.mp4"));
    }

    #[test]
    fn the_card_leaves_five_seconds_after_the_last_change_unless_the_pointer_is_on_it() {
        let mut card = card();
        assert!(!card.pass(2_500));
        assert_eq!(card.time_left(), 0.5);

        card.point_at(Some(card.preview().center()));
        assert!(!card.pass(60_000));
        card.point_at(None);

        card.start_making(VideoCopy::Smaller);
        card.made(PathBuf::from("C:\\Videos\\menor.mp4"), 1);
        assert_eq!(card.time_left(), 1.0);
        assert!(!card.pass(4_000));
        card.copy(false);
        assert_eq!(card.time_left(), 1.0);
        assert!(card.pass(5_000));
    }

    #[test]
    fn sizes_use_the_language_decimal_mark_and_never_show_zero() {
        let english = texts(Language::English);

        assert_eq!(megabytes(24_349_999, texts(Language::Portuguese)), "24,3 MB");
        assert_eq!(megabytes(24_350_001, english), "24.4 MB");
        assert_eq!(megabytes(10, english), "0.1 MB");
    }
}
