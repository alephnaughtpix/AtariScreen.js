//! Degas Elite file handling - mirrors `ExtractDegasElite`, `ExtractPalette`,
//! `ExtractPlanarScreen` and `ExtractRLEData` of the ES6 version.
//!
//! These functions only work on byte slices and plain Rust data, so they can
//! be unit tested natively with `cargo test`.

use crate::cycle::Cycle;
use std::fmt;

/// Errors when reading picture data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DegasError {
    /// The data ended before the picture was complete.
    Truncated { needed: usize, length: usize },
}

impl fmt::Display for DegasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DegasError::Truncated { needed, length } => write!(
                f,
                "AtariScreen: picture data is truncated (needed {} bytes, have {})",
                needed, length
            ),
        }
    }
}

/// Read a big endian word.
#[inline]
fn word(data: &[u8], position: usize) -> Result<u16, DegasError> {
    match data.get(position..position + 2) {
        Some(b) => Ok(u16::from_be_bytes([b[0], b[1]])),
        None => Err(DegasError::Truncated { needed: position + 2, length: data.len() }),
    }
}

/// Header of a Degas file: (compressed, mode number).
pub fn read_header(data: &[u8]) -> Result<(bool, i32), DegasError> {
    let mode_data = word(data, 0)?;
    Ok(((mode_data & 0x8000) != 0, (mode_data & 0x00FF) as i32))
}

/// Extract palette information (`ExtractPalette`).
///
/// Assumes the palette is a series of contiguous words containing valid ST(E)
/// colour values in the order they appear in the registers.
pub fn extract_palette(data: &[u8], position: usize, length: usize) -> Result<Vec<u16>, DegasError> {
    (0..length).map(|i| word(data, position + i * 2)).collect()
}

/// Extract uncompressed planar screen data (`ExtractPlanarScreen`).
/// Returns the position after the data.
pub fn extract_planar_screen(data: &[u8], position: usize, memory: &mut [u16]) -> Result<usize, DegasError> {
    let end = position + memory.len() * 2;
    let bytes = data
        .get(position..end)
        .ok_or(DegasError::Truncated { needed: end, length: data.len() })?;
    for (dest, pair) in memory.iter_mut().zip(bytes.chunks_exact(2)) {
        *dest = u16::from_be_bytes([pair[0], pair[1]]);
    }
    Ok(end)
}

/// Extract RLE compressed screen data (`ExtractRLEData`).
/// Returns the position after the compressed data.
///
/// The data is a packet of RLE encoded data for each plane of each scanline.
/// The planes of a scanline are stored one after the other, so a whole
/// scanline (160 bytes) is decoded into a buffer, then interleaved into the
/// screen memory in the format expected by the ST(E) screen.
///
/// If x = control byte (8 bit signed):
/// * x <  0 - copy next byte (-x + 1) times
/// * x >= 0 - copy next (x + 1) bytes
///
/// Runs are clipped so malformed data can't overflow the scanline.
pub fn extract_rle_data(
    data: &[u8],
    mut position: usize,
    memory: &mut [u16],
    planes: usize,
    height: usize,
) -> Result<usize, DegasError> {
    const PIC_BYTEWIDTH: usize = 160; // Width of scanline in bytes
    let sl_bytewidth = PIC_BYTEWIDTH / planes; // Width of scanline for single plane in bytes
    let sl_looplength = sl_bytewidth / 2; // Width of scanline for single plane in words
    let truncated = |needed: usize| DegasError::Truncated { needed, length: data.len() };
    let mut scanline = [0u8; PIC_BYTEWIDTH];
    let mut screen_pointer = 0;
    for _ in 0..height {
        let mut buffer_pointer = 0;
        while buffer_pointer < PIC_BYTEWIDTH {
            let control = *data.get(position).ok_or_else(|| truncated(position + 1))?;
            position += 1;
            let room = PIC_BYTEWIDTH - buffer_pointer;
            if control & 0x80 != 0 {
                // PACKED DATA - repeat the next byte
                let size = (257 - control as usize).min(room);
                let value = *data.get(position).ok_or_else(|| truncated(position + 1))?;
                position += 1;
                scanline[buffer_pointer..buffer_pointer + size].fill(value);
                buffer_pointer += size;
            } else {
                // UNPACKED DATA - copy the next bytes
                let count = control as usize + 1;
                let size = count.min(room);
                let src = data.get(position..position + size).ok_or_else(|| truncated(position + size))?;
                scanline[buffer_pointer..buffer_pointer + size].copy_from_slice(src);
                buffer_pointer += size;
                position += count;
            }
        }
        // Interleave the depacked scanline into the screen memory
        for j in 0..sl_looplength {
            for k in 0..planes {
                let offset = k * sl_bytewidth + j * 2;
                memory[screen_pointer] = u16::from_be_bytes([scanline[offset], scanline[offset + 1]]);
                screen_pointer += 1;
            }
        }
    }
    Ok(position)
}

/// Read the 4 Degas Elite colour cycling definitions found after the picture
/// data, or an empty list if there aren't any.
pub fn extract_cycles(data: &[u8], position: usize) -> Vec<Cycle> {
    if data.len() < position + 32 {
        return Vec::new();
    }
    (0..4)
        .map(|i| {
            // word() can't fail here, as the length has been checked
            let w = |offset: usize| word(data, position + i * 2 + offset).unwrap_or(0) as i32;
            // Delay is stored as 128 minus the delay in 1/60ths of a second;
            // convert it to 1/1000ths of a second.
            let delay = (((128 - w(24)) * 1000) as f64 / 60.0).round();
            Cycle::new(w(0) as usize, w(8) as usize, w(16) - 1, delay)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rle_packed_and_literal_runs() {
        // One mode 2 scanline (1 plane, 160 bytes): 150 x 0xAB, then 10 literal bytes
        let mut data = vec![0x80, 0xAB, (256 - 20) as u8, 0xAB, 9]; // 129 + 21 = 150 (max packed run is 129)
        data.extend(0u8..10);
        let mut memory = [0u16; 80];
        let end = extract_rle_data(&data, 0, &mut memory, 1, 1).unwrap();
        assert_eq!(end, data.len());
        assert_eq!(memory[0], 0xABAB);
        assert_eq!(memory[74], 0xABAB);
        assert_eq!(memory[75], 0x0001);
        assert_eq!(memory[79], 0x0809);
    }

    #[test]
    fn rle_truncated_is_error() {
        let data = [0x05u8, 1, 2];
        let mut memory = [0u16; 80];
        assert!(matches!(extract_rle_data(&data, 0, &mut memory, 1, 1), Err(DegasError::Truncated { .. })));
    }

    #[test]
    fn rle_overlong_run_is_clipped() {
        // Two runs of 129 bytes are longer than a 160 byte scanline
        let data = [(256 - 128) as u8, 0x11, (256 - 128) as u8, 0x11];
        let mut memory = [0u16; 80];
        assert_eq!(extract_rle_data(&data, 0, &mut memory, 1, 1), Ok(4));
        assert!(memory.iter().all(|&w| w == 0x1111));
    }

    #[test]
    fn planar_truncated_is_error() {
        let mut memory = [0u16; 16000];
        assert!(extract_planar_screen(&[0; 100], 34, &mut memory).is_err());
    }

    #[test]
    fn cycles_need_32_bytes() {
        assert!(extract_cycles(&[0; 40], 10).is_empty());
        let mut data = vec![0u8; 32];
        data[1] = 2; // left colour of cycle 0
        data[9] = 9; // right colour of cycle 0
        data[17] = 2; // direction (stored as direction + 1)
        data[25] = 128 - 6; // 6/60ths of a second
        let c = extract_cycles(&data, 0)[0];
        assert_eq!((c.left_colour, c.right_colour, c.direction, c.delay), (2, 9, 1, 100.0));
    }
}
