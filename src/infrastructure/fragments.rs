use std::{
    fs::File,
    io::{self, ErrorKind, Read, Seek, SeekFrom, Write},
    iter,
    path::Path,
    time::Duration,
};

use crate::domain::geometry::Size;

type Kind = [u8; 4];

const MOVIE: Kind = *b"moov";
const MOVIE_HEADER: Kind = *b"mvhd";
const TRACK: Kind = *b"trak";
const TRACK_HEADER: Kind = *b"tkhd";
const MEDIA: Kind = *b"mdia";
const MEDIA_HEADER: Kind = *b"mdhd";
const MEDIA_FACTS: Kind = *b"minf";
const SAMPLE_TABLE: Kind = *b"stbl";
const SAMPLE_FORMAT: Kind = *b"stsd";
const EXTENDS: Kind = *b"mvex";
const TRACK_EXTENDS: Kind = *b"trex";
const FRAGMENT: Kind = *b"moof";
const TRACK_FRAGMENT: Kind = *b"traf";
const FRAGMENT_HEADER: Kind = *b"tfhd";
const RUN: Kind = *b"trun";
const DATA: Kind = *b"mdat";
const HIDDEN: Kind = *b"free";

const SMALL_HEADER: u64 = 8;
const LARGE_HEADER: u64 = 16;
const SIZE_FOLLOWS: u64 = 1;
const KIND_OFFSET: u64 = 4;
const LONG_DATES: u8 = 1;
const FRACTION_BITS: u32 = 16;
const FLAGS: u32 = 0x00FF_FFFF;
const HAS_BASE: u32 = 0x1;
const HAS_FORMAT: u32 = 0x2;
const HAS_USUAL_DURATION: u32 = 0x8;
const HAS_USUAL_SIZE: u32 = 0x10;
const HAS_USUAL_FLAGS: u32 = 0x20;
const HAS_OFFSET: u32 = 0x1;
const HAS_FIRST_FLAGS: u32 = 0x4;
const HAS_DURATION: u32 = 0x100;
const HAS_SIZE: u32 = 0x200;
const HAS_FLAGS: u32 = 0x400;
const HAS_SHIFT: u32 = 0x800;
const LEANS_ON_ANOTHER: u32 = 0x1_0000;
const ONE_FORMAT: u32 = 1;
const NO_FLAGS: u32 = 0;
const EACH_HAS_ITS_OWN_SIZE: u32 = 0;
const SIGNED_SHIFTS: u32 = 1 << 24;

#[derive(Clone, Copy)]
struct Place {
    kind: Kind,
    start: u64,
    content: u64,
    end: u64,
}

#[derive(Clone, Copy, Default)]
struct Usual {
    duration: u32,
    size: u32,
    flags: u32,
}

#[derive(Clone, Copy)]
struct Sample {
    duration: u32,
    size: u32,
    shift: i32,
    is_whole: bool,
}

struct Chunk {
    at: u64,
    samples: u32,
}

struct Track {
    id: u32,
    scale: u32,
    usual: Usual,
    samples: Vec<Sample>,
    chunks: Vec<Chunk>,
}

pub fn make_ordinary(video: &mut File) -> io::Result<()> {
    let places = whole_boxes(video)?;
    let first = *places.iter().find(|place| place.kind == MOVIE).ok_or(ErrorKind::InvalidData)?;
    let movie = content_of(video, first)?;

    if content_in(&movie, &[EXTENDS]).is_none() {
        return hide_fragments(video, &places);
    }

    let (tracks, end) = tracks_in(video, &movie, &places)?;
    let index = boxed(MOVIE, &ordinary_movie(&movie, &tracks).ok_or(ErrorKind::InvalidData)?);
    video.set_len(end)?;
    video.seek(SeekFrom::Start(end))?;
    video.write_all(&index)?;
    hide(video, first)?;
    let kept: Vec<Place> = places.into_iter().filter(|place| place.end <= end).collect();

    hide_fragments(video, &kept)
}

pub fn facts_of(video: &Path) -> Option<(Size, Duration)> {
    let mut video = File::open(video).ok()?;
    let movie = whole_boxes(&mut video).ok()?.into_iter().find(|place| place.kind == MOVIE)?;
    let parts = boxes_between(&mut video, movie.content, movie.end).ok()?;
    let header = parts.iter().find(|place| place.kind == MOVIE_HEADER)?;
    let length = length_in(&content_of(&mut video, *header).ok()?)?;
    let mut tracks = parts.iter().filter(|place| place.kind == TRACK);

    Some((tracks.find_map(|track| size_of_track(&mut video, *track))?, length))
}

fn length_in(movie_header: &[u8]) -> Option<Duration> {
    let mut fields = Fields(movie_header.get(dates_end(movie_header)?..)?);
    let scale = fields.number()?;

    let length = match movie_header[0] {
        LONG_DATES => fields.large_number()?,
        _ => fields.number()?.into(),
    };

    (scale > 0).then(|| Duration::from_secs_f64(length as f64 / f64::from(scale)))
}

fn size_of_track(video: &mut File, track: Place) -> Option<Size> {
    let parts = boxes_between(video, track.content, track.end).ok()?;
    let header = content_of(video, *parts.iter().find(|place| place.kind == TRACK_HEADER)?).ok()?;
    let mut sides = Fields(&header[header.len().checked_sub(2 * size_of::<u32>())?..]);

    let size = Size {
        width: (sides.number()? >> FRACTION_BITS) as i32,
        height: (sides.number()? >> FRACTION_BITS) as i32,
    };

    (size.width > 0 && size.height > 0).then_some(size)
}

fn whole_boxes(video: &mut File) -> io::Result<Vec<Place>> {
    let length = video.metadata()?.len();

    boxes_between(video, 0, length)
}

fn boxes_between(video: &mut File, start: u64, end: u64) -> io::Result<Vec<Place>> {
    let mut places: Vec<Place> = Vec::new();

    while let Some(place) = box_at(video, places.last().map_or(start, |last| last.end), end)? {
        places.push(place);
    }

    Ok(places)
}

fn box_at(video: &mut File, start: u64, length: u64) -> io::Result<Option<Place>> {
    if start + LARGE_HEADER > length {
        return Ok(None);
    }

    let mut header = [0; LARGE_HEADER as usize];
    video.seek(SeekFrom::Start(start))?;
    video.read_exact(&mut header)?;
    let mut fields = Fields(&header);

    let (Some(short), Some(kind), Some(long)) = (fields.number(), fields.take(), fields.large_number()) else {
        return Ok(None);
    };

    let (size, header) = match u64::from(short) {
        SIZE_FOLLOWS => (long, LARGE_HEADER),
        size => (size, SMALL_HEADER),
    };
    let end = start.saturating_add(size);

    Ok((size >= header && end <= length).then_some(Place { kind, start, content: start + header, end }))
}

fn content_of(video: &mut File, place: Place) -> io::Result<Vec<u8>> {
    let mut content = vec![0; (place.end - place.content) as usize];
    video.seek(SeekFrom::Start(place.content))?;
    video.read_exact(&mut content)?;

    Ok(content)
}

fn hide(video: &mut File, place: Place) -> io::Result<()> {
    video.seek(SeekFrom::Start(place.start + KIND_OFFSET))?;

    video.write_all(&HIDDEN)
}

fn hide_fragments(video: &mut File, places: &[Place]) -> io::Result<()> {
    places.iter().filter(|place| place.kind == FRAGMENT).try_for_each(|fragment| hide(video, *fragment))
}

fn tracks_in(video: &mut File, movie: &[u8], places: &[Place]) -> io::Result<(Vec<Track>, u64)> {
    let mut tracks: Vec<Track> = all_in(movie, TRACK).filter_map(|track| Track::new(track, movie)).collect();
    let mut end = 0;

    for pair in places.windows(2).filter(|pair| pair[0].kind == FRAGMENT && pair[1].kind == DATA) {
        let fragment = content_of(video, pair[0])?;

        for part in all_in(&fragment, TRACK_FRAGMENT) {
            add_part(&mut tracks, part, pair[0].start).ok_or(ErrorKind::InvalidData)?;
        }

        end = pair[1].end;
    }

    tracks.retain(|track| !track.samples.is_empty());

    if tracks.is_empty() {
        return Err(ErrorKind::InvalidData.into());
    }

    Ok((tracks, end))
}

fn add_part(tracks: &mut [Track], part: &[u8], fragment_start: u64) -> Option<()> {
    let mut header = Fields(content_in(part, &[FRAGMENT_HEADER])?);
    let flags = header.number()? & FLAGS;
    let id = header.number()?;
    let track = tracks.iter_mut().find(|track| track.id == id)?;
    let base = if flags & HAS_BASE != 0 { header.large_number()? } else { fragment_start };
    header.number_if(flags & HAS_FORMAT != 0, ONE_FORMAT)?;

    let usual = Usual {
        duration: header.number_if(flags & HAS_USUAL_DURATION != 0, track.usual.duration)?,
        size: header.number_if(flags & HAS_USUAL_SIZE != 0, track.usual.size)?,
        flags: header.number_if(flags & HAS_USUAL_FLAGS != 0, track.usual.flags)?,
    };

    all_in(part, RUN).try_for_each(|run| track.add_run(Fields(run), base, usual))
}

impl Track {
    fn new(track: &[u8], movie: &[u8]) -> Option<Track> {
        let id = id_of(track)?;
        let usual = all_in(movie, EXTENDS).flat_map(|extends| all_in(extends, TRACK_EXTENDS));

        Some(Track {
            id,
            scale: after_the_dates(content_in(track, &[MEDIA, MEDIA_HEADER])?)?,
            usual: usual.filter_map(usual_in).find(|(of, _)| *of == id).map(|(_, usual)| usual).unwrap_or_default(),
            samples: Vec::new(),
            chunks: Vec::new(),
        })
    }

    fn add_run(&mut self, mut run: Fields, base: u64, usual: Usual) -> Option<()> {
        let flags = run.number()? & FLAGS;
        let samples = run.number()?;
        let offset = run.number_if(flags & HAS_OFFSET != 0, 0)? as i32;
        let mut first_flags = run.number_if(flags & HAS_FIRST_FLAGS != 0, usual.flags)?;
        self.chunks.push(Chunk { at: base.checked_add_signed(i64::from(offset))?, samples });

        for _ in 0..samples {
            let duration = run.number_if(flags & HAS_DURATION != 0, usual.duration)?;
            let size = run.number_if(flags & HAS_SIZE != 0, usual.size)?;
            let own_flags = run.number_if(flags & HAS_FLAGS != 0, first_flags)?;
            let shift = run.number_if(flags & HAS_SHIFT != 0, 0)? as i32;
            first_flags = usual.flags;

            self.samples.push(Sample {
                duration,
                size,
                shift,
                is_whole: own_flags & LEANS_ON_ANOTHER == 0,
            });
        }

        Some(())
    }

    fn length(&self) -> u64 {
        self.samples.iter().map(|sample| u64::from(sample.duration)).sum()
    }

    fn length_in(&self, scale: u32) -> u64 {
        self.length() * u64::from(scale) / u64::from(self.scale.max(1))
    }

    fn tables(&self) -> Vec<u8> {
        let mut tables =
            boxed(*b"stts", &counted(NO_FLAGS, &runs_of(self.samples.iter().map(|sample| sample.duration))));

        if self.samples.iter().any(|sample| sample.shift != 0) {
            let shifts = runs_of(self.samples.iter().map(|sample| sample.shift as u32));
            tables.extend(boxed(*b"ctts", &counted(SIGNED_SHIFTS, &shifts)));
        }

        if self.samples.iter().any(|sample| !sample.is_whole) {
            tables.extend(boxed(*b"stss", &counted(NO_FLAGS, &self.whole_samples())));
        }

        tables.extend(boxed(*b"stsc", &counted(NO_FLAGS, &self.chunk_sizes())));
        tables.extend(boxed(*b"stsz", &self.sizes()));
        tables.extend(self.places());

        tables
    }

    fn whole_samples(&self) -> Vec<[u32; 1]> {
        (1..).zip(&self.samples).filter(|(_, sample)| sample.is_whole).map(|(number, _)| [number]).collect()
    }

    fn chunk_sizes(&self) -> Vec<[u32; 3]> {
        let mut sizes: Vec<[u32; 3]> =
            (1..).zip(&self.chunks).map(|(number, chunk)| [number, chunk.samples, ONE_FORMAT]).collect();
        sizes.dedup_by_key(|[_, samples, _]| *samples);

        sizes
    }

    fn sizes(&self) -> Vec<u8> {
        let sizes: Vec<[u32; 1]> = self.samples.iter().map(|sample| [sample.size]).collect();

        [NO_FLAGS.to_be_bytes().as_slice(), &counted(EACH_HAS_ITS_OWN_SIZE, &sizes)].concat()
    }

    fn places(&self) -> Vec<u8> {
        let short: Option<Vec<[u32; 1]>> =
            self.chunks.iter().map(|chunk| u32::try_from(chunk.at).ok().map(|at| [at])).collect();

        if let Some(places) = short {
            return boxed(*b"stco", &counted(NO_FLAGS, &places));
        }

        let places: Vec<[u32; 2]> =
            self.chunks.iter().map(|chunk| [(chunk.at >> 32) as u32, chunk.at as u32]).collect();

        boxed(*b"co64", &counted(NO_FLAGS, &places))
    }
}

fn id_of(track: &[u8]) -> Option<u32> {
    after_the_dates(content_in(track, &[TRACK_HEADER])?)
}

fn usual_in(extends: &[u8]) -> Option<(u32, Usual)> {
    let mut fields = Fields(extends);
    fields.number()?;
    let id = fields.number()?;
    fields.number()?;

    Some((
        id,
        Usual {
            duration: fields.number()?,
            size: fields.number()?,
            flags: fields.number()?,
        },
    ))
}

fn ordinary_movie(movie: &[u8], tracks: &[Track]) -> Option<Vec<u8>> {
    let scale = after_the_dates(content_in(movie, &[MOVIE_HEADER])?)?;
    let longest = tracks.iter().map(|track| track.length_in(scale)).max()?;
    let mut ordinary = Vec::new();

    for (kind, content) in boxes_in(movie).filter(|(kind, _)| *kind != EXTENDS) {
        match kind {
            MOVIE_HEADER => ordinary.extend(boxed(kind, &lasting(content, 0, longest)?)),
            TRACK => {
                let id = id_of(content);

                for track in tracks.iter().filter(|track| Some(track.id) == id) {
                    ordinary.extend(boxed(kind, &ordinary_track(content, track, scale)?));
                }
            }
            _ => ordinary.extend(boxed(kind, content)),
        }
    }

    Some(ordinary)
}

fn ordinary_track(content: &[u8], track: &Track, movie_scale: u32) -> Option<Vec<u8>> {
    let mut ordinary = Vec::new();

    for (kind, content) in boxes_in(content) {
        let written = match kind {
            TRACK_HEADER => lasting(content, size_of::<u32>(), track.length_in(movie_scale))?,
            MEDIA_HEADER => lasting(content, 0, track.length())?,
            MEDIA | MEDIA_FACTS => ordinary_track(content, track, movie_scale)?,
            SAMPLE_TABLE => [boxed(SAMPLE_FORMAT, content_in(content, &[SAMPLE_FORMAT])?), track.tables()].concat(),
            _ => content.to_vec(),
        };

        ordinary.extend(boxed(kind, &written));
    }

    Some(ordinary)
}

fn dates_end(header: &[u8]) -> Option<usize> {
    let date = [size_of::<u32>(), size_of::<u64>()][usize::from(*header.first()? == LONG_DATES)];

    Some(size_of::<u32>() + 2 * date)
}

fn after_the_dates(header: &[u8]) -> Option<u32> {
    Fields(header.get(dates_end(header)?..)?).number()
}

fn lasting(header: &[u8], reserved: usize, length: u64) -> Option<Vec<u8>> {
    let mut header = header.to_vec();
    let start = dates_end(&header)? + size_of::<u32>() + reserved;

    match header[0] {
        LONG_DATES => header.get_mut(start..start + size_of::<u64>())?.copy_from_slice(&length.to_be_bytes()),
        _ => {
            let length = u32::try_from(length).unwrap_or(u32::MAX);
            header.get_mut(start..start + size_of::<u32>())?.copy_from_slice(&length.to_be_bytes())
        }
    }

    Some(header)
}

fn boxed(kind: Kind, content: &[u8]) -> Vec<u8> {
    let size = SMALL_HEADER as u32 + content.len() as u32;

    [&size.to_be_bytes(), kind.as_slice(), content].concat()
}

fn counted<const FIELDS: usize>(first: u32, entries: &[[u32; FIELDS]]) -> Vec<u8> {
    let head = [first, entries.len() as u32];

    head.iter().chain(entries.as_flattened()).flat_map(|number| number.to_be_bytes()).collect()
}

fn runs_of(values: impl Iterator<Item = u32>) -> Vec<[u32; 2]> {
    let mut runs: Vec<[u32; 2]> = Vec::new();

    for value in values {
        match runs.last_mut() {
            Some([count, last]) if *last == value => *count += 1,
            _ => runs.push([1, value]),
        }
    }

    runs
}

fn boxes_in(content: &[u8]) -> impl Iterator<Item = (Kind, &[u8])> {
    let mut rest = content;

    iter::from_fn(move || {
        let mut fields = Fields(rest);
        let size = fields.number()? as usize;
        let kind = fields.take()?;
        let (whole, after) = rest.split_at_checked(size)?;
        rest = after;

        Some((kind, whole.get(SMALL_HEADER as usize..)?))
    })
}

fn all_in(content: &[u8], wanted: Kind) -> impl Iterator<Item = &[u8]> {
    boxes_in(content).filter(move |(kind, _)| *kind == wanted).map(|(_, content)| content)
}

fn content_in<'a>(content: &'a [u8], path: &[Kind]) -> Option<&'a [u8]> {
    path.iter().try_fold(content, |content, kind| all_in(content, *kind).next())
}

struct Fields<'a>(&'a [u8]);

impl Fields<'_> {
    fn take<const LENGTH: usize>(&mut self) -> Option<[u8; LENGTH]> {
        let (field, rest) = self.0.split_first_chunk()?;
        self.0 = rest;

        Some(*field)
    }

    fn number(&mut self) -> Option<u32> {
        self.take().map(u32::from_be_bytes)
    }

    fn large_number(&mut self) -> Option<u64> {
        self.take().map(u64::from_be_bytes)
    }

    fn number_if(&mut self, is_there: bool, usual: u32) -> Option<u32> {
        if is_there { self.number() } else { Some(usual) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIDEO: u32 = 1;
    const SOUND: u32 = 2;
    const SILENT_TRACK: u32 = 3;
    const KEY: u32 = 0;
    const PICTURES: [[u32; 3]; 2] = [[100, 7, KEY], [100, 3, LEANS_ON_ANOTHER]];
    const NOTES: [[u32; 3]; 1] = [[480, 5, KEY]];

    fn numbers(numbers: &[u32]) -> Vec<u8> {
        numbers.iter().flat_map(|number| number.to_be_bytes()).collect()
    }

    fn track(id: u32, scale: u32) -> Vec<u8> {
        let facts = boxed(SAMPLE_TABLE, &[boxed(SAMPLE_FORMAT, b"how"), boxed(*b"stts", &numbers(&[0, 0]))].concat());
        let media = [boxed(MEDIA_HEADER, &numbers(&[0, 1, 1, scale, 0, 0])), boxed(MEDIA_FACTS, &facts)].concat();

        boxed(TRACK, &[boxed(TRACK_HEADER, &numbers(&[1, 1, 1, id, 0, 0, 9])), boxed(MEDIA, &media)].concat())
    }

    fn start_of_a_recording() -> Vec<u8> {
        let tracks = [track(VIDEO, 1_000), track(SOUND, 48_000), track(SILENT_TRACK, 1_000)].concat();
        let usual = [VIDEO, SOUND].map(|id| boxed(TRACK_EXTENDS, &numbers(&[0, id, 1, 0, 0, 0]))).concat();
        let header = boxed(MOVIE_HEADER, &numbers(&[0, 1, 1, 500, 0, 7]));

        [boxed(*b"ftyp", b"mp42mp42"), boxed(MOVIE, &[header, tracks, boxed(EXTENDS, &usual)].concat())].concat()
    }

    fn part_of(id: u32, start: usize, samples: &[[u32; 3]], offset: u32) -> Vec<u8> {
        let header = boxed(FRAGMENT_HEADER, &numbers(&[HAS_BASE, id, 0, start as u32]));
        let flags = HAS_OFFSET | HAS_DURATION | HAS_SIZE | HAS_FLAGS;
        let head = numbers(&[flags, samples.len() as u32, offset]);

        boxed(TRACK_FRAGMENT, &[header, boxed(RUN, &[head, numbers(samples.as_flattened())].concat())].concat())
    }

    fn with_a_fragment(mut recording: Vec<u8>) -> Vec<u8> {
        let start = recording.len();
        let parts =
            |data: u32| [part_of(VIDEO, start, &PICTURES, data), part_of(SOUND, start, &NOTES, data + 10)].concat();
        let data = boxed(FRAGMENT, &parts(0)).len() as u32 + SMALL_HEADER as u32;
        recording.extend(boxed(FRAGMENT, &parts(data)));
        recording.extend(boxed(DATA, b"PICTUREpicsound"));

        recording
    }

    fn made_ordinary(name: &str, recording: &[u8]) -> (bool, Vec<u8>) {
        let path = std::env::temp_dir().join(format!("capta-fragments-{name}-{}", std::process::id()));
        std::fs::write(&path, recording).unwrap();
        let mut video = File::options().read(true).write(true).open(&path).unwrap();
        let is_made = make_ordinary(&mut video).is_ok();
        drop(video);
        let written = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();

        (is_made, written)
    }

    fn kinds(video: &[u8]) -> Vec<Kind> {
        boxes_in(video).map(|(kind, _)| kind).collect()
    }

    fn table(video: &[u8], track: usize, kind: Kind) -> Vec<u32> {
        let track = all_in(content_in(video, &[MOVIE]).unwrap(), TRACK).nth(track).unwrap();
        let table = content_in(track, &[MEDIA, MEDIA_FACTS, SAMPLE_TABLE, kind]).unwrap_or_default();

        table.as_chunks().0.iter().map(|number| u32::from_be_bytes(*number)).collect()
    }

    #[test]
    fn a_recording_in_pieces_gets_the_index_of_an_ordinary_one_without_moving_its_pictures() {
        let recording = with_a_fragment(with_a_fragment(start_of_a_recording()));
        let (is_made, video) = made_ordinary("whole", &recording);

        assert!(is_made);
        assert_eq!(kinds(&video), [*b"ftyp", HIDDEN, HIDDEN, DATA, HIDDEN, DATA, MOVIE]);
        assert_eq!(table(&video, 0, *b"stts"), [0, 1, 4, 100]);
        assert_eq!(table(&video, 0, *b"stsz"), [0, 0, 4, 7, 3, 7, 3]);
        assert_eq!(table(&video, 0, *b"stss"), [0, 2, 1, 3]);
        assert_eq!(table(&video, 0, *b"stsc"), [0, 1, 1, 2, 1]);
        assert_eq!(table(&video, 1, *b"stsc"), [0, 1, 1, 1, 1]);
        assert!(table(&video, 1, *b"stss").is_empty());

        for (track, name) in [(0, b"PICTU"), (1, b"sound")] {
            for place in &table(&video, track, *b"stco")[2..] {
                assert_eq!(&video[*place as usize..][..name.len()], name);
            }
        }
    }

    #[test]
    fn the_index_says_how_long_the_video_is_and_leaves_out_a_track_with_nothing() {
        let (_, video) = made_ordinary("long", &with_a_fragment(with_a_fragment(start_of_a_recording())));
        let movie = content_in(&video, &[MOVIE]).unwrap();
        let header = content_in(movie, &[MOVIE_HEADER]).unwrap();
        let track = content_in(movie, &[TRACK]).unwrap();

        assert_eq!(header, numbers(&[0, 1, 1, 500, 200, 7]));
        assert_eq!(content_in(track, &[TRACK_HEADER]).unwrap(), numbers(&[1, 1, 1, VIDEO, 0, 200, 9]));
        assert_eq!(content_in(track, &[MEDIA, MEDIA_HEADER]).unwrap(), numbers(&[0, 1, 1, 1_000, 400, 0]));
        assert_eq!(all_in(movie, TRACK).count(), 2);
        assert!(content_in(movie, &[EXTENDS]).is_none());
    }

    #[test]
    fn a_recording_cut_at_any_byte_keeps_the_pieces_that_were_whole() {
        let one = with_a_fragment(start_of_a_recording());
        let two = with_a_fragment(one.clone());
        let (_, kept) = made_ordinary("one", &one);

        for length in one.len()..two.len() {
            assert_eq!(made_ordinary("cut", &two[..length]), (true, kept.clone()), "cut at {length}");
        }

        assert!(!made_ordinary("early", &one[..one.len() - 1]).0);
        assert!(!made_ordinary("nothing", b"").0);
    }

    #[test]
    fn a_recording_with_zeros_where_the_disk_did_not_write_keeps_what_came_before() {
        let one = with_a_fragment(start_of_a_recording());
        let (_, kept) = made_ordinary("before", &one);

        assert_eq!(made_ordinary("zeros", &[one, vec![0; 4_096]].concat()), (true, kept));
    }

    #[test]
    fn an_ordinary_video_stays_as_it_is_also_when_it_was_being_made_ordinary() {
        let recording = with_a_fragment(with_a_fragment(start_of_a_recording()));
        let (_, video) = made_ordinary("first", &recording);
        let mut half_way = video.clone();
        let last = half_way.windows(4).rposition(|kind| kind == HIDDEN).unwrap();
        half_way[last..last + 4].copy_from_slice(&FRAGMENT);

        assert_eq!(made_ordinary("again", &video), (true, video.clone()));
        assert_eq!(made_ordinary("half-way", &half_way), (true, video));
    }

    fn facts_told_by(name: &str, video: &[u8]) -> Option<(Size, Duration)> {
        let path = std::env::temp_dir().join(format!("capta-facts-{name}-{}", std::process::id()));
        std::fs::write(&path, video).unwrap();
        let facts = facts_of(&path);
        std::fs::remove_file(&path).unwrap();

        facts
    }

    fn whole_video(movie_header: &[u8]) -> Vec<u8> {
        let track = |sides: [u32; 2]| {
            let sides = sides.map(|side| side << FRACTION_BITS);

            boxed(TRACK, &boxed(TRACK_HEADER, &[numbers(&[1, 1, 1, 1, 0, 0]), numbers(&sides)].concat()))
        };
        let movie = [boxed(MOVIE_HEADER, movie_header), track([0, 0]), track([1280, 720])].concat();

        [boxed(*b"ftyp", b"mp42mp42"), boxed(DATA, b"pictures"), boxed(MOVIE, &movie)].concat()
    }

    #[test]
    fn a_video_tells_its_size_and_length_without_being_played() {
        let size = Size { width: 1280, height: 720 };
        let short = numbers(&[0, 1, 1, 600, 25_500]);
        let long = numbers(&[u32::from(LONG_DATES) << 24, 0, 1, 0, 1, 600, 0, 25_500]);

        for (name, header) in [("short", &short), ("long", &long)] {
            assert_eq!(facts_told_by(name, &whole_video(header)), Some((size, Duration::from_millis(42_500))));
        }

        let video = whole_video(&short);
        assert_eq!(facts_told_by("cut", &video[..video.len() - 1]), None);
        assert_eq!(facts_told_by("no-clock", &whole_video(&numbers(&[0, 1, 1, 0, 9]))), None);
        assert_eq!(facts_told_by("another", b"this is not a video at all"), None);
        assert_eq!(facts_of(Path::new("C:\\nowhere\\gone.mp4")), None);
    }

    #[test]
    fn places_past_four_gigabytes_are_written_in_large_numbers() {
        let mut track = Track {
            id: VIDEO,
            scale: 1,
            usual: Usual::default(),
            samples: Vec::new(),
            chunks: vec![Chunk { at: 1 << 33 | 5, samples: 1 }],
        };

        assert_eq!(track.places(), boxed(*b"co64", &numbers(&[0, 1, 2, 5])));
        track.chunks[0].at = 5;
        assert_eq!(track.places(), boxed(*b"stco", &numbers(&[0, 1, 5])));
    }
}
