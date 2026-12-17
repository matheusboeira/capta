use crate::domain::image::Image;

const EVERY_OTHER_CHANNEL: u32 = 0x00FF_00FF;
const HALF_OF_FOUR: u32 = 0x0002_0002;

pub fn twice_as_large(image: &Image) -> Image {
    let width = image.width.max(1) as usize;
    let rows: Vec<&[u32]> = image.bgra_pixels.chunks_exact(width).collect();
    let last = rows.len().saturating_sub(1);
    let mut bgra_pixels = Vec::with_capacity(4 * image.bgra_pixels.len());

    for (y, row) in rows.iter().enumerate() {
        for neighbor in [y.saturating_sub(1), (y + 1).min(last)] {
            let blended: Vec<u32> = row.iter().zip(rows[neighbor]).map(|(near, far)| mostly(*near, *far)).collect();
            push_widened(&blended, &mut bgra_pixels);
        }
    }

    Image {
        width: 2 * image.width,
        height: 2 * image.height,
        bgra_pixels,
    }
}

fn push_widened(row: &[u32], pixels: &mut Vec<u32>) {
    let (Some(first), Some(last)) = (row.first(), row.last()) else {
        return;
    };

    pixels.push(*first);
    pixels.extend(row.windows(2).flat_map(|pair| [mostly(pair[0], pair[1]), mostly(pair[1], pair[0])]));
    pixels.push(*last);
}

fn mostly(near: u32, far: u32) -> u32 {
    let blend = |near: u32, far: u32| (3 * near + far + HALF_OF_FOUR) >> 2 & EVERY_OTHER_CHANNEL;
    let (low, high) = (|pixel: u32| pixel & EVERY_OTHER_CHANNEL, |pixel: u32| pixel >> 8 & EVERY_OTHER_CHANNEL);

    blend(low(near), low(far)) | blend(high(near), high(far)) << 8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_pixel_becomes_four_that_lean_to_its_neighbors() {
        let image = Image {
            width: 2,
            height: 1,
            bgra_pixels: vec![0xFF00_0000, 0xFF80_8080],
        };
        let large = twice_as_large(&image);

        assert_eq!((large.width, large.height), (4, 2));
        assert_eq!(large.bgra_pixels[..4], [0xFF00_0000, 0xFF20_2020, 0xFF60_6060, 0xFF80_8080]);
        assert_eq!(large.bgra_pixels[4..], large.bgra_pixels[..4]);
    }

    #[test]
    fn one_color_stays_the_same_and_nothing_stays_nothing() {
        let plain = Image { width: 3, height: 3, bgra_pixels: vec![0xFF1E_7F03; 9] };
        let nothing = twice_as_large(&Image { width: 0, height: 0, bgra_pixels: Vec::new() });

        assert!(twice_as_large(&plain).bgra_pixels.iter().all(|pixel| *pixel == 0xFF1E_7F03));
        assert!(nothing.bgra_pixels.is_empty());
    }
}
