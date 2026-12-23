use std::thread;

use windows::core::Result;

use super::{bright_screens, frame::Frame};
use crate::domain::geometry::Point;

pub fn freeze() -> Result<(Frame, Point)> {
    let photographing = thread::spawn(bright_screens::photograph);
    let (mut screen, origin) = Frame::capture_screen()?;
    let shown = screen.bounds().translated(origin);
    let pictures = photographing.join().unwrap_or_default();

    for picture in pictures.iter().filter(|picture| shown.intersection(picture.area) == Some(picture.area)) {
        screen.paste(picture.area, origin, &picture.bgra_pixels);
    }

    Ok((screen, origin))
}
