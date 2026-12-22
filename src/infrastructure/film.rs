use std::{
    collections::VecDeque,
    path::Path,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{self, Receiver, Sender, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use windows::core::Result;

use super::{
    frame::Frame,
    speaker::Speaker,
    video_file::{MediaFoundation, in_media_foundation},
    video_reel::{Reel, SoundReel, UNITS_PER_MILLISECOND},
};
use crate::{
    application::ports::{Film, FilmFacts, FilmNews, Wake},
    domain::{
        geometry::{Point, Rect, Size},
        image::Image,
        montage::Millis,
        sound::{SOUND_BITRATE, SOUND_CHANNELS, part_between, peak_of},
    },
};

const NANOSECONDS_PER_UNIT: u64 = 100;
const SHORT_NAP: Duration = Duration::from_millis(4);
const LONGEST_FREEZE: Duration = Duration::from_millis(250);
const LOUDNESS_STEPS: usize = 2_000;
const ROOM_FOR_NEIGHBORS: usize = 96_000_000;

enum Order {
    Show(Millis),
    Play { from: Millis, until: Millis },
    Pause,
    Silence(bool),
}

struct LookOver {
    pictures: usize,
    height: i32,
}

struct Bulletin {
    news: Mutex<Vec<FilmNews>>,
    wake: Wake,
}

impl Bulletin {
    fn held(&self) -> MutexGuard<'_, Vec<FilmNews>> {
        self.news.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tell(&self, latest: FilmNews) {
        let mut news = self.held();

        if matches!(latest, FilmNews::Shown { .. }) {
            news.retain(|older| !matches!(older, FilmNews::Shown { .. }));
        }

        news.push(latest);
        drop(news);
        (self.wake)();
    }
}

pub struct Mp4Film {
    orders: Sender<Order>,
    lookouts: Sender<LookOver>,
    bulletin: Arc<Bulletin>,
}

impl Mp4Film {
    pub fn open(video: &Path, wake: Wake) -> Mp4Film {
        let bulletin = Arc::new(Bulletin { news: Mutex::default(), wake });
        let (orders, arriving) = mpsc::channel();
        let (lookouts, wanted) = mpsc::channel();
        let (for_the_player, for_the_scout) = (Arc::clone(&bulletin), Arc::clone(&bulletin));
        let (played, scouted) = (video.to_path_buf(), video.to_path_buf());
        thread::spawn(move || play_film(&played, arriving, for_the_player));
        thread::spawn(move || scout_film(&scouted, &wanted, &for_the_scout));

        Mp4Film { orders, lookouts, bulletin }
    }
}

impl Film for Mp4Film {
    fn news(&self) -> Vec<FilmNews> {
        std::mem::take(&mut self.bulletin.held())
    }

    fn show(&self, at: Millis) {
        let _ = self.orders.send(Order::Show(at));
    }

    fn play(&self, from: Millis, until: Millis) {
        let _ = self.orders.send(Order::Play { from, until });
    }

    fn pause(&self) {
        let _ = self.orders.send(Order::Pause);
    }

    fn silence(&self, is_silent: bool) {
        let _ = self.orders.send(Order::Silence(is_silent));
    }

    fn look_over(&self, pictures: usize, height: i32) {
        let _ = self.lookouts.send(LookOver { pictures, height });
    }
}

pub fn facts_of(video: &Path) -> Option<FilmFacts> {
    let video = video.to_path_buf();

    let reading = thread::spawn(move || {
        let mut facts = None;

        in_media_foundation(|foundation| {
            let sound = SoundReel::open(foundation, &video, SOUND_BITRATE).ok();
            let reel = Reel::open(foundation, &video).ok();
            facts = reel.map(|reel| facts_in(&reel, sound.is_some())).filter(|facts| facts.length > 0);

            facts.is_some()
        });

        facts
    });

    reading.join().ok().flatten()
}

fn facts_in(reel: &Reel, has_sound: bool) -> FilmFacts {
    FilmFacts {
        size: reel.picture().size,
        length: reel.length() / UNITS_PER_MILLISECOND,
        has_sound,
    }
}

fn play_film(video: &Path, orders: Receiver<Order>, bulletin: Arc<Bulletin>) {
    let has_played = in_media_foundation(|foundation| {
        let Ok(mut player) = Player::open(foundation, video, orders, Arc::clone(&bulletin)) else {
            return false;
        };

        player.follow_orders();

        true
    });

    if !has_played {
        bulletin.tell(FilmNews::Failed);
    }
}

struct Player {
    reel: Reel,
    sound: Option<Soundtrack>,
    orders: Receiver<Order>,
    bulletin: Arc<Bulletin>,
    is_silent: bool,
}

impl Player {
    fn open(
        foundation: &MediaFoundation,
        video: &Path,
        orders: Receiver<Order>,
        bulletin: Arc<Bulletin>,
    ) -> Result<Player> {
        let reel = Reel::open(foundation, video)?.remembering(ROOM_FOR_NEIGHBORS);
        let sound = SoundReel::open(foundation, video, SOUND_BITRATE).ok().map(Soundtrack::new);

        bulletin.tell(FilmNews::Opened(facts_in(&reel, sound.is_some())));

        Ok(Player { reel, sound, orders, bulletin, is_silent: false })
    }

    fn follow_orders(&mut self) {
        let mut next = self.orders.recv().ok();

        while let Some(order) = next {
            next = self.obey(self.latest_after(order)).or_else(|| self.orders.recv().ok());
        }
    }

    fn latest_after(&self, order: Order) -> Order {
        let mut latest = order;

        while matches!(latest, Order::Show(_)) {
            let Ok(newer) = self.orders.try_recv() else {
                return latest;
            };

            latest = newer;
        }

        latest
    }

    fn obey(&mut self, order: Order) -> Option<Order> {
        match order {
            Order::Show(at) => self.show(at),
            Order::Play { from, until } => {
                return self.play(from * UNITS_PER_MILLISECOND, until * UNITS_PER_MILLISECOND);
            }
            Order::Pause => {}
            Order::Silence(is_silent) => self.is_silent = is_silent,
        }

        None
    }

    fn show(&mut self, at: Millis) {
        let last = self.reel.length() - 1;
        self.reel.go_to((at * UNITS_PER_MILLISECOND).min(last));
        self.deliver();
    }

    fn deliver(&self) {
        if let Some((picture, at)) = self.reel.image() {
            self.bulletin.tell(FilmNews::Shown { picture, at: at / UNITS_PER_MILLISECOND });
        }
    }

    fn play(&mut self, from: i64, until: i64) -> Option<Order> {
        self.reel.go_to(from);
        self.sound.iter_mut().for_each(|sound| sound.cue(from, until));
        self.feed();
        self.sound.iter().for_each(Soundtrack::start);
        let started = Instant::now();
        let order = self.play_on(started, from, until);
        self.sound.iter_mut().for_each(Soundtrack::stop);

        order
    }

    fn play_on(&mut self, started: Instant, from: i64, until: i64) -> Option<Order> {
        let mut delivered = started;

        loop {
            let (at, ends) = self.reel.span().unwrap_or((until, until));

            if let Some(order) = self.wait_until(started + since(from, at)) {
                return Some(order);
            }

            let is_late = started.elapsed() > since(from, ends);

            if !is_late || delivered.elapsed() > LONGEST_FREEZE {
                self.deliver();
                delivered = Instant::now();
            }

            if ends >= until || !self.reel.step() {
                let order = self.wait_until(started + since(from, until.min(ends)));
                self.bulletin.tell(FilmNews::Ended);
                return order;
            }
        }
    }

    fn wait_until(&mut self, due: Instant) -> Option<Order> {
        loop {
            match self.orders.try_recv() {
                Ok(Order::Silence(is_silent)) => self.is_silent = is_silent,
                Ok(order) => return Some(order),
                Err(TryRecvError::Disconnected) => return Some(Order::Pause),
                Err(TryRecvError::Empty) => {}
            }

            self.feed();
            let left = due.saturating_duration_since(Instant::now());

            if left.is_zero() {
                return None;
            }

            thread::sleep(left.min(SHORT_NAP));
        }
    }

    fn feed(&mut self) {
        let is_silent = self.is_silent;
        self.sound.iter_mut().for_each(|sound| sound.feed(is_silent));
    }
}

fn since(from: i64, at: i64) -> Duration {
    Duration::from_nanos((at - from).max(0) as u64 * NANOSECONDS_PER_UNIT)
}

struct Soundtrack {
    reel: SoundReel,
    speaker: Option<Speaker>,
    waiting: VecDeque<i16>,
    from: i64,
    until: i64,
    has_ended: bool,
}

impl Soundtrack {
    fn new(reel: SoundReel) -> Soundtrack {
        Soundtrack {
            reel,
            speaker: None,
            waiting: VecDeque::new(),
            from: 0,
            until: 0,
            has_ended: false,
        }
    }

    fn cue(&mut self, from: i64, until: i64) {
        self.waiting.clear();
        (self.from, self.until) = (from, until);
        self.has_ended = !self.reel.go_to(from);
        self.speaker = Speaker::open().ok();
    }

    fn start(&self) {
        self.speaker.iter().for_each(|speaker| _ = speaker.start());
    }

    fn stop(&mut self) {
        self.speaker = None;
    }

    fn feed(&mut self, is_silent: bool) {
        let Some(room) = self.speaker.as_ref().map(Speaker::room) else {
            return;
        };

        while self.waiting.len() < room && !self.has_ended {
            self.read_more();
        }

        let ready = room.min(self.waiting.len()) / SOUND_CHANNELS * SOUND_CHANNELS;
        let volume = i16::from(!is_silent);
        let samples: Vec<i16> = self.waiting.drain(..ready).map(|sample| sample * volume).collect();

        if let Some(speaker) = self.speaker.as_ref().filter(|_| !samples.is_empty()) {
            let _ = speaker.write(&samples);
        }
    }

    fn read_more(&mut self) {
        let Some((samples, at)) = self.reel.step() else {
            self.has_ended = true;
            return;
        };

        self.waiting.extend(part_between(&samples, at, self.from, self.until));
        self.has_ended = at >= self.until;
    }
}

fn scout_film(video: &Path, wanted: &Receiver<LookOver>, bulletin: &Bulletin) {
    in_media_foundation(|foundation| {
        let Ok(mut reel) = Reel::open(foundation, video) else {
            return false;
        };

        let length = reel.length();
        let mut next = wanted.recv().ok();
        let mut has_heard = false;

        while let Some(order) = next {
            next = look_over(&mut reel, &order, length, (wanted, bulletin));

            if next.is_none() && !has_heard {
                has_heard = true;
                bulletin.tell(FilmNews::Loudness(loudness_of(foundation, video, length)));
            }

            next = next.or_else(|| wanted.recv().ok());
        }

        true
    });
}

fn look_over(
    reel: &mut Reel,
    order: &LookOver,
    length: i64,
    (wanted, bulletin): (&Receiver<LookOver>, &Bulletin),
) -> Option<LookOver> {
    let count = order.pictures as i64;

    for index in 0..count {
        if let Some(newer) = wanted.try_iter().last() {
            return Some(newer);
        }

        reel.go_to(length * (2 * index + 1) / (2 * count));

        if let Some(picture) = reel.image().and_then(|(picture, _)| shrunk(&picture, order.height).ok()) {
            bulletin.tell(FilmNews::StripPicture { index: index as usize, picture });
        }
    }

    None
}

fn shrunk(picture: &Image, height: i32) -> Result<Image> {
    let source = Frame::from_image(picture)?;
    let size = Size {
        width: (height * picture.width / picture.height.max(1)).max(1),
        height,
    };
    let mut small = Frame::blank(size)?;
    small.stretch(&source, source.bounds(), Rect::sized(Point::default(), size));

    Ok(small.image())
}

fn loudness_of(foundation: &MediaFoundation, video: &Path, length: i64) -> Vec<f32> {
    let Ok(sound) = SoundReel::open(foundation, video, SOUND_BITRATE) else {
        return Vec::new();
    };

    let mut loudness = vec![0.0; LOUDNESS_STEPS];

    while let Some((samples, at)) = sound.step() {
        let step = (at.max(0) * LOUDNESS_STEPS as i64 / length.max(1)) as usize;
        let place = &mut loudness[step.min(LOUDNESS_STEPS - 1)];
        *place = peak_of(&samples).max(*place);
    }

    loudness
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn a_long_video_jumps_quickly_and_plays_in_step_with_the_clock() {
        let video = std::path::PathBuf::from(std::env::var("VIDEO").unwrap());
        let (woken, waking) = mpsc::channel();
        let film = Mp4Film::open(&video, Arc::new(move || _ = woken.send(())));

        let mut told = VecDeque::new();

        let mut next_shown = || {
            loop {
                while let Some(news) = told.pop_front() {
                    match news {
                        FilmNews::Shown { at, .. } => return Some(at),
                        FilmNews::Ended => return None,
                        FilmNews::Opened(facts) => println!("{facts:?}"),
                        _ => {}
                    }
                }

                waking.recv_timeout(Duration::from_secs(20)).unwrap();
                told.extend(film.news());
            }
        };

        for at in [0, 5_000, 5_040, 5_300, 2_000, 9_000, 100, 4_900] {
            let asked = Instant::now();
            film.show(at);
            println!("asked {at}, shown {:?} after {:?}", next_shown(), asked.elapsed());
        }

        film.silence(true);
        film.play(1_000, 4_000);
        let started = Instant::now();
        let mut lags = Vec::new();

        while let Some(at) = next_shown() {
            lags.push(started.elapsed().as_millis() as i64 - (at - 1_000));
        }

        println!(
            "{} frames in {:?}, lag {:?}..{:?}",
            lags.len(),
            started.elapsed(),
            lags.iter().min(),
            lags.iter().max()
        );
        assert!(lags.len() >= 60 && (2_900..3_400).contains(&started.elapsed().as_millis()));
        let asked = Instant::now();
        film.look_over(12, 54);
        let (mut pictures, mut is_done) = (0, false);

        while !is_done {
            waking.recv_timeout(Duration::from_secs(20)).unwrap();
            let news = film.news();
            pictures += news.iter().filter(|news| matches!(news, FilmNews::StripPicture { .. })).count();
            is_done = news.iter().any(|news| matches!(news, FilmNews::Loudness(_)));
        }

        println!("{pictures} pictures and the loudness after {:?}", asked.elapsed());
    }
}
