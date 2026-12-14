//! Palette handling - mirrors `SetPalette`, `SetPaletteValue` and the static
//! helpers (`#hex`, `#pack`) of the ES6 version.

/// Lookup for "#RRGGBB" values (a 0-F component doubled up).
const HEX: [&str; 16] = [
    "00", "11", "22", "33", "44", "55", "66", "77", "88", "99", "aa", "bb", "cc", "dd", "ee", "ff",
];

/// One palette entry in all the forms AtariScreen needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colour {
    /// ST(E) colour register value (0xRGB, STE format).
    pub value: u16,
    /// 8 bit red, green and blue.
    pub rgb: [u8; 3],
}

impl Colour {
    /// Convert an ST(E) colour register value.
    ///
    /// ST(E) colour value is in the format %0000rRRRgGGGbBBB, where R,G,B = ST
    /// colour value and r,g,b = least significant bit of STE colour value.
    /// Each component is rearranged to 0-F, then multiplied by 0x11 to get 0-FF.
    pub fn from_st(value: u16) -> Colour {
        let v = value as u32;
        // & 00000RRR00000000 >> 7 = RRR0, & 0000r00000000000 >> 11 = 000r
        let red = ((v & 0x700) >> 7) | ((v & 0x800) >> 11);
        // & 000000000GGG0000 >> 3 = GGG0, & 00000000g0000000 >> 7 = 000g
        let green = ((v & 0x70) >> 3) | ((v & 0x80) >> 7);
        // & 0000000000000BBB << 1 = BBB0, & 000000000000b000 >> 3 = 000b
        let blue = ((v & 7) << 1) | ((v & 8) >> 3);
        Colour {
            value,
            rgb: [(red * 0x11) as u8, (green * 0x11) as u8, (blue * 0x11) as u8],
        }
    }

    /// Web colour string "#rrggbb".
    pub fn css(&self) -> String {
        let [r, g, b] = self.rgb;
        format!("#{}{}{}", HEX[(r >> 4) as usize], HEX[(g >> 4) as usize], HEX[(b >> 4) as usize])
    }

    /// Pack into a 32 bit value stored as bytes R,G,B,255 in ImageData.
    /// (WebAssembly is always little endian.)
    #[inline]
    pub fn rgba(&self) -> u32 {
        pack(self.rgb[0], self.rgb[1], self.rgb[2])
    }
}

/// Pack R,G,B into a little endian RGBA pixel.
#[inline]
pub fn pack(r: u8, g: u8, b: u8) -> u32 {
    0xFF00_0000 | ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
}

/// The screen palette.
///
/// `colours` holds the register values; `pixels` is the display palette
/// (what is actually drawn), which colour cycling rotates. `restore` is the
/// backup taken when cycling starts.
#[derive(Clone, Debug, Default)]
pub struct Palette {
    pub colours: Vec<Colour>,
    pub pixels: Vec<[u8; 3]>,
    pub restore: Vec<[u8; 3]>,
}

impl Palette {
    pub fn len(&self) -> usize {
        self.colours.len()
    }

    pub fn is_empty(&self) -> bool {
        self.colours.is_empty()
    }

    /// Set palette range (`SetPalette`). If `cycling` is true the new colours
    /// also become the backup palette, as in the ES6 version.
    pub fn set(&mut self, values: &[u16], cycling: bool) {
        self.colours = values.iter().map(|&v| Colour::from_st(v)).collect();
        self.pixels = self.colours.iter().map(|c| c.rgb).collect();
        if cycling {
            self.restore = self.pixels.clone();
        }
    }

    /// Set a single colour register (`SetPaletteValue`). Out of range indexes are ignored.
    pub fn set_value(&mut self, index: usize, value: u16) {
        if index < self.colours.len() {
            let c = Colour::from_st(value);
            self.colours[index] = c;
            self.pixels[index] = c.rgb;
        }
    }

    /// Register values (`palette` property).
    pub fn values(&self) -> Vec<u16> {
        self.colours.iter().map(|c| c.value).collect()
    }

    /// Web colour strings (`canvas_palette` property).
    pub fn css(&self) -> Vec<String> {
        self.colours.iter().map(|c| c.css()).collect()
    }

    /// Back up the display palette (used when cycling starts).
    pub fn backup(&mut self) {
        self.restore = self.pixels.clone();
    }

    /// Fill a packed RGBA lookup table from the display palette.
    pub fn fill_rgba(&self, table: &mut [u32; 16]) {
        for (slot, p) in table.iter_mut().zip(self.pixels.iter()) {
            *slot = pack(p[0], p[1], p[2]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn st_colours_convert() {
        assert_eq!(Colour::from_st(0xFFF).css(), "#ffffff");
        assert_eq!(Colour::from_st(0x000).css(), "#000000");
        assert_eq!(Colour::from_st(0x700).css(), "#ee0000");
        // STE least significant bit is stored in the top bit of each nibble
        assert_eq!(Colour::from_st(0x888).css(), "#111111");
        assert_eq!(Colour::from_st(0x111).css(), "#222222");
        assert_eq!(Colour::from_st(0x555).rgb, [0xAA, 0xAA, 0xAA]);
    }

    #[test]
    fn pack_is_rgba_bytes() {
        assert_eq!(pack(0x12, 0x34, 0x56).to_le_bytes(), [0x12, 0x34, 0x56, 0xFF]);
    }
}
