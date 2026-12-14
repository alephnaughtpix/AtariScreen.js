//! ST(E) graphics modes - mirrors the `switch` in the ES6 `SetMode`.

/// Words of screen memory (32000 bytes) - the same for every mode.
pub const SCREEN_WORDS: usize = 16000;

/// Description of one ST(E) graphics mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mode {
    pub number: u8,
    pub planes: usize,
    pub width: u32,
    pub height: u32,
    pub default_palette: &'static [u16],
}

const LOW_PALETTE: [u16; 16] = [
    0xFFF, 0xF00, 0x0F0, 0xFF0, 0x00F, 0xF0F, 0x0FF, 0x555, 0x333, 0xF33, 0x3F3, 0xFF3, 0x33F, 0xF3F,
    0x3FF, 0,
];
const MED_PALETTE: [u16; 4] = [0xFFF, 0xF00, 0x0F0, 0];
const HIGH_PALETTE: [u16; 2] = [0, 0xFFF];

/// The 3 standard ST(E) modes:
///   0 = Low res, 320 x 200, 16 colours
///   1 = Med res, 640 x 200, 4 colours
///   2 = Hi res,  640 x 400, monochrome
pub const MODES: [Mode; 3] = [
    Mode { number: 0, planes: 4, width: 320, height: 200, default_palette: &LOW_PALETTE },
    Mode { number: 1, planes: 2, width: 640, height: 200, default_palette: &MED_PALETTE },
    Mode { number: 2, planes: 1, width: 640, height: 400, default_palette: &HIGH_PALETTE },
];

impl Mode {
    /// Get a mode; anything outside 0-2 gives low res, as in the ES6 version.
    pub fn get(number: i32) -> Mode {
        if (0..=2).contains(&number) {
            MODES[number as usize]
        } else {
            MODES[0]
        }
    }

    pub fn pixels(&self) -> usize {
        (self.width * self.height) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_fill_screen_memory() {
        for m in MODES {
            // Every mode uses exactly 16000 words: pixels * planes / 16
            assert_eq!(m.pixels() * m.planes / 16, SCREEN_WORDS);
            assert_eq!(m.default_palette.len(), 1 << m.planes);
        }
    }

    #[test]
    fn invalid_mode_is_low_res() {
        assert_eq!(Mode::get(-1).number, 0);
        assert_eq!(Mode::get(7).number, 0);
        assert_eq!(Mode::get(2).number, 2);
    }
}
