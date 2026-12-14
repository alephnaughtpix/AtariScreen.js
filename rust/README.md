# AtariScreen.js - Rust/WebAssembly version

A Rust port of `es6-js/AtariScreen-es6.js`, compiled to WebAssembly. It has the same class name, methods and properties, and is tested to produce **identical pixels** to the ES6 version for every sample picture.

## Should I use it?

The ES6 version is already fast, so this is mainly for code quality and reuse rather than speed:

| | ES6 | Rust/WebAssembly |
|---|---|---|
| `Display()` (SENIOR1.PC1, Chrome) | ~0.7 ms | ~0.5 ms |
| `ExtractDegasElite()` | ~0.22 ms | ~0.22 ms |
| Download size | 6.4 KB (minified) | 53 KB `.wasm` + 30 KB JS loader |
| Loading | `<script>` tag | ES module + `await init()`, served over HTTP |

## Structure

The source mirrors the sections of the ES6 class:

| File | ES6 equivalent |
|---|---|
| `src/lib.rs` | The class: `Screen` core (plain Rust) |
| `src/wasm.rs` | Constructor, public methods and PROPERTIES exported to JavaScript |
| `src/modes.rs` | `SetMode` mode table and default palettes |
| `src/palette.rs` | `SetPalette`, `SetPaletteValue`, `#hex`, `#pack` |
| `src/display.rs` | The bit plane loops in `Display()` |
| `src/degas.rs` | `ExtractDegasElite`, `ExtractPalette`, `ExtractPlanarScreen`, `ExtractRLEData` |
| `src/cycle.rs` | `StartCycle`, `GetNextCycle`, `StopCycle`, animation stepping |
| `src/canvas.rs` | `#setup_canvas`, `#initialise_screen`, drawing to the canvas |

Only `canvas.rs` and `wasm.rs` use browser APIs, so everything else is tested natively with `cargo test`.

## Building

Needs [Rust](https://rustup.rs), the `wasm32-unknown-unknown` target and [wasm-pack](https://rustwasm.github.io/wasm-pack/):

```
rustup target add wasm32-unknown-unknown
cargo install wasm-pack
```

From the project root:

```
npm run build:rust      # wasm-pack build --target web --release  ->  rust/pkg/
npm run test:rust       # cargo test (native unit + sample picture tests)
```

## Usage

WebAssembly can't be loaded from `file://` URLs, so the page must be served over HTTP. To try the demo:

```
node rust/serve.mjs
```

Then open <http://localhost:8080/rust/>. The side-by-side comparison with the ES6 version is at <http://localhost:8080/rust/tests/>.

If you use your own web server, it must serve `.wasm` files (as `application/wasm`), and the demo pictures (`.PI?` / `.PC?`). IIS doesn't serve unknown file types, so the project includes a `web.config` that adds them.

(`readme.html` in this folder is an HTML copy of this file, linked from the main `index.html`.)

In your own page, copy the `pkg/` folder and load it as an ES module:

```html
<script type="module">
    import init, { AtariScreen } from './pkg/atari_screen.js';
    await init();

    const screen = new AtariScreen(0, document.getElementById('demo_placeholder'), 'demo');
    // ... Any screen manipulation goes here ...
    screen.Display();
</script>
```

## Differences from the ES6 version

The methods and their return values are the same. The differences are because Rust can't watch plain JavaScript objects for changes:

* **`cycles` returns copies.** `screen.cycles.push({...})` has no effect; use **`AddCycle(left_colour, right_colour, direction, delay)`** (returns the new cycle id), or assign a whole new array: `screen.cycles = [{left_colour: 0, right_colour: 15, direction: 1, delay: 100}]`.
* **`palette`, `canvas_palette`, `pixel_palette` and `default_palette` return copies.** Change colours with `SetPaletteValue` / `SetPalette`, or assign `screen.palette = [...]`.
* **`screen_memory` is a live `Uint16Array` view** of the WebAssembly memory, so writing to it changes the screen, as in the ES6 version. Get it again from `screen.screen_memory` rather than keeping it for a long time.
* **`free()`** releases the screen's memory and stops its animation. JavaScript doesn't free WebAssembly objects automatically.
* Damaged or truncated pictures throw a `RangeError`, as in the ES6 version.
