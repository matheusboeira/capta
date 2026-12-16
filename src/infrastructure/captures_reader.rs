use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
    thread,
};

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};

use super::{saved_captures, text_reader};
use crate::domain::{geometry::Size, image::Image, settings::Language};

pub type Arriving<T> = Receiver<(PathBuf, T)>;

pub fn read_thumbnails(files: Vec<PathBuf>, frame: Size) -> Arriving<Option<Image>> {
    in_the_background(files, move |file| saved_captures::thumbnail(file, frame).ok())
}

pub fn read_texts(files: Vec<PathBuf>, language: Language) -> Arriving<String> {
    in_the_background(files, move |file| {
        let image = saved_captures::read(file).ok();

        image.and_then(|image| text_reader::read(&image, language).ok()).unwrap_or_default()
    })
}

fn in_the_background<T: Send + 'static>(
    files: Vec<PathBuf>,
    read: impl Fn(&Path) -> T + Send + 'static,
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

    #[test]
    fn every_file_arrives_in_order_and_a_missing_one_arrives_empty() {
        let files = vec![PathBuf::from("C:\\none\\one.png"), PathBuf::from("C:\\none\\two.png")];
        let thumbnails: Vec<_> = read_thumbnails(files.clone(), Size { width: 10, height: 10 }).iter().collect();
        let texts: Vec<_> = read_texts(files.clone(), Language::Portuguese).iter().collect();

        assert_eq!(thumbnails.iter().map(|(file, _)| file.clone()).collect::<Vec<_>>(), files);
        assert!(thumbnails.iter().all(|(_, thumbnail)| thumbnail.is_none()));
        assert!(texts.iter().all(|(_, text)| text.is_empty()) && texts.len() == files.len());
    }
}
