/* AtariScreen v0.6 (2026-12-14)
 *
 * Emulate bit plane screen on an Atari 16/24 bit computer.
 *
 * Uses HTML5 Canvas
 *
 * Example usage:
 * 
 *   var testPlace = document.getElementById('test');
 *   testScreen = new AtariScreen(0, testPlace, 'myTest');
 *    :
 *   testScreen.Display();
 *
 */


/* Create AtariScreen object
 * 
 * This creates a canvas object emulating an ST(E) screen.
 *
 * mode = ST(E) graphics mode (integer 0-2)
 * element = HTML element to attach canvas to
 * name = ID name of object (string)
 * autoscale (optional) = whether to automatically scale the screen to the canvas
 */
function AtariScreen(mode, element, name, autoscale) {
    if (autoscale === undefined) autoscale = true;      // If not defined, set to true as default

    // CONSTRUCTOR ::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::

    // Private variables
    var palette,
        canvas_palette,
        pixel_palette,
        restore_palette,
        screen_width,
        screen_height,
        screen_mode,
        screen_planes,
        scaleX, 
        scaleY,
        defaultPalette,
        image_data,             // Reusable ImageData for the off-screen canvas
        pixels,                 // Uint32Array view onto image_data (one element per pixel)
        canvas_scale,           // Value of 'scale' the canvas was last set up for
        animation_frame = 0;    // requestAnimationFrame id of the colour cycling loop (0 = not running)

    // Initialise private variables
    var scale = autoscale;
    var ready = true;
    var screen_memory = new Uint16Array(16000);
    var colour_cycles = [];
    var rgba = new Uint32Array(16);     // Packed RGBA value for each palette entry
    restore_palette = [];

    // Lookup for "#RRGGBB" values (a 0-F component doubled up)
    var HEX = ['00', '11', '22', '33', '44', '55', '66', '77', '88', '99', 'aa', 'bb', 'cc', 'dd', 'ee', 'ff'];

    // Is this platform little endian? (Determines byte order of packed RGBA pixels)
    var LITTLE_ENDIAN = new Uint8Array(new Uint32Array([1]).buffer)[0] === 1;
    
    // Set up canvas
    var canvas = element.appendChild(document.createElement('canvas'));
    canvas.id = name;
    canvas.width = 640;
    canvas.height = 400;
    var context = canvas.getContext('2d');

    // Set up off-screen buffer canvas at native resolution
    var buffer_canvas = document.createElement('canvas');
    var buffer_context = buffer_canvas.getContext('2d');

    // Set up read/write properties
    this.canvas = canvas;
    // The following are get/set so they always reflect the current internal values
    // (width, height, planes, mode and ready are read only, as in the ES6 version)
    Object.defineProperties(this, {
        "width":  { get: function () { return screen_width; } },
        "height": { get: function () { return screen_height; } },
        "planes": { get: function () { return screen_planes; } },
        "mode":   { get: function () { return screen_mode; } },
        "ready":  { get: function () { return ready; } },
        "cycles":
            {
                get: function () { return colour_cycles; },
                set: function (val) { colour_cycles = val; }
            },
    	"scale":
	        {
	            get: function () { return scale; },
	            set: function (val) { scale = val; }
	        },
		"default_palette":
        	{
	            get: function () { return defaultPalette; }
        	},
    	"palette":
        	{
	            get: function () { return palette; },
	            set: function (val) { palette = val; }
        	},
        "canvas_palette":
        	{
	            get: function () { return canvas_palette; },
	            set: function (val) { canvas_palette = val; }
        	},
        "pixel_palette":
        	{
	            get: function () { return pixel_palette; },
	            set: function (val) { pixel_palette = val; }
        	},
        "screen_memory":
        	{
	            get: function () { return screen_memory; },
	            set: function (val) { screen_memory = val; }
        	}
    });
    
    // Set up public methods
    this.SetMode = SetMode;
    this.Display = Display;
    this.SetPalette = SetPalette;
    this.SetPaletteValue = SetPaletteValue;
    this.ExtractDegasElite = ExtractDegasElite;
    this.ExtractPalette = ExtractPalette;
    this.ExtractPlanarScreen = ExtractPlanarScreen;
    this.ExtractRLEData = ExtractRLEData;
    this.StartCycle = StartCycle;
    this.GetNextCycle = GetNextCycle;
    this.StartCycleAnimation = StartCycleAnimation;
    this.StopCycle = StopCycle;
    this.Show = show;
    this.Hide = hide;

    // Finally, initialise AtariScreen in the required graphics mode
    SetMode(mode);
    
    // END OF CONSTRUCTOR :::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::


    
    // PRIVATE METHODS ::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::

    function show() {
        canvas.style.visibility = 'visible';
    }

    function hide() {
        canvas.style.visibility = 'hidden';
    }

    /* Set up canvas for AtariScreen
     *
     * Resizing a canvas clears it and resets its state, so this is only done
     * when the graphics mode or the 'scale' property changes - not every frame.
     */
    function setupCanvas() {
        // Off-screen buffer is always at the native ST(E) resolution
        if (!image_data || image_data.width !== screen_width || image_data.height !== screen_height) {
            buffer_canvas.width = screen_width;
            buffer_canvas.height = screen_height;
            image_data = buffer_context.createImageData(screen_width, screen_height);
            pixels = new Uint32Array(image_data.data.buffer);
        }
        if (scale) {                                // If we're doing autoscaling
            canvas.width = 640;                     // make sure canvas is full size 
            canvas.height = 400;
        } else {
            canvas.width = screen_width;            // Otherwise set canvas to actual screen dimensions
            canvas.height = screen_height;
        }
        context.imageSmoothingEnabled = false;      // Switch off interpolation (reset by resizing)
        canvas_scale = scale;
        return context;                             // Return canvas context
    }

    /* Initialise blank AtariScreen */
    function initialiseScreen() {
        setupCanvas();                                          // Set the canvas up
        context.fillStyle = canvas_palette[0];                  // Get background colour
        context.fillRect(0, 0, canvas.width, canvas.height);    // Fill screen with background colour
    }

    /* Get colour cycle info, or null if the id is invalid / there's no such cycle */
    function getCycle(cycle_id) {
        if ((cycle_id >= 0) && (cycle_id <= 3))
            return colour_cycles[cycle_id] || null;
        return null;
    }

    /* Check a cycle's colour range lies inside the palette */
    function validRange(cycle_info) {
        var left = cycle_info.left_colour, right = cycle_info.right_colour;
        return (left >= 0) && (left <= right) && (right < pixel_palette.length);
    }

    /* Is any colour cycle currently on? */
    function anyCycleOn() {
        for (var i = 0; i < colour_cycles.length; i++)
            if (colour_cycles[i] && colour_cycles[i].on) return true;
        return false;
    }

    /* Stop all colour cycling (used when the mode/palette is reset) */
    function stopAllCycles() {
        for (var i = 0; i < colour_cycles.length; i++)
            if (colour_cycles[i]) { colour_cycles[i].on = false; colour_cycles[i].animating = false; }
        if (animation_frame) {
            cancelAnimationFrame(animation_frame);
            animation_frame = 0;
        }
    }

    /* Single animation loop shared by all colour cycles.
     *
     * Each animating cycle is stepped when its own delay has elapsed, and the
     * screen is redrawn at most once per frame.
     */
    function animate(now) {
        var changed = false, running = false;
        for (var i = 0; i < colour_cycles.length; i++) {
            var c = colour_cycles[i];
            if (!c || !c.animating) continue;
            running = true;
            if (now >= c.next_time) {
                GetNextCycle(i);
                var delay = Math.max(c.delay, 1);
                c.next_time += delay;
                if (c.next_time < now) c.next_time = now + delay;   // Fallen behind (e.g. tab hidden): resync
                changed = true;
            }
        }
        if (changed) Display();
        animation_frame = running ? requestAnimationFrame(animate) : 0;
    }

    // Pack R,G,B into a 32 bit value that is stored as bytes R,G,B,255 in ImageData
    function pack(r, g, b) {
        return LITTLE_ENDIAN
            ? ((255 << 24) | (b << 16) | (g << 8) | r) >>> 0
            : ((r << 24) | (g << 16) | (b << 8) | 255) >>> 0;
    }

    // END OF PRIVATE METHODS :::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::
    


    // PUBLIC METHODS :::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::

    /* Set AtariScreen graphics mode and initialise with default palette
    *
    * newmode = graphics mode
    *
    * These are based on the standard ST(E) graphics modes:
    *   0 = Low res, 320 x 200, 16 colours
    *   1 = Med res, 640 x 200, 4 colours
    *   2 = Hi res,  640 x 400, monochrome
    */
    function SetMode(newmode) {
        newmode = (typeof newmode === "undefined") ? 0 : newmode; // If undefined, set to lores
        newmode = ((0 > newmode) || (newmode > 2)) ? 0 : newmode; // If outside range, set to lores
        stopAllCycles();                                          // Palette is reset, so stop any cycling
        switch (newmode) {
        case 0:
            // ST lo-res
            {
                screen_planes = 4;
                scaleX = 2;
                scaleY = 2; // 320 x 200
                screen_width = 320;
                screen_height = 200;
                defaultPalette = new Uint16Array([0xFFF, 0xF00, 0x0F0, 0xFF0, 0x00F, 0xF0F, 0x0FF, 0x555, 0x333, 0xF33, 0x3F3, 0xFF3, 0x33F, 0xF3F, 0x3FF, 0]);
                SetPalette(defaultPalette);
                break;
            }
        case 1:
            // ST med-res
            {
                screen_planes = 2;
                scaleX = 1;
                scaleY = 2; // 640 x 200
                screen_width = 640;
                screen_height = 200;
                defaultPalette = new Uint16Array([0xFFF, 0xF00, 0x0F0, 0]);
                SetPalette(defaultPalette);
                break;
            }
        case 2:
            // ST hi-res
            {
                screen_planes = 1;
                scaleX = 1;
                scaleY = 1; // 640 x 400
                screen_width = 640;
                screen_height = 400;
                defaultPalette = new Uint16Array([0, 0xFFF]);
                SetPalette(defaultPalette);
                break;
            }
        }
        initialiseScreen();
        screen_mode = newmode;
        return newmode;
    };

    /* Display AtariScreen on canvas
    *
    * This plots the planar data in the AtariScreen buffer as a true colour 
    * image onto the canvas according to the colour register values.
    */
    function Display() {
        if (ready) {
            ready = false;
            // Only reconfigure the canvas if the 'scale' setting has changed
            if (canvas_scale !== scale) setupCanvas();
            // Pack the display palette into 32 bit RGBA values, so each pixel is a single write
            var i;
            for (i = 0; i < pixel_palette.length; i++)
                rgba[i] = pack(pixel_palette[i][0], pixel_palette[i][1], pixel_palette[i][2]);
            var mem = screen_memory, pix = pixels, pal = rgba;
            var length = pix.length >> 4;                   // Number of 16 pixel blocks
            var p = 0, m = 0, j, a, b, c, d;
            // For each 16 pixel block, the colour index of each pixel is built from 1 bit
            // of each plane word (bit 15 = leftmost pixel). A separate loop for each plane
            // count avoids an inner loop per pixel.
            switch (screen_planes) {
                case 4:
                    for (i = 0; i < length; i++) {
                        a = mem[m]; b = mem[m + 1]; c = mem[m + 2]; d = mem[m + 3]; m += 4;
                        for (j = 15; j >= 0; j--)
                            pix[p++] = pal[((a >> j) & 1) | (((b >> j) & 1) << 1) | (((c >> j) & 1) << 2) | (((d >> j) & 1) << 3)];
                    }
                    break;
                case 2:
                    for (i = 0; i < length; i++) {
                        a = mem[m]; b = mem[m + 1]; m += 2;
                        for (j = 15; j >= 0; j--)
                            pix[p++] = pal[((a >> j) & 1) | (((b >> j) & 1) << 1)];
                    }
                    break;
                default:
                    for (i = 0; i < length; i++) {
                        a = mem[m++];
                        for (j = 15; j >= 0; j--)
                            pix[p++] = pal[(a >> j) & 1];
                    }
            }
            // Render at native resolution, then copy (scaled if required) to the visible canvas
            buffer_context.putImageData(image_data, 0, 0);
            context.drawImage(buffer_canvas, 0, 0, canvas.width, canvas.height);
            ready = true;
        }
        return ready;
    };

    /* Set palette range
    * 
    * newpalette = array of palette values
    */
    function SetPalette(newpalette) {
        var length = newpalette.length;
        palette = new Array(length);                // Palette of ST(E) register values 
        canvas_palette = new Array(length);         // Palette of Web colour values   
        pixel_palette = new Array(length);          // Palette of canvas pixel colour values    
        restore_palette = new Array(length);        // Backup palette
        for (var i = 0; i < length; i++)            // Set palette values
            SetPaletteValue(i, newpalette[i]);
        if (anyCycleOn())                           // If cycling, the new palette becomes the backup
            for (i = 0; i < length; i++)
                restore_palette[i] = pixel_palette[i].slice();
        // (Properties are getters onto these variables, so no relinking is needed)
    };

    /* Convert ST(E) colour register value to HTML5 colour value.
    *
    * color = index of colour register (0 - 15)
    * value = ST(E) hex colour value (0xRGB)
    *
    * ST(E) colour value is in the format %0000rRRRgGGGbBBB
    * Where R,G,B = ST colour value
    *   and r,g,b = least significant bit of STE colour value
    *
    * This extracts the values 0-F for each of the R,G,B components
    * and then multiplies by 0x11 to get 0-FF for each (eg 0xA -> 0xAA).
    * 
    * Result as string "#RRGGBB" 
    */
    function SetPaletteValue(colour, value) {
        // & 00000RRR00000000 >> 7  = RRR0 } = RRRr -> 0-F
        // & 0000r00000000000 >> 11 = 000r }
        var red = ((value & 0x700) >> 7) | ((value & 0x800) >> 11);
        // & 000000000GGG0000 >> 3  = GGG0 } = GGGg -> 0-F
        // & 00000000g0000000 >> 7  = 000g }
        var green = ((value & 0x70) >> 3) | ((value & 0x80) >> 7);
        // & 0000000000000BBB << 1  = BBB0 } = BBBb -> 0-F
        // & 000000000000b000 >> 3  = 000b }
        var blue = ((value & 7) << 1) | ((value & 8) >> 3);
        palette[colour] = value;
        // Convert components to "#RRGGBB" value
        canvas_palette[colour] = '#' + HEX[red] + HEX[green] + HEX[blue];
        // Add to pixel RGB palette for display method
        pixel_palette[colour] = [red * 0x11, green * 0x11, blue * 0x11];
    };

    /* Extract Degas Elite file to AtariScreen object
    *
    * data = Degas Elite file in an ArrayBuffer object
    *
    * This also saves any colour cycling information to 
    * the "cycles" property.
    *
    * This does not automatically display the screen. 
    * To do this call the 'Display' method.
    */
    function ExtractDegasElite(data) {
        var dv = new DataView(data);                        // Get reader for buffer data
        // Initial flag is a word comprised of [Compression flag byte & Graphics mode byte]
        var mode_data = dv.getUint16(0); // Get initial file header flag
        SetMode(mode_data & 0x00FF);                        // Set ST(E) graphics mode.
        ExtractPalette(dv, 2);                              // Extract palette information
        var position;
        if ((mode_data & 0x8000) > 0)                       // Detect if compressed 
            position = ExtractRLEData(dv, 34);              // If .PC? file
        else
            position = ExtractPlanarScreen(dv, 34);         // If .PI? file

        // Degas Elite files differ from earlier Degas files in that they have a list of 4 colour cycling
        // definitions at the end, so now this is checked for. 
        colour_cycles = [];                                 // Reset colour animations list
        if ((data.byteLength - position) >= 32) {           // If there's colour animation info at the end
            for (var i = 0; i < 4; i++) {                   // For each of the 4 animation slots
                var colour_animation = new Object();        // Create the animation object
                colour_animation.left_colour = dv.getUint16(position + (i * 2));        // Left (start) colour
                colour_animation.right_colour = dv.getUint16(position + (i * 2) + 8);   // Right (end) colour
                colour_animation.direction = dv.getUint16(position + (i * 2) + 16) - 1; // Direction (-1=<, 0=off, 1=>)
                // Animation delay- this is a bit funny as it's expressed as 128 *minus* the delay
                // (128 is the maximum value), and it's expressed in 1/60ths of a second. (Remember this was a
                // picture format developed by a US company for the Atari platform, so their monitors would have a 60Hz 
                // refresh rate.) So as well as getting the value, it's converted from 1/60ths of a second to 1/1000ths
                // of a second to make it more Javascript friendly.
                colour_animation.delay = Math.round(
                    ((128 - // Value taken from 128
                        dv.getUint16(position + (i * 2) + 24)   // Get value
                    ) * 1000) / 60);                            // Convert 1/60ths to 1/1000ths second
                colour_animation.position = colour_animation.left_colour;   // Reset position of cycling to start
                colour_animation.length = (
                    colour_animation.right_colour - colour_animation.left_colour
                    ) + 1;                                      // Get length of cycle range
                colour_animation.on = false;                    // Reset animation flags;
                colour_animation.animating = false;
                colour_cycles.push(colour_animation);           // Add animation to the list
            }
        }
        // ('cycles' property is a getter onto colour_cycles, so no relinking is needed)
    };

    /* Extract palette information
    * 
    * dv = DataView of ArrayBuffer containing palette information
    * position = position in ArrayBuffer
    *
    * Assumes palette is a series of contiguous words containing valid
    * ST(E) colour values in the order they appear in the registers.
    */
    function ExtractPalette(dv, position) {
        var length = palette.length;                // Get palette length according to the graphics mode
        var newpalette = new Uint16Array(length);   // Copy the palette from the buffer data
        for (var i = 0; i < length; i++) {
            newpalette[i] = dv.getUint16(position);
            position += 2;                          // Move to next word
        }
        SetPalette(newpalette);                     // Set the palette in the AtariScreen object
    };

    /* Extract uncompressed planar screen data to AtariScreen object
    * 
    * dv = DataView of ArrayBuffer containing planar screen data
    * position = position in ArrayBuffer
    * Returns the length of the data
    */
    function ExtractPlanarScreen(dv, position) {
        var mem = screen_memory;
        var length = mem.length;                        // Get screen memory length (usually 16000 words)
        if (position + (length * 2) > dv.byteLength)    // Check the picture data is all there
            throw new RangeError('AtariScreen: picture data is truncated');
        for (var i = 0; i < length; i++) {              // Copy from ArrayBuffer to AtariScreen buffer
            mem[i] = dv.getUint16(position);
            position += 2;                              // Move to next word
        }
        return position;                                // Return length of data
    };

    /* Extract RLE compressed screen data to AtariScreen object
    * 
    * dv = DataView of ArrayBuffer containing compressed bitmap information
    * position = position in ArrayBuffer
    * Returns the length of the compressed data
    *
    * This decodes the RLE encoded data, and outputs to the screen buffer.
    *
    * The data is composed of a packet of RLE encoded data for each plane
    * for each scanline of the picture. The decoding process involves 
    * depacking each packet for a scanline to a buffer, and then outputting
    * the buffer to the screen buffer in the interleaved bitmap format
    * expected by the ST(E) screen.
    *
    * In RLE encoded data, packed/unpacked data is headed by a control 
    * byte, which is an 8 bit (2's complement) signed byte.
    * 
    * If x = control byte:
    * # x <  0 - copy next byte (-x + 1) times into buffer
    * # x >= 0 - copy next (x + 1) bytes into buffer.
    *
    * The planes of a scanline are stored one after the other, so a whole
    * scanline (160 bytes) is decoded in one go. Runs are clipped so that
    * malformed data can't overflow the scanline, and truncated data throws
    * a RangeError.
    */
    function ExtractRLEData(dv, position) {
        var pic_bytewidth = 160;                                // Width of scanline in bytes
        var planes = screen_planes;
        var sl_bytewidth = (pic_bytewidth / planes);            // Width of scanline for single plane in bytes
        var sl_looplength = (sl_bytewidth / 2);                 // Width of scanline for single plane in words
        var src = new Uint8Array(dv.buffer, dv.byteOffset, dv.byteLength);  // Byte view of the file data
        var src_length = src.length;
        var scanline = new Uint8Array(pic_bytewidth);           // Set up scanline buffer 
        var mem = screen_memory;
        var i, j, k,                                            // Set up loop variables
            buffer_pointer,                                     // Pointer to scanline buffer
            control_byte,                                       // Variable for control byte
            size,                                               // Size of decoded data
            offset;
        var screen_pointer = 0;                                 // Set pointer to start of output screen buffer                
        for (i = 0; i < screen_height; i++) {                   // Do for each scan line...
            buffer_pointer = 0;                                 // Go to start of scanline buffer
            while (buffer_pointer < pic_bytewidth) {            // Decode until a scanline's worth of data is complete
                if (position >= src_length)
                    throw new RangeError('AtariScreen: compressed picture data is truncated');
                control_byte = src[position++];                 // Get control byte (8 bit 2's complement signed)
                if (control_byte & 0x80) {                      // If sign bit set... -> PACKED DATA    
                    size = buffer_pointer + Math.min((256 - control_byte) + 1, pic_bytewidth - buffer_pointer);
                    control_byte = src[position++];             // Get next byte- this is the packed data
                    while (buffer_pointer < size)               // Repeat it for the size of the unpacked data
                        scanline[buffer_pointer++] = control_byte;
                } else {                                        // If sign bit not set... -> UNPACKED DATA
                    size = buffer_pointer + Math.min(control_byte + 1, pic_bytewidth - buffer_pointer);
                    k = position + control_byte + 1;            // Position after the literal bytes
                    while (buffer_pointer < size)               // Copy them to the scanline buffer
                        scanline[buffer_pointer++] = src[position++];
                    position = k;
                }
            }
            // Now we have depacked the scanline, copy it to interleaved bitmap data in the screen buffer.
            for (j = 0; j < sl_looplength; j++) {               // For each word of the plane data
                for (k = 0; k < planes; k++) {                  // For each plane
                    offset = (k * sl_bytewidth) + (j << 1);
                    mem[screen_pointer++] = (scanline[offset] << 8) | scanline[offset + 1]; // Big endian word
                }
            }
        }
        return position;                                        // Return length of compressed data
    };


    /* Initialise colour cycling
    * 
    * cycle_id = index of colour cycling animation (0-3)
    * start_animation (optional) = true if starting animation interrupt (default is false)
    * Returns true if successful
    */
    function StartCycle(cycle_id, start_animation) {
        if (start_animation === undefined) start_animation = false; // default = false
        var cycle_info = getCycle(cycle_id);                // Get reference for the colour cycling info (0-3)
        if (!cycle_info || !cycle_info.direction || !validRange(cycle_info))
            return false;                                   // Don't bother if there's no cycle, direction or valid range
        if (!anyCycleOn()) {                                // Back up palette - unless another cycle is already
            var length = pixel_palette.length;              // running, in which case the backup holds the
            restore_palette = new Array(length);            // original colours and must be kept
            for (var i = 0; i < length; i++)
                restore_palette[i] = pixel_palette[i].slice();
        }
        cycle_info.position = cycle_info.left_colour;       // Reset position of cycling to start
        cycle_info.length = (
            cycle_info.right_colour - cycle_info.left_colour
            ) + 1;                                          // Get length of cycle range
        cycle_info.on = true;                               // Flag we're ready to start
        if (start_animation)                                // Start animation interrupt if specified
            StartCycleAnimation(cycle_id);
        return true;                                        // Operation fully successful   
    };

    /* Execute next step of colour cycling
    * 
    * cycle_id = index of colour cycling animation (0-3)
    * Returns true if successful
    */
    function GetNextCycle(cycle_id) {
        var cycle_info = getCycle(cycle_id);                // Get reference for the colour cycling info (0-3)
        if (!cycle_info || !cycle_info.on) return false;    // Don't bother if it's not on  
        var left = cycle_info.left_colour;                  // Get left most boundary of cycling
        var right = cycle_info.right_colour;                // Get right most boundary of cycling
        var current_position = cycle_info.position - cycle_info.direction;  // Move forward/backward a step
        if (current_position > right)                       // If too far left or right, move to the other side
            current_position = left;
        if (current_position < left)
            current_position = right;
        cycle_info.position = current_position;
        var src, dest;
        for (var i = left; i <= right; i++) {               // Copy rotated range into the display palette
            if (current_position > right)                   // If we're past the end, go back to the start
                current_position = left;
            src = restore_palette[current_position++];
            dest = pixel_palette[i];                        // Update in place (no new arrays per step)
            dest[0] = src[0]; dest[1] = src[1]; dest[2] = src[2];
        }
        return true;                                        // Operation fully successful
    };

    /* Start animation interrupt for colour cycling
    * 
    * cycle_id = index of colour cycling animation (0-3)
    * Returns cycle_id if successful, -1 otherwise
    *
    * Calls StartCycle first if needed. All cycles share a single
    * requestAnimationFrame loop, so the screen is redrawn at most once per
    * frame however many cycles are running. Calling this twice is harmless.
    */
    function StartCycleAnimation(cycle_id) {
        var cycle_info = getCycle(cycle_id);                // Get reference for the colour cycling info
        if (!cycle_info || !cycle_info.direction) return -1;            // Don't bother if there's no direction
        if (!cycle_info.on && !StartCycle(cycle_id)) return -1;         // Make sure cycling is initialised
        if (!cycle_info.animating) {                        // Don't start it twice
            cycle_info.next_time = performance.now() + Math.max(cycle_info.delay, 1);
            cycle_info.animationId = cycle_id;
            cycle_info.animating = true;                    // Set animating flag to true
            if (!animation_frame)                           // Start the shared animation loop if not running
                animation_frame = requestAnimationFrame(animate);
        }
        return cycle_id;                                    // Return id (if successful)
    };

    /* Stop colour cycling
    *
    * If the animation interrupt is running, this will be stopped.
    * Only this cycle's colour range is restored, so other cycles carry on.
    * 
    * cycle_id = index of colour cycling animation (0-3)
    * Returns true if successful
    */
    function StopCycle(cycle_id) {
        var cycle_info = getCycle(cycle_id);                // Get reference for the colour cycling info  
        if (!cycle_info || !cycle_info.on) return false;    // Don't bother if it's not on
        cycle_info.animating = false;                       // Animation loop stops itself once nothing is animating
        for (var i = cycle_info.left_colour; i <= cycle_info.right_colour; i++)
            if (restore_palette[i]) pixel_palette[i] = restore_palette[i].slice();  // Restore this range
        cycle_info.position = cycle_info.left_colour;
        cycle_info.on = false;
        return true;                                        // Operation fully successful
    };

    // END OF PUBLIC METHODS ::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::::

}

// Kept for backwards compatibility (no longer used internally)
window.requestAnimFrame = (function(){
	return  window.requestAnimationFrame       || 
		window.webkitRequestAnimationFrame || 
		window.mozRequestAnimationFrame    || 
		window.oRequestAnimationFrame      || 
		window.msRequestAnimationFrame     || 
		function(/* function */ callback, /* DOMElement */ element){
			window.setTimeout(callback, 1000 / 60);
		};
})();

