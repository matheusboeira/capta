use std::{
    cmp::Reverse,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

use rten::ThreadPool;
use rten_tensor::NdTensor;

use crate::{
    Failure,
    area::Area,
    extras::Extras,
    ink::Ink,
    picture::{CHANNELS, Picture},
    read_line::ReadLine,
    script::Script,
};

const HEIGHT: usize = 48;
const SQUEEZE: f32 = 0.8;
const ROOMY: f32 = 1.2;
const MOST_LETTERS_PER_STEP: f32 = 0.68;
const NARROWEST: usize = 160;
const SIDE_STEP: usize = 8;
const HALF_BRIGHTNESS: f32 = 127.5;
const THREADS_PER_LANE: usize = 2;

pub struct Recognizer {
    latin: Script,
    extras: Extras,
    lanes: Vec<Arc<ThreadPool>>,
}

impl Recognizer {
    pub fn new(extras: Extras) -> Result<Recognizer, Failure> {
        let lanes = thread::available_parallelism().map_or(1, usize::from) / THREADS_PER_LANE;

        Ok(Recognizer {
            latin: Script::latin()?,
            extras,
            lanes: (0..lanes.max(1)).map(|_| Arc::new(ThreadPool::with_num_threads(THREADS_PER_LANE))).collect(),
        })
    }

    pub fn read_all(&self, picture: &Picture, areas: &[Area]) -> Result<Vec<ReadLine>, Failure> {
        let mut longest_first = areas.to_vec();
        longest_first.sort_by_key(|area| Reverse(Stretch::of(*area, SQUEEZE).width()));
        let next = AtomicUsize::new(0);
        let lines = Mutex::new(Vec::with_capacity(areas.len()));

        let read_on = |lane: &Arc<ThreadPool>| {
            while let Some(area) = longest_first.get(next.fetch_add(1, Ordering::Relaxed)) {
                let line = self.read(picture, *area, lane);
                lines.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(line);
            }
        };

        thread::scope(|scope| {
            for lane in self.lanes.iter().take(areas.len()) {
                scope.spawn(|| read_on(lane));
            }
        });

        lines.into_inner().unwrap_or_else(|poisoned| poisoned.into_inner()).into_iter().collect()
    }

    fn read(&self, picture: &Picture, area: Area, lane: &Arc<ThreadPool>) -> Result<ReadLine, Failure> {
        let stretch = Stretch::of(area, SQUEEZE);
        let input = stretched(picture, stretch);
        let line = ReadLine {
            area,
            letters: self.latin.read(&input, stretch.across, lane)?,
        };
        let is_crowded = stretch.is_crowded_by(line.letters.len());

        if line.is_whole(&Ink::of(picture, area)) {
            return if is_crowded { self.with_room(picture, line, lane) } else { Ok(line) };
        }

        let line = self.extras.read_again(line, |script| script.read(&input, stretch.across, lane).ok());

        if line.is_foreign() { Ok(line) } else { self.with_room(picture, line, lane) }
    }

    fn with_room(&self, picture: &Picture, line: ReadLine, lane: &Arc<ThreadPool>) -> Result<ReadLine, Failure> {
        let stretch = Stretch::of(line.area, ROOMY);
        let letters = self.latin.read(&stretched(picture, stretch), stretch.across, lane)?;
        let again = ReadLine { letters, ..line };

        Ok(if again.weight() > line.weight() { again } else { line })
    }
}

#[derive(Clone, Copy)]
struct Stretch {
    area: Area,
    across: f32,
    down: f32,
}

impl Stretch {
    fn of(area: Area, squeeze: f32) -> Stretch {
        let down = HEIGHT as f32 / area.height();

        Stretch { area, across: down * squeeze, down }
    }

    fn width(&self) -> usize {
        (self.area.width() * self.across).ceil() as usize
    }

    fn is_crowded_by(&self, letters: usize) -> bool {
        (letters * SIDE_STEP) as f32 > MOST_LETTERS_PER_STEP * self.width() as f32
    }
}

fn stretched(picture: &Picture, stretch: Stretch) -> NdTensor<f32, 4> {
    let Stretch { area, across, down } = stretch;
    let written = stretch.width();
    let width = written.max(NARROWEST).next_multiple_of(SIDE_STEP);
    let samples = (1.0 / across).ceil().max(1.0) as usize;
    let mut input = NdTensor::zeros([1, CHANNELS, HEIGHT, width]);

    for y in 0..HEIGHT {
        for x in 0..written {
            let color = averaged(samples, |right, below| {
                picture.blended(area.left + (x as f32 + right) / across, area.top + (y as f32 + below) / down)
            });

            for channel in 0..CHANNELS {
                input[[0, channel, y, x]] = color[channel] / HALF_BRIGHTNESS - 1.0;
            }
        }
    }

    input
}

fn averaged(samples: usize, color_at: impl Fn(f32, f32) -> [f32; CHANNELS]) -> [f32; CHANNELS] {
    let place = |index: usize| (index as f32 + 0.5) / samples as f32;
    let mut total = [0.0; CHANNELS];

    for index in 0..samples * samples {
        let color = color_at(place(index % samples), place(index / samples));
        total = std::array::from_fn(|channel| total[channel] + color[channel]);
    }

    total.map(|sum| sum / (samples * samples) as f32)
}

#[cfg(test)]
mod tests {
    use rten_tensor::prelude::*;

    use super::*;
    use crate::picture::tests::painted;

    fn squeezed(right: f32, bottom: f32) -> Stretch {
        Stretch::of(Area { left: 0.0, top: 0.0, right, bottom }, SQUEEZE)
    }

    #[test]
    fn a_line_with_more_letters_than_the_model_can_tell_apart_is_crowded() {
        let line = squeezed(200.0, 20.0);

        assert_eq!((line.width(), line.is_crowded_by(32), line.is_crowded_by(33)), (384, false, true));
    }

    #[test]
    fn a_line_is_brought_to_the_height_of_the_model_and_padded_when_it_is_short() {
        let picture = painted(60, 24, |x, _| if x < 30 { 0 } else { 255 });
        let input = stretched(&picture, squeezed(60.0, 24.0));

        assert_eq!(input.shape(), [1, CHANNELS, HEIGHT, NARROWEST]);
        assert_eq!((input[[0, 0, 20, 10]], input[[0, 0, 20, 90]], input[[0, 0, 20, 100]]), (-1.0, 1.0, 0.0));
    }

    #[test]
    fn a_large_line_is_averaged_and_not_skipped_over() {
        let picture = painted(400, 192, |x, _| [0, 255][x % 2]);
        let input = stretched(&picture, squeezed(400.0, 192.0));

        assert!(input[[0, 0, 24, 40]].abs() < 0.2);
    }
}
