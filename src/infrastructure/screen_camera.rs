use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Instant,
};

use super::{cursor, frame::Frame};
use crate::{
    application::ports::{AreaCamera, SettingsStore},
    domain::{click_mark::ClickMark, geometry::Rect, image::Image},
};

#[derive(Default)]
pub struct ScreenCamera {
    frame: RefCell<Option<Frame>>,
    pointing: Option<Pointing>,
}

struct Pointing {
    settings: Rc<dyn SettingsStore>,
    marks_clicks: Cell<bool>,
    click: RefCell<ClickMark>,
    since: Instant,
}

impl Pointing {
    fn draw(&self, frame: &mut Frame, area: Rect) {
        if self.marks_clicks.get() {
            self.draw_click(frame, area);
        }

        cursor::draw_pointer(frame, area.origin());
    }

    fn draw_click(&self, frame: &mut Frame, area: Rect) {
        let (pointer, buttons) = cursor::pointer_and_buttons();
        let mark = self.click.borrow_mut().follow(buttons, pointer, self.since.elapsed());

        if let Some((at, strength)) = mark {
            cursor::draw_click(frame, area.origin(), at, strength);
        }
    }
}

impl ScreenCamera {
    pub fn with_the_pointer(settings: Rc<dyn SettingsStore>) -> ScreenCamera {
        let pointing = Pointing {
            settings,
            marks_clicks: Cell::new(false),
            click: RefCell::default(),
            since: Instant::now(),
        };

        ScreenCamera { pointing: Some(pointing), ..ScreenCamera::default() }
    }
}

impl AreaCamera for ScreenCamera {
    fn shoot(&self, area: Rect, film: Vec<u32>) -> Option<Image> {
        let kept = self.frame.take().filter(|frame| frame.size() == area.size());

        if let Some(pointing) = self.pointing.as_ref().filter(|_| kept.is_none()) {
            pointing.marks_clicks.set(pointing.settings.load().marks_clicks);
        }

        let mut frame = kept.map_or_else(|| Frame::blank(area.size()), Ok).ok()?;
        frame.recapture(area).ok()?;

        if let Some(pointing) = &self.pointing {
            pointing.draw(&mut frame, area);
        }

        let image = frame.image_on(film);
        self.frame.replace(Some(frame));

        Some(image)
    }

    fn rest(&self) {
        self.frame.take();
    }
}
