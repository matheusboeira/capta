use std::{
    env,
    ffi::OsString,
    io,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    process::{Child, Command},
    slice,
    str::FromStr,
    thread,
};

use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    System::DataExchange::COPYDATASTRUCT,
    UI::WindowsAndMessaging::{PostMessageW, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_APP, WM_COPYDATA},
};

use super::video_file::has_interrupted_recordings;
use crate::{
    application::ports::{DeliveryFailure, Destination, Receipt},
    domain::{geometry::Rect, picture::Picture},
};

pub const RECORDING_STARTED: u32 = WM_APP + 6;
pub const RECORDING_ENDED: u32 = WM_APP + 7;
pub const RECORDING_FAILED: u32 = WM_APP + 8;
pub const MICROPHONE_MISSING: u32 = WM_APP + 9;
pub const EDITOR_NOT_OPENED: u32 = WM_APP + 10;

const RECORD_ARGUMENT: &str = "--record";
const RECOVER_ARGUMENT: &str = "--recover";
const CARD_ARGUMENT: &str = "--card";
const SAVED_VIDEO: usize = 1;
const RECOVERED_VIDEO: usize = 2;
const ANSWER_WAIT_MS: u32 = 5_000;
const BYTES_PER_UNIT: usize = size_of::<u16>();

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Errand {
    Record(Rect),
    Recover,
    ShowCard(PathBuf),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordingOrder {
    pub errand: Errand,
    pub app_window: HWND,
}

impl RecordingOrder {
    pub fn of_this_process() -> Option<RecordingOrder> {
        RecordingOrder::from_arguments(env::args().skip(1))
    }

    fn from_arguments(mut arguments: impl Iterator<Item = String>) -> Option<RecordingOrder> {
        let errand = match arguments.next()?.as_str() {
            RECORD_ARGUMENT => Errand::Record(Rect {
                left: number_in(&mut arguments)?,
                top: number_in(&mut arguments)?,
                right: number_in(&mut arguments)?,
                bottom: number_in(&mut arguments)?,
            }),
            RECOVER_ARGUMENT => Errand::Recover,
            CARD_ARGUMENT => Errand::ShowCard(arguments.next()?.into()),
            _ => return None,
        };

        Some(RecordingOrder {
            errand,
            app_window: HWND(number_in::<isize>(&mut arguments)? as _),
        })
    }

    fn arguments(&self) -> Vec<String> {
        let (flag, facts) = match &self.errand {
            Errand::Record(Rect { left, top, right, bottom }) => {
                (RECORD_ARGUMENT, [left, top, right, bottom].map(i32::to_string).to_vec())
            }
            Errand::Recover => (RECOVER_ARGUMENT, Vec::new()),
            Errand::ShowCard(video) => (CARD_ARGUMENT, vec![video.to_string_lossy().into_owned()]),
        };

        [flag.into()].into_iter().chain(facts).chain([(self.app_window.0 as isize).to_string()]).collect()
    }

    fn start(self) -> io::Result<Child> {
        Command::new(env::current_exe()?).args(self.arguments()).spawn()
    }
}

fn number_in<T: FromStr>(arguments: &mut impl Iterator<Item = String>) -> Option<T> {
    arguments.next()?.parse().ok()
}

fn ends_well(started: io::Result<Child>) -> bool {
    started.and_then(|mut recorder| recorder.wait()).is_ok_and(|ending| ending.success())
}

fn recover_if_it_dies(recorder: Child, app_window: HWND) {
    if ends_well(Ok(recorder)) {
        return;
    }

    tell(app_window, RECORDING_ENDED);

    if !ends_well(RecordingOrder { errand: Errand::Recover, app_window }.start()) {
        tell(app_window, RECORDING_FAILED);
    }
}

pub fn recover_what_was_left(app_window: HWND, folder: Option<PathBuf>) {
    let app_window = app_window.0 as isize;

    thread::spawn(move || {
        if folder.is_some_and(|folder| has_interrupted_recordings(&folder)) {
            let _ = RecordingOrder { errand: Errand::Recover, app_window: HWND(app_window as _) }.start();
        }
    });
}

pub fn show_card_of(app_window: HWND, video: &Path) {
    let order = RecordingOrder { errand: Errand::ShowCard(video.to_path_buf()), app_window };

    if order.start().is_err() {
        tell(app_window, EDITOR_NOT_OPENED);
    }
}

pub struct RecorderProcess {
    app_window: HWND,
}

impl RecorderProcess {
    pub fn new(app_window: HWND) -> RecorderProcess {
        RecorderProcess { app_window }
    }
}

impl Destination for RecorderProcess {
    fn deliver(&self, _picture: &Picture, place: Rect) -> Result<Receipt, DeliveryFailure> {
        let order = RecordingOrder { errand: Errand::Record(place), app_window: self.app_window };
        let recorder = order.start().map_err(|_| DeliveryFailure::NotRecorded)?;
        let app_window = self.app_window.0 as isize;
        thread::spawn(move || recover_if_it_dies(recorder, HWND(app_window as _)));

        Ok(Receipt::Recording)
    }
}

pub fn tell(app_window: HWND, news: u32) {
    let _ = unsafe { PostMessageW(Some(app_window), news, WPARAM(0), LPARAM(0)) };
}

pub fn tell_of_the_video(app_window: HWND, video: &Path) {
    tell_of(app_window, video, SAVED_VIDEO);
}

pub fn tell_of_the_recovered_video(app_window: HWND, video: &Path) {
    tell_of(app_window, video, RECOVERED_VIDEO);
}

fn tell_of(app_window: HWND, video: &Path, news: usize) {
    let units: Vec<u16> = video.as_os_str().encode_wide().collect();
    let told = told_as(&units, news);
    let told = LPARAM((&raw const told) as isize);

    unsafe { SendMessageTimeoutW(app_window, WM_COPYDATA, WPARAM(0), told, SMTO_ABORTIFHUNG, ANSWER_WAIT_MS, None) };
}

fn told_as(units: &[u16], news: usize) -> COPYDATASTRUCT {
    COPYDATASTRUCT {
        dwData: news,
        cbData: size_of_val(units) as u32,
        lpData: units.as_ptr().cast_mut().cast(),
    }
}

pub fn video_told_in(lparam: LPARAM) -> Option<Receipt> {
    let told = unsafe { (lparam.0 as *const COPYDATASTRUCT).as_ref() }.filter(|told| !told.lpData.is_null())?;

    let receipt = match told.dwData {
        SAVED_VIDEO => Receipt::Recorded,
        RECOVERED_VIDEO => Receipt::Recovered,
        _ => return None,
    };

    let bytes = unsafe { slice::from_raw_parts(told.lpData.cast::<u8>(), told.cbData as usize) };
    let units: Vec<u16> = bytes.as_chunks::<BYTES_PER_UNIT>().0.iter().map(|unit| u16::from_le_bytes(*unit)).collect();

    Some(receipt(PathBuf::from(OsString::from_wide(&units))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arguments(given: &[&str]) -> Option<RecordingOrder> {
        RecordingOrder::from_arguments(given.iter().map(|argument| argument.to_string()))
    }

    #[test]
    fn the_recorder_gets_the_area_also_on_a_screen_to_the_left() {
        let area = Rect { left: -1920, top: -40, right: -640, bottom: 680 };

        for errand in [Errand::Record(area), Errand::Recover, Errand::ShowCard("C:\\Vídeos\\Gravação 1.mp4".into())]
        {
            let order = RecordingOrder { errand, app_window: HWND(0x1234 as _) };

            assert_eq!(RecordingOrder::from_arguments(order.arguments().into_iter()), Some(order));
        }
    }

    #[test]
    fn capta_opened_in_any_other_way_does_not_record() {
        assert_eq!(arguments(&[]), None);
        assert_eq!(arguments(&["--replaced", "42"]), None);
        assert_eq!(arguments(&["--record", "0", "0", "640"]), None);
        assert_eq!(arguments(&["--record", "0", "0", "wide", "480", "7"]), None);
    }

    #[test]
    fn the_path_of_the_video_arrives_as_it_was_told() {
        let video = Path::new("C:\\Vídeos\\Gravação 1.mp4");
        let units: Vec<u16> = video.as_os_str().encode_wide().collect();
        let told = told_as(&units, SAVED_VIDEO);
        let recovered = told_as(&units, RECOVERED_VIDEO);
        let from_another_program = COPYDATASTRUCT { dwData: 7, ..told };
        let place = |told: &COPYDATASTRUCT| LPARAM((told as *const COPYDATASTRUCT) as isize);

        assert_eq!(video_told_in(place(&told)), Some(Receipt::Recorded(video.to_path_buf())));
        assert_eq!(video_told_in(place(&recovered)), Some(Receipt::Recovered(video.to_path_buf())));
        assert_eq!(video_told_in(place(&from_another_program)), None);
        assert_eq!(video_told_in(LPARAM(0)), None);
    }
}
