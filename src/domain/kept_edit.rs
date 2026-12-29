use std::{path::PathBuf, sync::Arc};

use super::{
    montage::{Clip, Montage, Stay},
    shapes::shape_from,
};

const TITLE: &str = "capta-edit 1";
const SOUNDS: [&str; 2] = ["sound", "silent"];
const CLIP_PARTS: usize = 4;

#[derive(Clone)]
pub struct KeptEdit {
    pub video: PathBuf,
    pub bytes: u64,
    pub is_silent: bool,
    pub montage: Montage,
}

impl KeptEdit {
    pub fn notes(&self) -> Option<String> {
        let times = [&[self.montage.cut], self.montage.gaps.as_slice()].concat();
        let times: Vec<String> = times.into_iter().map(|Stay { from, to }| format!("{from} {to}")).collect();
        let clips: Option<Vec<String>> = self.montage.clips.iter().map(note_of).collect();
        let header = [
            TITLE.to_owned(),
            self.video.to_str()?.to_owned(),
            self.bytes.to_string(),
            SOUNDS[usize::from(self.is_silent)].to_owned(),
            times.join(" "),
        ];

        Some(header.into_iter().chain(clips?).collect::<Vec<String>>().join("\n"))
    }

    pub fn from_notes(notes: &str) -> Option<KeptEdit> {
        let mut lines = notes.lines();
        lines.next().filter(|title| *title == TITLE)?;
        let video = lines.next().filter(|path| !path.is_empty())?.into();
        let bytes = lines.next()?.parse().ok()?;
        let sound = lines.next()?;
        let is_silent = SOUNDS.iter().position(|known| *known == sound)? == 1;
        let (cut, gaps) = cut_and_gaps_from(lines.next()?)?;
        let clips = lines.map(clip_from).collect::<Option<Vec<Clip>>>()?;

        Some(KeptEdit {
            video,
            bytes,
            is_silent,
            montage: Montage { cut, gaps, clips },
        })
    }
}

fn cut_and_gaps_from(line: &str) -> Option<(Stay, Vec<Stay>)> {
    let times: Vec<&str> = line.split(' ').collect();
    let (pairs, left_over) = times.as_chunks::<2>();
    let stays = pairs.iter().map(|[from, to]| stay_from(from, to)).collect::<Option<Vec<Stay>>>()?;
    let (cut, gaps) = stays.split_first().filter(|_| left_over.is_empty())?;
    let is_in_order = gaps.is_sorted_by(|before, after| before.to <= after.from);

    is_in_order.then(|| (*cut, gaps.to_vec()))
}

fn note_of(clip: &Clip) -> Option<String> {
    let Stay { from, to } = clip.stay;

    Some(format!("{from} {to} {} {}", clip.size, clip.shape.noted()?))
}

fn clip_from(line: &str) -> Option<Clip> {
    let mut parts = line.splitn(CLIP_PARTS, ' ');
    let stay = stay_from(parts.next()?, parts.next()?)?;
    let size = parts.next()?.parse().ok()?;
    let shape = Arc::from(shape_from(parts.next()?)?);

    Some(Clip { shape, size, stay })
}

fn stay_from(from: &str, to: &str) -> Option<Stay> {
    let stay = Stay { from: from.parse().ok()?, to: to.parse().ok()? };

    (stay.from >= 0 && stay.from < stay.to).then_some(stay)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        geometry::Point,
        shapes::{Backing, Badge, Font, Ink, PALETTE, Shape, Stroke, Text},
    };

    const AT: Point = Point { x: 40, y: 60 };

    fn every_drawing_of_the_editor() -> Vec<Box<dyn Shape>> {
        let ink = Ink { color: PALETTE[2], width: 7, opacity: 255 };
        let strokes = [
            Stroke::Pen,
            Stroke::Arrow,
            Stroke::Line,
            Stroke::Rectangle,
            Stroke::Ellipse,
            Stroke::Marker,
            Stroke::Pixelate,
            Stroke::Blur,
        ];
        let mut text = Text::new(AT, Font { color: PALETTE[1], height: 30 }).on(Backing::Plate);
        text.write("Clique  aqui\nagora");

        let drawn = strokes.into_iter().map(|stroke| {
            let mut shape = stroke.start(AT, ink);
            shape.extend(Point { x: 300, y: 200 });
            shape
        });

        drawn.chain([Box::new(text) as Box<dyn Shape>, Box::new(Badge::new(AT, 3, PALETTE[0], 40))]).collect()
    }

    fn edit() -> KeptEdit {
        let clips = every_drawing_of_the_editor().into_iter().enumerate().map(|(index, shape)| {
            let from = 500 * index as i64;

            Clip {
                shape: Arc::from(shape),
                size: index % 3,
                stay: Stay { from, to: from + 3_000 },
            }
        });

        KeptEdit {
            video: "C:\\Vídeos\\Minha gravação.mp4".into(),
            bytes: 5_000_000_000,
            is_silent: true,
            montage: Montage {
                cut: Stay { from: 250, to: 9_000 },
                gaps: vec![Stay { from: 1_000, to: 2_000 }, Stay { from: 4_000, to: 4_500 }],
                clips: clips.collect(),
            },
        }
    }

    #[test]
    fn every_drawing_comes_back_with_its_time_and_size() {
        let kept = edit();
        let read = KeptEdit::from_notes(&kept.notes().unwrap()).unwrap();
        let described = |edit: &KeptEdit| -> Vec<_> {
            edit.montage.clips.iter().map(|clip| (clip.shape.noted(), clip.size, clip.stay)).collect()
        };

        assert_eq!((&read.video, read.bytes, read.is_silent), (&kept.video, kept.bytes, kept.is_silent));
        assert_eq!((read.montage.cut, &read.montage.gaps), (kept.montage.cut, &kept.montage.gaps));
        assert_eq!(described(&read), described(&kept));
        assert_eq!(read.montage.clips.len(), 10);
    }

    #[test]
    fn an_edit_that_only_cuts_comes_back_too() {
        let montage = Montage { clips: Vec::new(), gaps: Vec::new(), ..edit().montage };
        let cut = KeptEdit { montage, is_silent: false, ..edit() };
        let read = KeptEdit::from_notes(&cut.notes().unwrap()).unwrap();

        assert!(read.montage.is_same_as(&cut.montage) && !read.is_silent);
    }

    #[test]
    fn notes_of_another_version_or_with_a_broken_line_are_refused() {
        let header = "capta-edit 1\nC:\\a.mp4\n10\nsound";
        let whole = edit().notes().unwrap();

        let broken = [
            String::new(),
            "hello".into(),
            whole.replace("capta-edit 1", "capta-edit 2"),
            format!("{whole}\n0 900 1 line 1 2"),
            format!("{whole}\n900 900 1 spotlight 1 2 3 4"),
            header.into(),
            format!("{header}\n500 100"),
            format!("{header}\n-5 100"),
            format!("{header}\n0 100 40"),
            format!("{header}\n0 100 40 30"),
            format!("{header}\n0 100 40 60 50 70"),
            format!("{header}\n0 100").replace("sound", "loud"),
            format!("{header}\n0 100").replace("10", "ten"),
        ];

        for notes in &broken {
            assert!(KeptEdit::from_notes(notes).is_none(), "{notes}");
        }

        assert!(KeptEdit::from_notes(&format!("{header}\n0 100")).is_some());
    }
}
