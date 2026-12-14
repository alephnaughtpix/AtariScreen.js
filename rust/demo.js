// Demo of the Rust/WebAssembly AtariScreen - the same as extras/demo.js.
//
// The only API difference: cycles are added with AddCycle(), as the
// 'cycles' property returns copies.

import init, { AtariScreen } from './pkg/atari_screen.js';

let downloadURL = null;     // Blob URL currently used by the download link

// Point the download link at a PNG of the screen (a Blob URL, as browsers
// block pages from opening data: URLs in a new tab)
function update_download_link(screen) {
    screen.canvas.toBlob((blob) => {
        if (downloadURL) URL.revokeObjectURL(downloadURL);  // Free the previous picture
        downloadURL = URL.createObjectURL(blob);
        document.getElementById('download').href = downloadURL;
    }, 'image/png');
}

// Test card - columns of colours 0-15
function test_card(screen) {
    const memory = screen.screen_memory;    // Live view of the screen memory
    for (let i = 0; i < memory.length; i += 4) {
        memory[i] = 21845;
        memory[i + 1] = 13107;
        memory[i + 2] = 3855;
        memory[i + 3] = 255;
    }
}

// Read the selected file into an ArrayBuffer, then hand it to a callback
function load(evt, onLoad) {
    const file = evt.target.files[0];
    if (!file) return;
    file.arrayBuffer().then((buffer) => {
        try { onLoad(buffer); }
        catch (e) { alert(e.message); }     // eg RangeError for a damaged file
    });
}

async function main() {
    await init();
    document.getElementById('status').innerHTML = '<em>WebAssembly loaded.</em>';

    // Load and display a picture
    const testScreen = new AtariScreen(0, document.getElementById('test'), 'myTest');
    test_card(testScreen);
    testScreen.Display();
    update_download_link(testScreen);
    document.getElementById('files').addEventListener('change', (evt) => load(evt, (buffer) => {
        testScreen.scale = document.getElementById('autoscale').checked;
        testScreen.ExtractDegasElite(buffer);
        testScreen.Display();
        update_download_link(testScreen);
        document.getElementById('pic-info1').textContent = testScreen.width + ' x ' + testScreen.height +
            ', ST(E) mode ' + testScreen.mode + ', ' + testScreen.palette.length + ' colours';
    }));

    // Colour cycling demo: test card with a black -> white STE gradient
    // (0, 0x888, 0x111, 0x999 ... - see extras/demo.js for why)
    const testScreen2 = new AtariScreen(0, document.getElementById('test2'), 'myTest2', true);
    test_card(testScreen2);
    let colour = 0, lsb = 0x888;
    for (let i = 0; i < 16; i++) {
        lsb ^= 0x888;                                   // Exclusive OR STE least significant bits
        testScreen2.SetPaletteValue(i, colour + lsb);   // Combine "STFM" and "STE" values
        if (lsb > 0) colour += 0x111;                   // Go to next STFM grey
    }
    testScreen2.AddCycle(0, 15, 1, 100);                // Colours 0-15, moving right, every 1/10 s
    testScreen2.Display();

    const button = document.getElementById('cyclingButton');
    document.getElementById('files2').addEventListener('change', (evt) => load(evt, (buffer) => {
        testScreen2.ExtractDegasElite(buffer);          // Also stops any cycling
        testScreen2.Display();
        button.value = 'Start Cycling';
    }));

    // Toggle colour cycling demo on and off
    button.disabled = false;
    button.addEventListener('click', () => {
        const cycles = testScreen2.cycles;
        if (cycles.length && cycles[0].animating) {     // If animation is running
            testScreen2.StopCycle(0);                   // Stop it
            testScreen2.Display();                      // ... and reset to start palette
            button.value = 'Start Cycling';
        } else if (testScreen2.StartCycleAnimation(0) >= 0) {
            button.value = 'Stop Cycling';
        } else {
            alert('This picture has no colour cycling in slot 0.');
        }
    });
}

main();
