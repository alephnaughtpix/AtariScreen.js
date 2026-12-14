//! Bit plane to pixel conversion - mirrors the inner loops of the ES6 `Display()`.
//!
//! For each 16 pixel block, the colour index of each pixel is built from one
//! bit of each plane word (bit 15 = leftmost pixel). There is a separate loop
//! for each plane count, so there's no inner loop per pixel.

/// Convert planar screen memory to packed RGBA pixels.
///
/// * `memory` - interleaved plane words (16000 words)
/// * `planes` - 1, 2 or 4
/// * `rgba` - packed RGBA value for each palette entry
/// * `pixels` - output, one u32 per pixel
pub fn render(memory: &[u16], planes: usize, rgba: &[u32; 16], pixels: &mut [u32]) {
    match planes {
        4 => {
            for (words, out) in memory.chunks_exact(4).zip(pixels.chunks_exact_mut(16)) {
                let (a, b, c, d) = (words[0] as u32, words[1] as u32, words[2] as u32, words[3] as u32);
                for (i, px) in out.iter_mut().enumerate() {
                    let j = 15 - i;
                    let index = ((a >> j) & 1) | (((b >> j) & 1) << 1) | (((c >> j) & 1) << 2) | (((d >> j) & 1) << 3);
                    *px = rgba[index as usize];
                }
            }
        }
        2 => {
            for (words, out) in memory.chunks_exact(2).zip(pixels.chunks_exact_mut(16)) {
                let (a, b) = (words[0] as u32, words[1] as u32);
                for (i, px) in out.iter_mut().enumerate() {
                    let j = 15 - i;
                    *px = rgba[(((a >> j) & 1) | (((b >> j) & 1) << 1)) as usize];
                }
            }
        }
        _ => {
            for (&word, out) in memory.iter().zip(pixels.chunks_exact_mut(16)) {
                let a = word as u32;
                for (i, px) in out.iter_mut().enumerate() {
                    *px = rgba[((a >> (15 - i)) & 1) as usize];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> [u32; 16] {
        let mut t = [0u32; 16];
        for (i, v) in t.iter_mut().enumerate() {
            *v = i as u32;
        }
        t
    }

    #[test]
    fn test_card_gives_colours_0_to_15() {
        // The demo's test card: 16 pixels of colours 0-15
        let memory = [21845u16, 13107, 3855, 255];
        let mut pixels = [99u32; 16];
        render(&memory, 4, &table(), &mut pixels);
        assert_eq!(pixels.to_vec(), (0..16).collect::<Vec<u32>>());
    }

    #[test]
    fn two_and_one_planes() {
        let mut pixels = [0u32; 16];
        render(&[0x8000, 0x8001], 2, &table(), &mut pixels);
        assert_eq!(pixels[0], 3);
        assert_eq!(pixels[1], 0);
        assert_eq!(pixels[15], 2);
        render(&[0x8001], 1, &table(), &mut pixels);
        assert_eq!((pixels[0], pixels[1], pixels[15]), (1, 0, 1));
    }
}
