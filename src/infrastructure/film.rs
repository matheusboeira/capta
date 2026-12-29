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
    glimpses::{Album, Gathering},
    resampling::fitted,
    speaker::Speaker,
    video_file::{MediaFoundation, in_media_foundation},
    video_reel::{Reel, SoundReel, UNITS_PER_MILLISECOND, first_millisecond_of},
};
use crate::{
    application::ports::{Film, FilmFacts, FilmNews, Neighbor, Wake},
    domain::{
        geometry::{Point, Rect, Size},
        image::Image,
        montage::{Millis, Stay},
        sound::{SOUND_BITRATE, SOUND_CHANNELS, part_between, peak_of},
    },
};

const NANOSECONDS_PER_UNIT: u64 = 100;
const SHORT_NAP: Duration = Duration::from_millis(4);
const LONGEST_FREEZE: Duration = Duration::from_millis(250);
const REST_OF_THE_POINTER: Duration = Duration::from_millis(40);
const LOUDNESS_STEPS: usize = 2_000;
const ROOM_FOR_NEIGHBORS: usize = 96_000_000;

enum Order {
    Show(Millis),
    Step(Neighbor),
    Play(Vec<Stay>),
    Pause,
    Silence(bool),
}

struct LookOver {
    pictures: usize,
    height: i32,
}

struct Bulletin {
    news: Mutex<Vec<FilmNews>>,
    room: Mutex<Size>,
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

    fn room(&self) -> MutexGuard<'_, Size> {
        self.room.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn show(&self, picture: Image, at: i64) {
        let room = *self.room();
        let fitted = fitted(&picture, room);
        self.tell(FilmNews::Shown { picture, fitted, at: first_millisecond_of(at) });
    }
}

pub struct Mp4Film {
    orders: Sender<Order>,
    lookouts: Sender<LookOver>,
    bulletin: Arc<Bulletin>,
}

impl Mp4Film {
    pub fn open(video: &Path, wake: Wake) -> Mp4Film {
        let bulletin = Arc::new(Bulletin { news: Mutex::default(), room: Mutex::default(), wake });
        let (orders, arriving) = mpsc::channel();
        let (lookouts, wanted) = mpsc::channel();
        let album = Album::default();
        let (for_the_player, for_the_scout) = (Arc::clone(&bulletin), Arc::clone(&bulletin));
        let (seen, gathered) = (album.clone(), album);
        let (played, scouted) = (video.to_path_buf(), video.to_path_buf());
        thread::spawn(move || play_film(&played, arriving, (for_the_player, seen)));
        thread::spawn(move || scout_film(&scouted, &wanted, (&for_the_scout, gathered)));

        Mp4Film { orders, lookouts, bulletin }
    }
}

impl Film for Mp4Film {
    fn news(&self) -> Vec<FilmNews> {
        std::mem::take(&mut self.bulletin.held())
    }

    fn fit(&self, size: Size) {
        *self.bulletin.room() = size;
    }

    fn show(&self, at: Millis) {
        let _ = self.orders.send(Order::Show(at));
    }

    fn step(&self, to: Neighbor) {
        let _ = self.orders.send(Order::Step(to));
    }

    fn play(&self, pieces: Vec<Stay>) {
        let _ = self.orders.send(Order::Play(pieces));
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
    read_from(video, |_, facts| Some(facts))
}

pub fn cover_of(video: &Path) -> Option<(FilmFacts, Image)> {
    read_from(video, |reel, facts| {
        reel.go_to(0);

        reel.image().map(|(picture, _)| (facts, picture))
    })
}

fn read_from<T: Send + 'static>(video: &Path, read: fn(&mut Reel, FilmFacts) -> Option<T>) -> Option<T> {
    let video = video.to_path_buf();

    let reading = thread::spawn(move || {
        let mut found = None;

        in_media_foundation(|foundation| {
            let sound = SoundReel::open(foundation, &video, SOUND_BITRATE).ok();

            let Ok(mut reel) = Reel::open(foundation, &video) else {
                return false;
            };

            let facts = facts_in(&reel, sound.is_some());
            found = Some(facts).filter(|facts| facts.length > 0).and_then(|facts| read(&mut reel, facts));

            found.is_some()
        });

        found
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

fn play_film(video: &Path, orders: Receiver<Order>, (bulletin, album): (Arc<Bulletin>, Album)) {
    let has_played = in_media_foundation(|foundation| {
        let Ok(mut player) = Player::open(foundation, video, orders, (Arc::clone(&bulletin), album)) else {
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
    album: Album,
    is_silent: bool,
    shown: i64,
}

impl Player {
    fn open(
        foundation: &MediaFoundation,
        video: &Path,
        orders: Receiver<Order>,
        (bulletin, album): (Arc<Bulletin>, Album),
    ) -> Result<Player> {
        let reel = Reel::open(foundation, video)?.remembering(ROOM_FOR_NEIGHBORS);
        let sound = SoundReel::open(foundation, video, SOUND_BITRATE).ok().map(Soundtrack::new);

        bulletin.tell(FilmNews::Opened(facts_in(&reel, sound.is_some())));

        Ok(Player {
            reel,
            sound,
            orders,
            bulletin,
            album,
            is_silent: false,
            shown: 0,
        })
    }

    fn follow_orders(&mut self) {
        self.obey_all(|orders| orders.try_recv().ok());
        self.sound.iter_mut().for_each(Soundtrack::ready_the_speaker);
        self.obey_all(|orders| orders.recv().ok());
    }

    fn obey_all(&mut self, following: fn(&Receiver<Order>) -> Option<Order>) {
        let mut next = self.orders.recv().ok();

        while let Some(order) = next {
            next = self.obey(order).or_else(|| following(&self.orders));
        }
    }

    fn obey(&mut self, order: Order) -> Option<Order> {
        match order {
            Order::Show(at) => return self.show(at),
            Order::Step(to) => self.step(to),
            Order::Play(pieces) => return self.play(&pieces.into_iter().map(in_units).collect::<Vec<Stay>>()),
            Order::Pause => {}
            Order::Silence(is_silent) => self.is_silent = is_silent,
        }

        None
    }

    fn show(&mut self, asked: Millis) -> Option<Order> {
        let at = (asked * UNITS_PER_MILLISECOND).min(self.reel.length() - 1);
        let waiting = self.orders.try_recv().ok();

        if asks_for_another(&waiting) {
            return waiting;
        }

        if waiting.is_none() && !self.reel.is_at_hand(at) && self.show_a_glimpse_of(at) {
            return self.show_once_the_pointer_rests(at);
        }

        self.reel.go_to(at);
        self.deliver();

        waiting
    }

    fn show_once_the_pointer_rests(&mut self, at: i64) -> Option<Order> {
        let mut waiting = self.orders.recv_timeout(REST_OF_THE_POINTER).ok();
        let (reel, orders) = (&mut self.reel, &self.orders);

        let has_arrived = !asks_for_another(&waiting)
            && reel.go_to_while(at, || {
                waiting = waiting.take().or_else(|| orders.try_recv().ok());

                !asks_for_another(&waiting)
            });

        if has_arrived {
            self.deliver();
        }

        waiting
    }

    fn show_a_glimpse_of(&self, at: i64) -> bool {
        let Some(picture) = self.album.near(at) else {
            return false;
        };

        self.bulletin.show(picture, at);

        true
    }

    fn step(&mut self, to: Neighbor) {
        self.reel.go_to(self.shown);

        match to {
            Neighbor::Previous => self.reel.step_back(),
            Neighbor::Next => _ = self.reel.step(),
        }

        self.deliver();
    }

    fn deliver(&mut self) {
        if let Some((picture, at)) = self.reel.image() {
            self.shown = at;
            self.bulletin.show(picture, at);
        }
    }

    fn play(&mut self, pieces: &[Stay]) -> Option<Order> {
        self.reel.go_to(pieces.first().map_or(0, |piece| piece.from));
        self.sound.iter_mut().for_each(|sound| sound.cue(pieces));
        self.feed();
        self.sound.iter().for_each(Soundtrack::start);
        let order = self.play_in_a_row(pieces);
        self.sound.iter().for_each(Soundtrack::stop);

        if order.is_none() {
            self.bulletin.tell(FilmNews::Ended);
        }

        order
    }

    fn play_in_a_row(&mut self, pieces: &[Stay]) -> Option<Order> {
        let mut started = Instant::now();

        for piece in pieces {
            self.jump_to(piece.from);

            if let Some(order) = self.play_on(started, *piece) {
                return Some(order);
            }

            started += since(piece.from, piece.to);
        }

        None
    }

    fn jump_to(&mut self, at: i64) {
        let (sound, is_silent) = (&mut self.sound, self.is_silent);

        self.reel.go_to_while(at, || {
            sound.iter_mut().for_each(|sound| sound.feed(is_silent));

            true
        });
    }

    fn play_on(&mut self, started: Instant, Stay { from, to: until }: Stay) -> Option<Order> {
        let mut delivered = started;

        loop {
            let (at, ends) = self.reel.span().unwrap_or((until, until));

            if let Some(order) = self.wait_until(started + since(from, at.min(until))) {
                return Some(order);
            }

            if at >= until {
                return None;
            }

            let is_late = started.elapsed() > since(from, ends);

            if !is_late || delivered.elapsed() > LONGEST_FREEZE {
                self.deliver();
                delivered = Instant::now();
            }

            if ends >= until || !self.reel.step() {
                return self.wait_until(started + since(from, until.min(ends)));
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

fn asks_for_another(waiting: &Option<Order>) -> bool {
    matches!(waiting, Some(Order::Show(_)))
}

fn in_units(stay: Stay) -> Stay {
    Stay {
        from: stay.from * UNITS_PER_MILLISECOND,
        to: stay.to * UNITS_PER_MILLISECOND,
    }
}

fn since(from: i64, at: i64) -> Duration {
    Duration::from_nanos((at - from).max(0) as u64 * NANOSECONDS_PER_UNIT)
}

struct Soundtrack {
    reel: SoundReel,
    speaker: Option<Speaker>,
    waiting: VecDeque<i16>,
    pieces: VecDeque<Stay>,
}

impl Soundtrack {
    fn new(reel: SoundReel) -> Soundtrack {
        Soundtrack {
            reel,
            speaker: None,
            waiting: VecDeque::new(),
            pieces: VecDeque::new(),
        }
    }

    fn cue(&mut self, pieces: &[Stay]) {
        self.waiting.clear();
        self.pieces = pieces.iter().copied().collect();
        self.go_to_the_piece();
        self.ready_the_speaker();
    }

    fn ready_the_speaker(&mut self) {
        self.speaker = self.speaker.take().filter(Speaker::is_ready_again).or_else(|| Speaker::open().ok());
    }

    fn go_to_the_piece(&mut self) {
        let is_there = self.pieces.front().is_some_and(|piece| self.reel.go_to(piece.from));

        if !is_there {
            self.pieces.clear();
        }
    }

    fn start(&self) {
        self.speaker.iter().for_each(|speaker| _ = speaker.start());
    }

    fn stop(&self) {
        self.speaker.iter().for_each(Speaker::stop);
    }

    fn feed(&mut self, is_silent: bool) {
        let Some(room) = self.speaker.as_ref().map(Speaker::room) else {
            return;
        };

        while self.waiting.len() < room && !self.pieces.is_empty() {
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
        let Some((piece, (samples, at))) = self.pieces.front().copied().zip(self.reel.step()) else {
            self.pieces.clear();
            return;
        };

        self.waiting.extend(part_between(&samples, at, piece.from, piece.to));

        if at >= piece.to {
            self.pieces.pop_front();
            self.go_to_the_piece();
        }
    }
}

fn scout_film(video: &Path, wanted: &Receiver<LookOver>, (bulletin, album): (&Bulletin, Album)) {
    in_media_foundation(|foundation| {
        let mut gathering = None;
        let mut has_heard = false;

        while let Ok(order) = wanted.recv() {
            let Ok(mut reel) = Reel::open(foundation, video) else {
                return false;
            };

            let gathering = gathering.get_or_insert_with(|| Gathering::of(&reel, album.clone()));
            let mut next = Some(order);

            while let Some(order) = next {
                next = look_over(&mut reel, &order, (wanted, bulletin));

                if next.is_none() && !has_heard {
                    has_heard = true;
                    bulletin.tell(FilmNews::Loudness(loudness_of(foundation, video, reel.length())));
                }

                next = next.or_else(|| asked_while_gathering(gathering, &mut reel, wanted));
            }
        }

        true
    });
}

fn asked_while_gathering(gathering: &mut Gathering, reel: &mut Reel, wanted: &Receiver<LookOver>) -> Option<LookOver> {
    while gathering.takes_another(reel) {
        match wanted.try_recv() {
            Err(TryRecvError::Empty) => {}
            other => return other.ok(),
        }
    }

    None
}

fn look_over(
    reel: &mut Reel,
    order: &LookOver,
    (wanted, bulletin): (&Receiver<LookOver>, &Bulletin),
) -> Option<LookOver> {
    let (count, length) = (order.pictures as i64, reel.length());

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
    use crate::infrastructure::video_file::tests::record_a_white_screen_with_a_tone_after_the_cue;

    #[test]
    #[ignore]
    fn the_pieces_of_a_video_play_one_right_after_the_other() {
        let video = std::env::temp_dir().join("capta-played-pieces.mp4");
        assert!(record_a_white_screen_with_a_tone_after_the_cue(&video));
        let pieces = [(300, 800), (2_000, 2_400), (2_600, 3_000)].map(|(from, to)| Stay { from, to });
        let (woken, waking) = mpsc::channel();
        let film = Mp4Film::open(&video, Arc::new(move || _ = woken.send(())));
        film.silence(true);
        film.play(pieces.to_vec());
        let (mut shown, mut started, mut has_ended) = (Vec::new(), None, false);

        while !has_ended {
            waking.recv_timeout(Duration::from_secs(20)).unwrap();

            for news in film.news() {
                match news {
                    FilmNews::Shown { at, .. } => {
                        let started = started.get_or_insert_with(Instant::now);
                        shown.push((at, started.elapsed().as_millis() as Millis));
                    }
                    FilmNews::Ended => has_ended = true,
                    _ => {}
                }
            }
        }

        let took = started.unwrap().elapsed().as_millis();
        println!("{shown:?} in {took} ms");
        let _ = std::fs::remove_file(&video);
        let is_kept = |at: Millis| pieces.iter().any(|piece| at > piece.from - 40 && at < piece.to);

        assert!(shown.iter().all(|(at, _)| is_kept(*at)));
        assert!(shown.len() >= 30 && (1_200..1_500).contains(&took));
    }

    #[test]
    #[ignore]
    fn a_fast_drag_shows_every_place_it_goes_through_and_ends_on_the_real_picture() {
        let video = std::env::temp_dir().join("capta-dragged-film.mp4");
        assert!(record_a_white_screen_with_a_tone_after_the_cue(&video));
        let album = Album::default();

        assert!(in_media_foundation(|foundation| {
            let mut reel = Reel::open(foundation, &video).unwrap();
            let mut gathering = Gathering::of(&reel, album.clone());
            while gathering.takes_another(&mut reel) {}

            true
        }));

        let (woken, waking) = mpsc::channel();
        let bulletin = Arc::new(Bulletin {
            news: Mutex::default(),
            room: Mutex::new(Size { width: 100, height: 75 }),
            wake: Arc::new(move || _ = woken.send(())),
        });
        let (orders, arriving) = mpsc::channel();
        let (played, told) = (video.clone(), Arc::clone(&bulletin));
        let playing = thread::spawn(move || play_film(&played, arriving, (told, album)));

        let shown = |patience: u64| {
            let is_woken = waking.recv_timeout(Duration::from_millis(patience)).is_ok();
            let news = std::mem::take(&mut *bulletin.held());
            let found = news.into_iter().find_map(|news| match news {
                FilmNews::Shown { fitted, at, .. } => Some((fitted.bgra_pixels[0] & 0xFF, at)),
                _ => None,
            });

            is_woken.then_some(found)
        };

        assert_eq!(shown(20_000), Some(None));

        for asked in [2_500, 300, 2_700, 200, 1_900, 100, 2_800] {
            orders.send(Order::Show(asked)).unwrap();
            let (light, at) = shown(1_000).unwrap().unwrap();

            assert_eq!(at, asked);
            assert!(light.abs_diff([0x20, 0xFF][usize::from(asked > 1_000)]) < 0x40, "{asked} {light:X}");
        }

        let (_, at) = shown(1_000).unwrap().unwrap();
        assert!((2_760..=2_800).contains(&at), "{at}");
        assert_eq!(shown(200), None);

        drop(orders);
        playing.join().unwrap();
        let _ = std::fs::remove_file(&video);
    }

    #[test]
    #[ignore]
    fn a_video_with_sound_starts_to_play_at_once_the_first_time_and_after_a_pause() {
        let video = std::env::temp_dir().join("capta-played-at-once.mp4");
        assert!(record_a_white_screen_with_a_tone_after_the_cue(&video));
        let (woken, waking) = mpsc::channel();
        let film = Mp4Film::open(&video, Arc::new(move || _ = woken.send(())));

        let wait_for_a_picture = || {
            while !film.news().iter().any(|news| matches!(news, FilmNews::Shown { .. })) {
                waking.recv_timeout(Duration::from_secs(20)).unwrap();
            }
        };

        film.show(0);
        film.silence(true);
        wait_for_a_picture();

        for _ in 0..3 {
            thread::sleep(Duration::from_secs(1));
            drop(film.news());
            let asked = Instant::now();
            film.play(vec![Stay { from: 0, to: 3_000 }]);
            wait_for_a_picture();
            let took = asked.elapsed();
            film.pause();

            println!("the first picture after {took:?}");
            assert!(took < Duration::from_millis(100));
        }

        drop(film);
        let _ = std::fs::remove_file(&video);
    }

    #[test]
    #[ignore]
    fn the_strip_comes_again_in_another_size_after_the_whole_video_was_looked_over() {
        let video = std::env::temp_dir().join("capta-strip-again.mp4");
        assert!(record_a_white_screen_with_a_tone_after_the_cue(&video));
        let (woken, waking) = mpsc::channel();
        let film = Mp4Film::open(&video, Arc::new(move || _ = woken.send(())));

        let heights = |count: usize| {
            let mut found = Vec::new();

            while found.len() < count {
                waking.recv_timeout(Duration::from_secs(20)).unwrap();
                found.extend(film.news().into_iter().filter_map(|news| match news {
                    FilmNews::StripPicture { index, picture } => Some((index, picture.height)),
                    _ => None,
                }));
            }

            found
        };

        film.look_over(3, 20);
        assert_eq!(heights(3), [(0, 20), (1, 20), (2, 20)]);
        thread::sleep(Duration::from_secs(2));
        film.look_over(2, 30);
        assert_eq!(heights(2), [(0, 30), (1, 30)]);

        drop(film);
        let _ = std::fs::remove_file(&video);
    }

    #[test]
    #[ignore]
    fn a_step_shows_each_picture_once_forwards_and_back_and_stays_at_the_ends() {
        let video = std::env::temp_dir().join("capta-stepped.mp4");
        assert!(record_a_white_screen_with_a_tone_after_the_cue(&video));
        let (woken, waking) = mpsc::channel();
        let film = Mp4Film::open(&video, Arc::new(move || _ = woken.send(())));

        let next_shown = || {
            loop {
                waking.recv_timeout(Duration::from_secs(20)).unwrap();
                let shown = film.news().into_iter().find_map(|news| match news {
                    FilmNews::Shown { at, .. } => Some(at),
                    _ => None,
                });

                if let Some(at) = shown {
                    return at;
                }
            }
        };

        let stepped = |to, times: usize| -> Vec<Millis> {
            (0..times)
                .map(|_| {
                    film.step(to);
                    next_shown()
                })
                .collect()
        };

        film.show(1_010);
        let start = next_shown();
        let onwards = stepped(Neighbor::Next, 40);
        let back = stepped(Neighbor::Previous, 41);
        film.show(0);
        let first = next_shown();
        let before_the_first = stepped(Neighbor::Previous, 2);
        film.show(Millis::MAX / UNITS_PER_MILLISECOND);
        let last = next_shown();
        let after_the_last = stepped(Neighbor::Next, 2);
        drop(film);
        let _ = std::fs::remove_file(&video);

        println!("{start} {onwards:?} {back:?} last {last}");
        assert!(onwards.is_sorted_by(|before, after| (30..=37).contains(&(after - before))));
        assert_eq!(back[..39], onwards[..39].iter().rev().copied().collect::<Vec<Millis>>());
        assert_eq!((back[39], back[40] < start), (start, true));
        assert_eq!((first, before_the_first), (0, vec![0, 0]));
        assert_eq!(after_the_last, [last, last]);
    }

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
        film.play(vec![Stay { from: 1_000, to: 4_000 }]);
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
