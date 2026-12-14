//! Colour cycling - mirrors `StartCycle`, `GetNextCycle` and `StopCycle` of
//! the ES6 version. The animation loop itself (which needs the browser) is in
//! `lib.rs`; this module is plain Rust so it can be unit tested natively.

use crate::palette::Palette;

/// One colour cycling definition (an entry of the `cycles` property).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cycle {
    /// Starting colour index of the animation.
    pub left_colour: usize,
    /// Ending colour index of the animation.
    pub right_colour: usize,
    /// Direction (-1 = left, 0 = off, 1 = right).
    pub direction: i32,
    /// Delay between steps in 1/1000ths of a second.
    pub delay: f64,
    /// Current position of the cycling.
    pub position: usize,
    /// Whether the cycle has been started.
    pub on: bool,
    /// Whether the cycle animation is running.
    pub animating: bool,
    /// Time of the next animation step (performance.now() milliseconds).
    pub next_time: f64,
}

impl Cycle {
    pub fn new(left_colour: usize, right_colour: usize, direction: i32, delay: f64) -> Cycle {
        Cycle {
            left_colour,
            right_colour,
            direction,
            delay,
            position: left_colour,
            on: false,
            animating: false,
            next_time: 0.0,
        }
    }

    /// Length of the cycle range (0 if the range is backwards).
    pub fn length(&self) -> usize {
        (self.right_colour + 1).saturating_sub(self.left_colour)
    }

    /// Check the cycle's colour range lies inside the palette.
    pub fn valid_range(&self, palette_length: usize) -> bool {
        self.left_colour <= self.right_colour && self.right_colour < palette_length
    }

    /// Delay used for scheduling (at least 1 ms).
    pub fn step_delay(&self) -> f64 {
        self.delay.max(1.0)
    }
}

/// The 4 (or fewer) colour cycles of a screen.
#[derive(Clone, Debug, Default)]
pub struct Cycles {
    pub list: Vec<Cycle>,
}

impl Cycles {
    /// Get colour cycle info for an id (0-3), if there is one.
    fn get(&mut self, id: i32) -> Option<&mut Cycle> {
        if (0..=3).contains(&id) {
            self.list.get_mut(id as usize)
        } else {
            None
        }
    }

    /// Is any colour cycle currently on?
    pub fn any_on(&self) -> bool {
        self.list.iter().any(|c| c.on)
    }

    /// Is any colour cycle currently animating?
    pub fn any_animating(&self) -> bool {
        self.list.iter().any(|c| c.animating)
    }

    /// Stop all colour cycling (used when the mode/palette is reset).
    pub fn stop_all(&mut self) {
        for c in &mut self.list {
            c.on = false;
            c.animating = false;
        }
    }

    /// Initialise colour cycling (`StartCycle`). Returns true if successful.
    pub fn start(&mut self, id: i32, palette: &mut Palette) -> bool {
        let already_on = self.any_on();
        let palette_length = palette.len();
        let cycle = match self.get(id) {
            Some(c) if c.direction != 0 && c.valid_range(palette_length) => c,
            _ => return false,
        };
        // Back up palette - unless another cycle is already running, in which
        // case the backup holds the original colours and must be kept.
        if !already_on {
            palette.backup();
        }
        cycle.position = cycle.left_colour;
        cycle.on = true;
        true
    }

    /// Execute next step of colour cycling (`GetNextCycle`). Returns true if successful.
    pub fn next(&mut self, id: i32, palette: &mut Palette) -> bool {
        let cycle = match self.get(id) {
            Some(c) if c.on => c,
            _ => return false,
        };
        let (left, right) = (cycle.left_colour as i64, cycle.right_colour as i64);
        // Move forward/backward a step; if too far left or right, move to the other side
        let mut current = cycle.position as i64 - cycle.direction as i64;
        if current > right {
            current = left;
        }
        if current < left {
            current = right;
        }
        cycle.position = current as usize;
        // Copy rotated range into the display palette
        let (left, right) = (left as usize, right as usize);
        let mut source = cycle.position;
        for i in left..=right {
            if source > right {
                source = left;
            }
            if let (Some(&colour), true) = (palette.restore.get(source), i < palette.pixels.len()) {
                palette.pixels[i] = colour;
            }
            source += 1;
        }
        true
    }

    /// Stop colour cycling (`StopCycle`). Only this cycle's colour range is
    /// restored, so other cycles carry on. Returns true if successful.
    pub fn stop(&mut self, id: i32, palette: &mut Palette) -> bool {
        let cycle = match self.get(id) {
            Some(c) if c.on => c,
            _ => return false,
        };
        cycle.animating = false;
        for i in cycle.left_colour..=cycle.right_colour {
            if let (Some(&colour), true) = (palette.restore.get(i), i < palette.pixels.len()) {
                palette.pixels[i] = colour;
            }
        }
        cycle.position = cycle.left_colour;
        cycle.on = false;
        true
    }

    /// Mark a cycle as animating (`StartCycleAnimation`), starting it first if
    /// needed. Returns false if it can't be animated. Calling it twice is harmless.
    pub fn start_animation(&mut self, id: i32, palette: &mut Palette, now: f64) -> bool {
        let needs_start = match self.get(id) {
            Some(c) if c.direction != 0 => !c.on,
            _ => return false,
        };
        if needs_start && !self.start(id, palette) {
            return false;
        }
        if let Some(cycle) = self.get(id) {
            if !cycle.animating {
                cycle.next_time = now + cycle.step_delay();
                cycle.animating = true;
            }
        }
        true
    }

    /// Step every animating cycle whose delay has elapsed.
    /// Returns (palette changed, anything still animating).
    pub fn tick(&mut self, now: f64, palette: &mut Palette) -> (bool, bool) {
        let mut changed = false;
        for id in 0..self.list.len() {
            let c = self.list[id];
            if c.animating && now >= c.next_time {
                self.next(id as i32, palette);
                let delay = c.step_delay();
                let cycle = &mut self.list[id];
                cycle.next_time += delay;
                if cycle.next_time < now {
                    cycle.next_time = now + delay; // Fallen behind (e.g. tab hidden): resync
                }
                changed = true;
            }
        }
        (changed, self.any_animating())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey_palette() -> Palette {
        let mut p = Palette::default();
        let values: Vec<u16> = (0..16u16).map(|i| (i * 0x111) & 0x777).collect();
        p.set(&values, false);
        p
    }

    #[test]
    fn full_rotation_returns_to_start() {
        let mut palette = grey_palette();
        let original = palette.pixels.clone();
        let mut cycles = Cycles { list: vec![Cycle::new(2, 9, 1, 100.0)] };
        assert!(cycles.start(0, &mut palette));
        cycles.next(0, &mut palette);
        // Moving right: colour 2 now shows what was in colour 9
        assert_eq!(palette.pixels[2], original[9]);
        assert_eq!(palette.pixels[3], original[2]);
        for _ in 1..8 {
            cycles.next(0, &mut palette);
        }
        assert_eq!(palette.pixels, original);
    }

    #[test]
    fn stop_restores_only_its_range() {
        let mut palette = grey_palette();
        let original = palette.pixels.clone();
        let mut cycles = Cycles { list: vec![Cycle::new(0, 3, 1, 100.0), Cycle::new(8, 11, -1, 100.0)] };
        assert!(cycles.start(0, &mut palette));
        assert!(cycles.start(1, &mut palette));
        cycles.next(0, &mut palette);
        cycles.next(1, &mut palette);
        assert!(cycles.stop(0, &mut palette));
        assert_eq!(palette.pixels[0..4], original[0..4]);
        assert_ne!(palette.pixels[8..12], original[8..12]); // still cycling
        assert!(cycles.stop(1, &mut palette));
        assert_eq!(palette.pixels, original);
    }

    #[test]
    fn invalid_cycles_are_safe() {
        let mut palette = grey_palette();
        let mut cycles = Cycles::default();
        assert!(!cycles.start(0, &mut palette));
        assert!(!cycles.next(9, &mut palette));
        assert!(!cycles.stop(-1, &mut palette));
        cycles.list.push(Cycle::new(5, 20, 1, 100.0)); // past the end of the palette
        cycles.list.push(Cycle::new(5, 2, 1, 100.0)); // backwards range
        cycles.list.push(Cycle::new(0, 15, 0, 100.0)); // no direction
        for id in 0..3 {
            assert!(!cycles.start(id, &mut palette));
            assert!(!cycles.start_animation(id, &mut palette, 0.0));
        }
        assert_eq!(cycles.list[1].length(), 0);
    }

    #[test]
    fn tick_steps_on_delay() {
        let mut palette = grey_palette();
        let mut cycles = Cycles { list: vec![Cycle::new(0, 15, 1, 100.0)] };
        assert!(cycles.start_animation(0, &mut palette, 0.0));
        assert!(cycles.start_animation(0, &mut palette, 0.0)); // twice is harmless
        assert_eq!(cycles.tick(50.0, &mut palette), (false, true));
        assert_eq!(cycles.tick(100.0, &mut palette), (true, true));
        cycles.stop(0, &mut palette);
        assert_eq!(cycles.tick(500.0, &mut palette), (false, false));
    }
}
