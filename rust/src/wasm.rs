//! The `AtariScreen` class exported to JavaScript - mirrors the public
//! methods and properties of the ES6 class, using the same names.

use crate::canvas::Canvas;
use crate::cycle::Cycle;
use crate::degas::DegasError;
use crate::Screen;
use js_sys::{Array, Object, Reflect, Uint16Array, Uint8Array};
use std::cell::RefCell;
use std::rc::{Rc, Weak};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlCanvasElement};

type AnimationClosure = Closure<dyn FnMut(f64)>;

/// Everything the animation loop also needs access to.
struct State {
    screen: Screen,
    canvas: Canvas,
    scale: bool,
    canvas_scale: bool, // Value of 'scale' the canvas was last set up for
    ready: bool,
    frame: Option<i32>, // requestAnimationFrame id of the colour cycling loop
}

/// Emulated Atari ST(E) screen attached to an HTML canvas.
#[wasm_bindgen]
pub struct AtariScreen {
    state: Rc<RefCell<State>>,
    animation: Rc<RefCell<Option<AnimationClosure>>>,
}

// PRIVATE HELPERS :::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::

fn window() -> web_sys::Window {
    web_sys::window().expect("AtariScreen needs a browser window")
}

fn now() -> f64 {
    window().performance().map(|p| p.now()).unwrap_or(0.0)
}

fn range_error(e: DegasError) -> JsValue {
    js_sys::RangeError::new(&e.to_string()).into()
}

/// Bytes covered by a DataView.
fn dv_bytes(dv: &js_sys::DataView) -> Vec<u8> {
    Uint8Array::new_with_byte_offset_and_length(&dv.buffer(), dv.byte_offset() as u32, dv.byte_length() as u32)
        .to_vec()
}

fn set(obj: &Object, key: &str, value: JsValue) {
    let _ = Reflect::set(obj, &JsValue::from_str(key), &value);
}

fn get_number(obj: &JsValue, key: &str) -> Option<f64> {
    Reflect::get(obj, &JsValue::from_str(key)).ok()?.as_f64()
}

/// Convert a cycle to a plain JS object (a copy).
fn cycle_to_js(c: &Cycle) -> JsValue {
    let o = Object::new();
    set(&o, "left_colour", (c.left_colour as f64).into());
    set(&o, "right_colour", (c.right_colour as f64).into());
    set(&o, "direction", (c.direction as f64).into());
    set(&o, "delay", c.delay.into());
    set(&o, "position", (c.position as f64).into());
    set(&o, "length", (c.length() as f64).into());
    set(&o, "on", c.on.into());
    set(&o, "animating", c.animating.into());
    o.into()
}

/// Convert a JS object with left_colour, right_colour, direction and delay to a cycle.
fn cycle_from_js(v: &JsValue) -> Cycle {
    let n = |k: &str| get_number(v, k).unwrap_or(0.0);
    Cycle::new(n("left_colour").max(0.0) as usize, n("right_colour").max(0.0) as usize, n("direction") as i32, n("delay"))
}

impl State {
    /// Set up canvas and fill it with background colour (`#initialise_screen`).
    fn initialise_screen(&mut self) {
        let m = self.screen.mode;
        self.canvas.setup(m.width, m.height, self.scale);
        self.canvas_scale = self.scale;
        if let Some(c) = self.screen.palette.colours.first() {
            self.canvas.clear(&c.css());
        }
    }

    fn cancel_frame(&mut self) {
        if let Some(id) = self.frame.take() {
            let _ = window().cancel_animation_frame(id);
        }
    }

    /// Display the screen (`Display`).
    fn display(&mut self) -> bool {
        if self.ready {
            self.ready = false;
            if self.canvas_scale != self.scale {
                // Only reconfigure the canvas if 'scale' has changed
                let m = self.screen.mode;
                self.canvas.setup(m.width, m.height, self.scale);
                self.canvas_scale = self.scale;
            }
            let (w, h) = (self.screen.mode.width, self.screen.mode.height);
            let pixels = self.screen.render();
            let _ = self.canvas.present(pixels, w, h);
            self.ready = true;
        }
        self.ready
    }
}

/// Request the next animation frame for the colour cycling loop.
fn request_frame(state: &mut State, animation: &Rc<RefCell<Option<AnimationClosure>>>) {
    if let Some(closure) = animation.borrow().as_ref() {
        state.frame = window().request_animation_frame(closure.as_ref().unchecked_ref()).ok();
    }
}

/// Create the shared animation loop closure. It only holds weak references,
/// so freeing the AtariScreen isn't prevented by the loop.
fn make_animation(state: Weak<RefCell<State>>, animation: Weak<RefCell<Option<AnimationClosure>>>) -> AnimationClosure {
    Closure::<dyn FnMut(f64)>::new(move |now: f64| {
        let (Some(state), Some(animation)) = (state.upgrade(), animation.upgrade()) else { return };
        let mut st = state.borrow_mut();
        st.frame = None;
        let st = &mut *st;
        let (changed, running) = st.screen.cycles.tick(now, &mut st.screen.palette);
        if changed {
            st.display();
        }
        if running {
            request_frame(st, &animation);
        }
    })
}

// PUBLIC METHODS ::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::

#[wasm_bindgen]
impl AtariScreen {
    /// Create AtariScreen object, emulating an ST(E) screen on a new canvas.
    ///
    /// * mode = ST(E) graphics mode (integer 0-2)
    /// * element = HTML element to attach canvas to
    /// * name = ID name of object (string)
    /// * autoscale (optional) = whether to automatically scale the screen to the canvas (default true)
    #[wasm_bindgen(constructor)]
    pub fn new(mode: i32, element: &Element, name: &str, autoscale: Option<bool>) -> Result<AtariScreen, JsValue> {
        let document = window().document().ok_or_else(|| JsValue::from_str("AtariScreen: no document"))?;
        let canvas = Canvas::new(&document, element, name)?;
        let scale = autoscale.unwrap_or(true);
        let mut state = State { screen: Screen::new(mode), canvas, scale, canvas_scale: scale, ready: true, frame: None };
        state.initialise_screen();
        let state = Rc::new(RefCell::new(state));
        let animation = Rc::new(RefCell::new(None));
        *animation.borrow_mut() = Some(make_animation(Rc::downgrade(&state), Rc::downgrade(&animation)));
        Ok(AtariScreen { state, animation })
    }

    /// Set graphics mode and default palette (0 = low, 1 = medium, 2 = high res).
    /// Returns the mode set.
    #[wasm_bindgen(js_name = SetMode)]
    pub fn set_mode(&self, newmode: Option<i32>) -> u8 {
        let mut st = self.state.borrow_mut();
        st.cancel_frame();
        let mode = st.screen.set_mode(newmode.unwrap_or(0));
        st.initialise_screen();
        mode
    }

    /// Display the screen memory on the canvas, using the current palette.
    #[wasm_bindgen(js_name = Display)]
    pub fn display(&self) -> bool {
        self.state.borrow_mut().display()
    }

    /// Set palette range from an array of ST(E) colour values.
    #[wasm_bindgen(js_name = SetPalette)]
    pub fn set_palette(&self, newpalette: Vec<u16>) {
        self.state.borrow_mut().screen.set_palette(&newpalette);
    }

    /// Set a colour register to an ST(E) colour value (0xRGB).
    #[wasm_bindgen(js_name = SetPaletteValue)]
    pub fn set_palette_value(&self, colour: usize, value: u16) {
        self.state.borrow_mut().screen.palette.set_value(colour, value);
    }

    /// Extract a Degas Elite file (ArrayBuffer) to the screen. Also loads any
    /// colour cycling info into `cycles`. Throws a RangeError if the data is truncated.
    #[wasm_bindgen(js_name = ExtractDegasElite)]
    pub fn extract_degas_elite(&self, data: &js_sys::ArrayBuffer) -> Result<(), JsValue> {
        let bytes = Uint8Array::new(data).to_vec();
        let mut st = self.state.borrow_mut();
        st.cancel_frame();
        let result = st.screen.extract_degas_elite(&bytes);
        st.initialise_screen();
        result.map_err(range_error)
    }

    /// Extract palette information from a DataView at a position.
    #[wasm_bindgen(js_name = ExtractPalette)]
    pub fn extract_palette(&self, dv: &js_sys::DataView, position: usize) -> Result<(), JsValue> {
        let mut st = self.state.borrow_mut();
        let values = crate::degas::extract_palette(&dv_bytes(dv), position, st.screen.palette.len()).map_err(range_error)?;
        st.screen.set_palette(&values);
        Ok(())
    }

    /// Extract uncompressed planar screen data from a DataView. Returns the position after the data.
    #[wasm_bindgen(js_name = ExtractPlanarScreen)]
    pub fn extract_planar_screen(&self, dv: &js_sys::DataView, position: usize) -> Result<usize, JsValue> {
        let mut st = self.state.borrow_mut();
        crate::degas::extract_planar_screen(&dv_bytes(dv), position, &mut st.screen.memory).map_err(range_error)
    }

    /// Extract RLE compressed screen data from a DataView. Returns the position after the data.
    #[wasm_bindgen(js_name = ExtractRLEData)]
    pub fn extract_rle_data(&self, dv: &js_sys::DataView, position: usize) -> Result<usize, JsValue> {
        self.state.borrow_mut().screen.extract_rle_data(&dv_bytes(dv), position).map_err(range_error)
    }

    /// Initialise colour cycling. Returns true if successful.
    #[wasm_bindgen(js_name = StartCycle)]
    pub fn start_cycle(&self, cycle_id: i32, start_animation: Option<bool>) -> bool {
        let ok = {
            let mut st = self.state.borrow_mut();
            let screen = &mut st.screen;
            screen.cycles.start(cycle_id, &mut screen.palette)
        };
        if ok && start_animation.unwrap_or(false) {
            self.start_cycle_animation(cycle_id);
        }
        ok
    }

    /// Execute next step of colour cycling. Returns true if successful.
    #[wasm_bindgen(js_name = GetNextCycle)]
    pub fn get_next_cycle(&self, cycle_id: i32) -> bool {
        let mut st = self.state.borrow_mut();
        let screen = &mut st.screen;
        screen.cycles.next(cycle_id, &mut screen.palette)
    }

    /// Start colour cycling animation (calls StartCycle if needed).
    /// All cycles share one requestAnimationFrame loop. Returns cycle_id, or -1 if unsuccessful.
    #[wasm_bindgen(js_name = StartCycleAnimation)]
    pub fn start_cycle_animation(&self, cycle_id: i32) -> i32 {
        let mut st = self.state.borrow_mut();
        let st = &mut *st;
        if !st.screen.cycles.start_animation(cycle_id, &mut st.screen.palette, now()) {
            return -1;
        }
        if st.frame.is_none() {
            request_frame(st, &self.animation);
        }
        cycle_id
    }

    /// Stop colour cycling, restoring this cycle's colours. Returns true if successful.
    #[wasm_bindgen(js_name = StopCycle)]
    pub fn stop_cycle(&self, cycle_id: i32) -> bool {
        let mut st = self.state.borrow_mut();
        let screen = &mut st.screen;
        screen.cycles.stop(cycle_id, &mut screen.palette)
    }

    /// Add a colour cycle definition (use this instead of `cycles.push`, as
    /// `cycles` returns a copy). Returns the new cycle id.
    #[wasm_bindgen(js_name = AddCycle)]
    pub fn add_cycle(&self, left_colour: usize, right_colour: usize, direction: i32, delay: f64) -> usize {
        let mut st = self.state.borrow_mut();
        st.screen.cycles.list.push(Cycle::new(left_colour, right_colour, direction, delay));
        st.screen.cycles.list.len() - 1
    }
}

// PROPERTIES ::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::

#[wasm_bindgen]
impl AtariScreen {
    /// The HTML5 canvas element used by the AtariScreen object.
    #[wasm_bindgen(getter)]
    pub fn canvas(&self) -> HtmlCanvasElement {
        self.state.borrow().canvas.element.clone()
    }

    /// Whether to automatically scale the screen image.
    #[wasm_bindgen(getter)]
    pub fn scale(&self) -> bool {
        self.state.borrow().scale
    }

    #[wasm_bindgen(setter)]
    pub fn set_scale(&self, val: bool) {
        self.state.borrow_mut().scale = val;
    }

    /// Screen memory: a Uint16Array view of the 16000 words in WebAssembly
    /// memory. Writes go straight to the screen, as in the ES6 version.
    /// (Get it again rather than keeping it, in case WebAssembly memory grows.)
    #[wasm_bindgen(getter)]
    pub fn screen_memory(&self) -> Uint16Array {
        let st = self.state.borrow();
        // SAFETY: the view is only valid until WebAssembly memory grows; this is documented above.
        unsafe { Uint16Array::view(&st.screen.memory) }
    }

    /// Replace the screen memory with an array of up to 16000 words.
    #[wasm_bindgen(setter)]
    pub fn set_screen_memory(&self, val: Vec<u16>) {
        let mut st = self.state.borrow_mut();
        let n = val.len().min(st.screen.memory.len());
        st.screen.memory[..n].copy_from_slice(&val[..n]);
    }

    /// Palette of ST(E) register values (a copy).
    #[wasm_bindgen(getter)]
    pub fn palette(&self) -> Vec<u16> {
        self.state.borrow().screen.palette.values()
    }

    #[wasm_bindgen(setter = palette)]
    pub fn set_palette_property(&self, val: Vec<u16>) {
        self.set_palette(val);
    }

    /// Palette as web colour strings "#rrggbb" (a copy).
    #[wasm_bindgen(getter)]
    pub fn canvas_palette(&self) -> Vec<String> {
        self.state.borrow().screen.palette.css()
    }

    /// Display palette as [r, g, b] arrays (a copy). Includes colour cycling.
    #[wasm_bindgen(getter)]
    pub fn pixel_palette(&self) -> Array {
        let st = self.state.borrow();
        st.screen.palette.pixels.iter().map(|p| Array::of3(&p[0].into(), &p[1].into(), &p[2].into())).collect()
    }

    /// Default palette for the current mode.
    #[wasm_bindgen(getter)]
    pub fn default_palette(&self) -> Vec<u16> {
        self.state.borrow().screen.mode.default_palette.to_vec()
    }

    /// Colour cycling info, as copies of the cycle objects.
    /// To add a cycle use AddCycle(), or set this property to a new array.
    #[wasm_bindgen(getter)]
    pub fn cycles(&self) -> Array {
        self.state.borrow().screen.cycles.list.iter().map(cycle_to_js).collect()
    }

    /// Replace the colour cycles with an array of objects with left_colour,
    /// right_colour, direction and delay. Stops any running cycling.
    #[wasm_bindgen(setter)]
    pub fn set_cycles(&self, val: Array) {
        let mut st = self.state.borrow_mut();
        st.cancel_frame();
        let screen = &mut st.screen;
        for id in 0..screen.cycles.list.len() as i32 {
            screen.cycles.stop(id, &mut screen.palette);
        }
        screen.cycles.list = val.iter().map(|v| cycle_from_js(&v)).collect();
    }

    /// [Read only] Width of the screen in pixels.
    #[wasm_bindgen(getter)]
    pub fn width(&self) -> u32 {
        self.state.borrow().screen.mode.width
    }

    /// [Read only] Height of the screen in pixels.
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> u32 {
        self.state.borrow().screen.mode.height
    }

    /// [Read only] Number of bitmap planes.
    #[wasm_bindgen(getter)]
    pub fn planes(&self) -> usize {
        self.state.borrow().screen.mode.planes
    }

    /// [Read only] Current ST(E) graphics mode.
    #[wasm_bindgen(getter)]
    pub fn mode(&self) -> u8 {
        self.state.borrow().screen.mode.number
    }

    /// [Read only] Whether the screen is ready for drawing.
    #[wasm_bindgen(getter)]
    pub fn ready(&self) -> bool {
        self.state.borrow().ready
    }
}

impl Drop for AtariScreen {
    fn drop(&mut self) {
        // Stop the animation loop when the object is freed
        if let Ok(mut st) = self.state.try_borrow_mut() {
            st.cancel_frame();
        }
    }
}
