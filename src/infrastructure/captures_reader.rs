use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

use super::{reader_process::ReaderProcess, saved_captures, text_reader};
use crate::domain::{geometry::Size, image::Image, settings::Language};

const HASH_START: u64 = 0xCBF2_9CE4_8422_2325;
const HASH_PRIME: u64 = 0x0000_0100_0000_01B3;
const OPAQUE: u32 = 0xFF00_0000;

pub type Arriving<T> = Receiver<(PathBuf, T)>;

pub fn read_thumbnails(files: Vec<PathBuf>, frame: Size) -> Arriving<Option<Image>> {
    in_the_background(files, move |file| saved_captures::thumbnail(file, frame).ok())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Look {
    size: Size,
    hash: u64,
}

impl Look {
    pub fn of(size: Size, pixels: &[u32]) -> Look {
        let add = |hash: u64, pixel: &u32| (hash ^ u64::from(pixel | OPAQUE)).wrapping_mul(HASH_PRIME);

        Look { size, hash: pixels.iter().fold(HASH_START, add) }
    }
}

pub fn read_other_thumbnails(files: Vec<PathBuf>, frame: Size, but: Look) -> Arriving<Option<Image>> {
    in_the_background(files, move |file| {
        let size = saved_captures::details(file)?.size;
        let is_the_same = |image: Image| Look::of(size, &image.bgra_pixels) == but;

        if size == but.size && saved_captures::read(file).is_ok_and(is_the_same) {
            return None;
        }

        saved_captures::thumbnail(file, frame).ok()
    })
}

pub fn read_texts(files: Vec<PathBuf>, language: Language) -> Arriving<String> {
    let mut reader = None;

    in_the_background(files, move |file| {
        let image = saved_captures::read(file).ok();

        image.map(|image| text_in(&image, &mut reader, language)).unwrap_or_default()
    })
}

fn text_in(image: &Image, reader: &mut Option<ReaderProcess>, language: Language) -> String {
    *reader = reader.take().or_else(ReaderProcess::installed);
    let read = reader.as_mut().and_then(|reader| text_reader::read_with(reader, image));

    read.unwrap_or_else(|| {
        *reader = None;

        text_reader::read(image, language).unwrap_or_default()
    })
}

pub fn received<T>(arriving: Option<&Arriving<T>>) -> (Vec<(PathBuf, T)>, bool) {
    let mut found = Vec::new();

    let Some(arriving) = arriving else {
        return (found, true);
    };

    loop {
        match arriving.try_recv() {
            Ok(one) => found.push(one),
            Err(reason) => return (found, reason == TryRecvError::Disconnected),
        }
    }
}

fn in_the_background<T: Send + 'static>(
    files: Vec<PathBuf>,
    mut read: impl FnMut(&Path) -> T + Send + 'static,
) -> Arriving<T> {
    let (found, arriving) = mpsc::channel();

    thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };

        for file in files {
            let read = read(&file);

            if found.send((file, read)).is_err() {
                break;
            }
        }

        unsafe { CoUninitialize() };
    });

    arriving
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::{
        reader_process::tests::a_reader_that_dies,
        screenshots::{SCREENSHOT, tests::write_png},
        text_reader::tests::written,
    };

    #[test]
    fn every_file_arrives_in_order_and_a_missing_one_arrives_empty() {
        let files = vec![PathBuf::from("C:\\none\\one.png"), PathBuf::from("C:\\none\\two.png")];
        let thumbnails: Vec<_> = read_thumbnails(files.clone(), Size { width: 10, height: 10 }).iter().collect();
        let texts: Vec<_> = read_texts(files.clone(), Language::Portuguese).iter().collect();

        assert_eq!(thumbnails.iter().map(|(file, _)| file.clone()).collect::<Vec<_>>(), files);
        assert!(thumbnails.iter().all(|(_, thumbnail)| thumbnail.is_none()));
        assert!(texts.iter().all(|(_, text)| text.is_empty()) && texts.len() == files.len());
    }

    #[test]
    #[ignore = "needs a Windows language with text recognition"]
    fn a_reader_that_dies_leaves_the_capture_to_windows_and_the_next_one_to_a_new_reader() {
        let picture = written(&["Pedido 4521"], 24);
        let mut reader = Some(a_reader_that_dies());

        assert_eq!(text_in(&picture, &mut reader, Language::Portuguese), "Pedido 4521");
        assert!(reader.is_none());
        assert_eq!(text_in(&picture, &mut reader, Language::Portuguese), "Pedido 4521");
        assert_eq!(reader.is_some(), ReaderProcess::installed().is_some());
    }

    #[test]
    fn the_capture_already_open_is_left_out_of_the_others() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let folder = std::env::temp_dir();
        let name = |index: u32| folder.join(format!("capta-test-shelf-{}-{index}.png", std::process::id()));
        let picture = |shade: u32| Image { width: 200, height: 40, bgra_pixels: vec![shade; 200 * 40] };
        let files = vec![name(1), name(2)];
        files.iter().zip([1, 2]).for_each(|(file, shade)| write_png(&picture(shade), file, SCREENSHOT).unwrap());
        let opened = Look::of(Size { width: 200, height: 40 }, &picture(1).bgra_pixels);
        let read: Vec<_> =
            read_other_thumbnails(files.clone(), Size { width: 50, height: 40 }, opened).iter().collect();
        files.iter().for_each(|file| std::fs::remove_file(file).unwrap());
        let sizes = read.iter().map(|(_, image)| image.as_ref().map(|image| (image.width, image.height)));

        assert_eq!(sizes.collect::<Vec<_>>(), [None, Some((50, 40))]);
    }
}
