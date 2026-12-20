use super::letter_grid::{PlacedText, median};

pub const MIDDLE_ABOVE_BASELINE: f32 = 0.6;

const SAME_ROW: f32 = 0.8;
const UNEVEN_PITCH: f32 = 1.5;
const UNEVEN_BASELINE: f32 = 0.5;
const LONE_ROW_PITCH: f32 = 2.6;
const UNDER_THE_LINE: &str = "gjpqy,;_()[]{}|@Q$/&";

pub fn baselines<'a>(words: impl Iterator<Item = &'a PlacedText>, width: f32, height: f32) -> (f32, Vec<f32>) {
    let mut lettered: Vec<&PlacedText> = words.filter(|word| word.has_letters()).collect();
    lettered.sort_by(|one, other| one.middle().total_cmp(&other.middle()));
    let is_same_row = |one: &&PlacedText, next: &&PlacedText| next.middle() - one.middle() < SAME_ROW * width;
    let rows: Vec<(f32, f32)> = lettered.chunk_by(is_same_row).map(|row| middle_and_baseline(row, width)).collect();
    let pitch = pitch_of(&rows).unwrap_or(LONE_ROW_PITCH * width);
    let (pitch, written) = evenly_spaced(&rows, pitch, width);

    (pitch, with_rows_between(&written, pitch, width, height))
}

fn evenly_spaced(rows: &[(f32, f32)], pitch: f32, width: f32) -> (f32, Vec<f32>) {
    let steps = rows.windows(2).map(|pair| ((pair[1].0 - pair[0].0) / pitch).round());
    let places: Vec<f32> = std::iter::once(0.0)
        .chain(steps)
        .scan(0.0, |place, step| {
            *place += step;
            Some(*place)
        })
        .collect();
    let count = rows.len() as f32;
    let (mean_place, mean) = (places.iter().sum::<f32>() / count, rows.iter().map(|row| row.1).sum::<f32>() / count);
    let spread: f32 = places.iter().map(|place| (place - mean_place).powi(2)).sum();
    let together: f32 = places.iter().zip(rows).map(|(place, row)| (place - mean_place) * (row.1 - mean)).sum();
    let even = if spread > 0.0 { (together / spread).max(pitch / 2.0) } else { pitch };
    let offsets: Vec<f32> = places.iter().zip(rows).map(|(place, row)| row.1 - place * even).collect();
    let first = median(&offsets).unwrap_or_default();

    let settled = places.iter().zip(rows).map(|(place, row)| {
        let expected = first + place * even;

        if (expected - row.1).abs() < UNEVEN_BASELINE * width { expected } else { row.1 }
    });

    (even, settled.collect())
}

fn middle_and_baseline(row: &[&PlacedText], width: f32) -> (f32, f32) {
    let middles: Vec<f32> = row.iter().map(|word| word.middle()).collect();
    let middle = median(&middles).unwrap_or_default();
    let stays_above = |word: &&&PlacedText| !word.text.contains(|letter| UNDER_THE_LINE.contains(letter));
    let bottoms: Vec<f32> = row.iter().filter(stays_above).map(|word| word.bottom).collect();

    (middle, median(&bottoms).unwrap_or(middle + MIDDLE_ABOVE_BASELINE * width))
}

fn pitch_of(rows: &[(f32, f32)]) -> Option<f32> {
    let distances: Vec<f32> = rows.windows(2).map(|pair| pair[1].0 - pair[0].0).collect();
    let smallest = distances.iter().copied().min_by(f32::total_cmp)?;
    let even: Vec<f32> = distances.into_iter().filter(|distance| *distance < UNEVEN_PITCH * smallest).collect();

    median(&even)
}

fn with_rows_between(written: &[f32], pitch: f32, width: f32, height: f32) -> Vec<f32> {
    let (Some(first), Some(last)) = (written.first(), written.last()) else {
        return Vec::new();
    };

    let before = ((first - MIDDLE_ABOVE_BASELINE * width) / pitch).max(0.0) as i32;
    let after = ((height + MIDDLE_ABOVE_BASELINE * width - last) / pitch).max(0.0) as i32;
    let between = written.windows(2).flat_map(|pair| {
        let rows = ((pair[1] - pair[0]) / pitch).round().max(1.0);

        (0..rows as i32).map(move |row| pair[0] + row as f32 * (pair[1] - pair[0]) / rows)
    });

    (1..=before)
        .rev()
        .map(|row| first - row as f32 * pitch)
        .chain(between)
        .chain((0..=after).map(|row| last + row as f32 * pitch))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, bottom: f32) -> PlacedText {
        PlacedText {
            text: text.to_owned(),
            left: 0.0,
            top: bottom - 12.0,
            right: 60.0,
            bottom,
        }
    }

    #[test]
    fn rows_with_nothing_read_are_found_between_and_around_the_others() {
        let words = [line("uma", 20.0), line("duas", 44.0), line("quatro", 92.0)];
        let (pitch, rows) = baselines(words.iter(), 10.0, 120.0);

        let rounded: Vec<i32> = rows.iter().map(|row| row.round() as i32).collect();

        assert_eq!((pitch.round(), rounded), (24.0, vec![20, 44, 68, 92, 116]));
    }

    #[test]
    fn two_lines_almost_on_top_of_each_other_do_not_make_endless_rows() {
        let words = [line("uma", 20.0), PlacedText { top: 24.0, bottom: 20.0, ..line("duas", 20.0) }];

        assert!(baselines(words.iter(), 10.0, 400.0).1.len() < 200);
    }
}
