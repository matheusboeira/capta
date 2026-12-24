use std::io::{self, ErrorKind, Read};

pub const CHANNELS: usize = 3;

const BYTES_PER_PIXEL: usize = 4;

pub struct Picture {
    pub width: usize,
    pub height: usize,
    bgra: Vec<u8>,
}

impl Picture {
    pub fn received_from(source: &mut impl Read) -> io::Result<Option<Picture>> {
        let Some(width) = side_from(source)? else {
            return Ok(None);
        };
        let height = side_from(source)?.ok_or(ErrorKind::UnexpectedEof)?;
        let length = width.checked_mul(height).and_then(|pixels| pixels.checked_mul(BYTES_PER_PIXEL));
        let length = length.filter(|length| *length > 0).ok_or(ErrorKind::InvalidData)?;
        let mut bgra = Vec::new();
        source.take(length as u64).read_to_end(&mut bgra)?;

        if bgra.len() < length {
            return Err(ErrorKind::UnexpectedEof.into());
        }

        Ok(Some(Picture { width, height, bgra }))
    }

    pub fn color(&self, x: usize, y: usize) -> [u8; CHANNELS] {
        let at = (y.min(self.height - 1) * self.width + x.min(self.width - 1)) * BYTES_PER_PIXEL;

        [self.bgra[at], self.bgra[at + 1], self.bgra[at + 2]]
    }

    pub fn blended(&self, x: f32, y: f32) -> [f32; CHANNELS] {
        let (x, y) = ((x - 0.5).max(0.0), (y - 0.5).max(0.0));
        let (column, row) = (x as usize, y as usize);
        let (right, down) = (x.fract(), y.fract());
        let corners = [
            (self.color(column, row), (1.0 - right) * (1.0 - down)),
            (self.color(column + 1, row), right * (1.0 - down)),
            (self.color(column, row + 1), (1.0 - right) * down),
            (self.color(column + 1, row + 1), right * down),
        ];

        std::array::from_fn(|channel| corners.iter().map(|(color, share)| f32::from(color[channel]) * share).sum())
    }
}

fn side_from(source: &mut impl Read) -> io::Result<Option<usize>> {
    let mut side = [0; size_of::<u32>()];

    match source.read_exact(&mut side) {
        Ok(()) => Ok(Some(u32::from_le_bytes(side) as usize)),
        Err(error) if error.kind() == ErrorKind::UnexpectedEof => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn painted(width: usize, height: usize, color: impl Fn(usize, usize) -> u8) -> Picture {
        let shades = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).map(|(x, y)| color(x, y));

        Picture {
            width,
            height,
            bgra: shades.flat_map(|shade| [shade, shade, shade, 255]).collect(),
        }
    }

    fn sent(width: u32, height: u32, bytes: usize) -> Vec<u8> {
        [width.to_le_bytes().as_slice(), &height.to_le_bytes(), &vec![7; bytes]].concat()
    }

    #[test]
    fn pictures_arrive_one_after_another_until_there_are_no_more() {
        let two = [sent(2, 1, 8), sent(1, 3, 12)].concat();
        let mut source = two.as_slice();
        let mut next = || Picture::received_from(&mut source).unwrap().map(|picture| (picture.width, picture.height));

        assert_eq!([next(), next(), next()], [Some((2, 1)), Some((1, 3)), None]);
    }

    #[test]
    fn a_picture_cut_short_or_with_no_pixels_is_refused() {
        for wrong in [sent(2, 2, 15), sent(0, 9, 0), sent(u32::MAX, u32::MAX, 4)] {
            assert!(Picture::received_from(&mut wrong.as_slice()).is_err());
        }
    }

    #[test]
    fn a_point_between_pixels_blends_them_and_one_past_the_edge_takes_the_edge() {
        let picture = painted(2, 1, |x, _| [100, 200][x]);

        assert_eq!(picture.blended(1.0, 0.5), [150.0; CHANNELS]);
        assert_eq!(picture.blended(9.0, 9.0), [200.0; CHANNELS]);
    }
}
