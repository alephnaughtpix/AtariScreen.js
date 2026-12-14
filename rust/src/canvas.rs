//! Canvas handling - mirrors `#setup_canvas`, `#initialise_screen` and the
//! final drawing step of `Display()` in the ES6 version.
//!
//! The picture is rendered into an off-screen canvas at the native ST(E)
//! resolution, then copied (scaled if required) to the visible canvas.

use wasm_bindgen::prelude::*;
use wasm_bindgen::{Clamped, JsCast};
use web_sys::{CanvasRenderingContext2d, Document, Element, HtmlCanvasElement, ImageData};

/// Size of the visible canvas when autoscaling.
const FULL_WIDTH: u32 = 640;
const FULL_HEIGHT: u32 = 400;

pub struct Canvas {
    /// Visible canvas (the `canvas` property).
    pub element: HtmlCanvasElement,
    context: CanvasRenderingContext2d,
    /// Off-screen canvas at native ST(E) resolution.
    buffer: HtmlCanvasElement,
    buffer_context: CanvasRenderingContext2d,
}

fn context_2d(canvas: &HtmlCanvasElement) -> Result<CanvasRenderingContext2d, JsValue> {
    canvas
        .get_context("2d")?
        .ok_or_else(|| JsValue::from_str("AtariScreen: 2D canvas not supported"))?
        .dyn_into::<CanvasRenderingContext2d>()
        .map_err(JsValue::from)
}

fn create_canvas(document: &Document) -> Result<HtmlCanvasElement, JsValue> {
    document.create_element("canvas")?.dyn_into::<HtmlCanvasElement>().map_err(JsValue::from)
}

impl Canvas {
    /// Create the canvas and attach it to `parent`.
    pub fn new(document: &Document, parent: &Element, name: &str) -> Result<Canvas, JsValue> {
        let element = create_canvas(document)?;
        element.set_id(name);
        element.set_width(FULL_WIDTH);
        element.set_height(FULL_HEIGHT);
        parent.append_child(&element)?;
        let context = context_2d(&element)?;
        let buffer = create_canvas(document)?;
        let buffer_context = context_2d(&buffer)?;
        Ok(Canvas { element, context, buffer, buffer_context })
    }

    /// Set up canvas sizes. Resizing a canvas clears it and resets its state,
    /// so this is only called when the mode or the 'scale' property changes.
    pub fn setup(&self, width: u32, height: u32, scale: bool) {
        if self.buffer.width() != width || self.buffer.height() != height {
            self.buffer.set_width(width);
            self.buffer.set_height(height);
        }
        if scale {
            self.element.set_width(FULL_WIDTH); // Make sure canvas is full size
            self.element.set_height(FULL_HEIGHT);
        } else {
            self.element.set_width(width); // Otherwise set canvas to actual screen dimensions
            self.element.set_height(height);
        }
        self.context.set_image_smoothing_enabled(false); // Switch off interpolation (reset by resizing)
    }

    /// Fill the visible canvas with a colour ("#rrggbb").
    #[allow(deprecated)]
    pub fn clear(&self, colour: &str) {
        self.context.set_fill_style(&JsValue::from_str(colour));
        self.context.fill_rect(0.0, 0.0, self.element.width() as f64, self.element.height() as f64);
    }

    /// Draw packed RGBA pixels to the visible canvas.
    pub fn present(&self, pixels: &[u32], width: u32, height: u32) -> Result<(), JsValue> {
        // View the u32 pixels as bytes (R,G,B,A - WebAssembly is little endian)
        // SAFETY: u8 has no alignment requirement and the length covers exactly the same memory.
        let bytes = unsafe { std::slice::from_raw_parts(pixels.as_ptr() as *const u8, pixels.len() * 4) };
        let image = ImageData::new_with_u8_clamped_array_and_sh(Clamped(bytes), width, height)?;
        self.buffer_context.put_image_data(&image, 0.0, 0.0)?;
        self.context.draw_image_with_html_canvas_element_and_dw_and_dh(
            &self.buffer,
            0.0,
            0.0,
            self.element.width() as f64,
            self.element.height() as f64,
        )
    }
}
