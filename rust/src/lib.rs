//! AtariScreen v0.6 (Rust/WebAssembly version)
//!
//! Emulate bit plane screen on an Atari 16/24 bit computer.
//!
//! This mirrors the structure and API of `es6-js/AtariScreen-es6.js`:
//!
//! | ES6 section                    | Rust module      |
//! |--------------------------------|------------------|
//! | class, constructor, PROPERTIES | `lib.rs`         |
//! | `SetMode`                      | `modes.rs`       |
//! | `SetPalette`, static helpers   | `palette.rs`     |
//! | `Display` (pixel loops)        | `display.rs`     |
//! | `Extract*`                     | `degas.rs`       |
//! | `*Cycle*`                      | `cycle.rs`       |
//! | `#setup_canvas`, drawing       | `canvas.rs`      |
//!
//! Example usage (JavaScript):
//!
//! ```js
//! import init, { AtariScreen } from './pkg/atari_screen.js';
//! await init();
//! const testScreen = new AtariScreen(0, document.getElementById('test'), 'myTest');
//! testScreen.Display();
//! ```

pub mod canvas;
pub mod cycle;
pub mod degas;
pub mod display;
pub mod modes;
pub mod palette;

use cycle::Cycles;
use degas::DegasError;
use modes::{Mode, SCREEN_WORDS};
use palette::Palette;

// CORE SCREEN (plain Rust - no browser needed) :::::::::::::::::::::::::::::::::::::::::::::::::::

/// The emulated screen: mode, screen memory, palette and colour cycles.
///
/// This has no browser dependencies, so it can be used and tested natively.
pub struct Screen {
    pub mode: Mode,
    pub memory: Vec<u16>,
    pub palette: Palette,
    pub cycles: Cycles,
    /// Rendered pixels (packed RGBA, native resolution).
    pub pixels: Vec<u32>,
    rgba: [u32; 16],
}

impl Screen {
    pub fn new(mode: i32) -> Screen {
        let mut screen = Screen {
            mode: Mode::get(mode),
            memory: vec![0; SCREEN_WORDS],
            palette: Palette::default(),
            cycles: Cycles::default(),
            pixels: Vec::new(),
            rgba: [0; 16],
        };
        screen.set_mode(mode);
        screen
    }

    /// Set graphics mode and default palette (`SetMode`).
    /// Anything outside 0-2 gives low res. Running colour cycling is stopped.
    pub fn set_mode(&mut self, number: i32) -> u8 {
        self.cycles.stop_all(); // Palette is reset, so stop any cycling
        self.mode = Mode::get(number);
        self.palette.set(self.mode.default_palette, false);
        self.pixels.resize(self.mode.pixels(), 0);
        self.mode.number
    }

    /// Set palette range (`SetPalette`).
    pub fn set_palette(&mut self, values: &[u16]) {
        let cycling = self.cycles.any_on();
        self.palette.set(values, cycling);
    }

    /// Extract a Degas Elite file (`ExtractDegasElite`). Sets the mode,
    /// palette, screen memory and colour cycles from the file.
    pub fn extract_degas_elite(&mut self, data: &[u8]) -> Result<(), DegasError> {
        let (compressed, mode) = degas::read_header(data)?;
        self.set_mode(mode);
        let palette = degas::extract_palette(data, 2, self.palette.len())?;
        self.set_palette(&palette);
        let position = if compressed {
            self.extract_rle_data(data, 34)?
        } else {
            degas::extract_planar_screen(data, 34, &mut self.memory)?
        };
        self.cycles.list = degas::extract_cycles(data, position);
        Ok(())
    }

    /// Extract RLE compressed data for the current mode (`ExtractRLEData`).
    pub fn extract_rle_data(&mut self, data: &[u8], position: usize) -> Result<usize, DegasError> {
        let (planes, height) = (self.mode.planes, self.mode.height as usize);
        degas::extract_rle_data(data, position, &mut self.memory, planes, height)
    }

    /// Render the screen memory to `pixels` using the display palette.
    pub fn render(&mut self) -> &[u32] {
        self.palette.fill_rgba(&mut self.rgba);
        display::render(&self.memory, self.mode.planes, &self.rgba, &mut self.pixels);
        &self.pixels
    }
}

// WEBASSEMBLY INTERFACE :::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::

mod wasm;
pub use wasm::AtariScreen;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cycle::Cycle;

    #[test]
    fn new_screen_uses_mode_defaults() {
        let s = Screen::new(1);
        assert_eq!((s.mode.number, s.palette.len(), s.pixels.len()), (1, 4, 640 * 200));
        assert_eq!(s.memory.len(), SCREEN_WORDS);
    }

    #[test]
    fn set_mode_stops_cycling() {
        let mut s = Screen::new(0);
        s.cycles.list.push(Cycle::new(0, 15, 1, 100.0));
        assert!(s.cycles.start(0, &mut s.palette));
        s.set_mode(2);
        assert!(!s.cycles.any_on());
    }
}
