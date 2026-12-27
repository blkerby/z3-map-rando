//! Custom Link sprites: reading ZSPR files and rendering previews.

pub mod catalog;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

/// 28 rows of eight 16x16 blocks of 4bpp tiles.
pub const GRAPHICS_SIZE: usize = 0x7000;
/// Green, blue, and red mail and bunny palettes: 15 BGR555 colors each, omitting transparency.
pub const MAIL_PALETTES_SIZE: usize = 4 * 30;
/// Power Glove and Titan's Mitt colors in BGR555.
pub const GLOVE_COLORS_SIZE: usize = 2 * 2;

/// A preview is a row of 16x26 frames.
pub const PREVIEW_WIDTH: usize = 16 * PREVIEW_FRAMES.len();
pub const PREVIEW_HEIGHT: usize = 26;

/// Graphics offset of the 16x16 block of Link's head facing down.
const PREVIEW_HEAD: usize = 0x40;
/// Link facing down: standing, then the distinct poses of walking. Each has the graphics offset of
/// the body's 16x16 block, whether it is mirrored, and how many pixels the head is raised.
const PREVIEW_FRAMES: [(usize, bool, usize); 8] = [
    (0x4c0, false, 0),
    (0x500, true, 0),
    (0x540, false, 1),
    (0x4940, false, 2),
    (0x4980, false, 0),
    (0x540, true, 1),
    (0x4940, true, 2),
    (0x4980, true, 0),
];

/// A sprite replacing Link, in the ROM's own formats.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LinkSprite {
    pub name: String,
    pub author: String,
    pub graphics: Vec<u8>,
    pub mail_palettes: Vec<u8>,
    pub glove_colors: Vec<u8>,
}

impl LinkSprite {
    /// Read a ZSPR file, whose integers are little-endian:
    ///
    /// | Offset | Size | Contents |
    /// | --- | --- | --- |
    /// | `$00` | 4 | `ZSPR` |
    /// | `$04` | 1 | Version, 1 |
    /// | `$05` | 4 | Checksum and its complement |
    /// | `$09` | 4 | Graphics offset |
    /// | `$0D` | 2 | Graphics size |
    /// | `$0F` | 4 | Palette offset |
    /// | `$13` | 2 | Palette size |
    /// | `$15` | 2 | Sprite type, 1 for the player |
    /// | `$17` | 6 | Reserved |
    /// | `$1D` | | Null-terminated UTF-16 name and author, then an ASCII author |
    pub fn read_zspr(data: &[u8]) -> Result<Self> {
        ensure!(data.starts_with(b"ZSPR"), "This is not a ZSPR file.");
        let header = data.get(..0x1d).context("The ZSPR file is incomplete.")?;
        let graphics_start = u32::from_le_bytes(header[0x09..0x0d].try_into()?) as usize;
        let graphics_size = usize::from(u16::from_le_bytes([header[0x0d], header[0x0e]]));
        let palettes_start = u32::from_le_bytes(header[0x0f..0x13].try_into()?) as usize;
        let palettes_size = usize::from(u16::from_le_bytes([header[0x13], header[0x14]]));
        let sprite_type = u16::from_le_bytes([header[0x15], header[0x16]]);
        ensure!(
            header[4] == 1
                && sprite_type == 1
                && graphics_size == GRAPHICS_SIZE
                && palettes_size == MAIL_PALETTES_SIZE + GLOVE_COLORS_SIZE,
            "This ZSPR file is not a supported Link sprite."
        );
        let mut strings = data[0x1d..].as_chunks().0.iter();
        let name = read_utf16(&mut strings);
        let author = read_utf16(&mut strings);
        let incomplete = "The ZSPR file is incomplete.";
        let graphics = data.get(graphics_start..).context(incomplete)?;
        let graphics = graphics.get(..GRAPHICS_SIZE).context(incomplete)?;
        let palettes = data.get(palettes_start..).context(incomplete)?;
        let palettes = palettes.get(..palettes_size).context(incomplete)?;
        let (mail_palettes, glove_colors) = palettes.split_at(MAIL_PALETTES_SIZE);
        Ok(Self {
            name,
            author,
            graphics: graphics.to_vec(),
            mail_palettes: mail_palettes.to_vec(),
            glove_colors: glove_colors.to_vec(),
        })
    }

    /// Draw the frames of `PREVIEW_FRAMES` in green mail, as rows of RGBA pixels.
    pub fn render_preview(&self) -> Vec<u8> {
        let mut image = vec![0; PREVIEW_WIDTH * PREVIEW_HEIGHT * 4];
        for (frame, (body, mirrored, raised)) in PREVIEW_FRAMES.into_iter().enumerate() {
            for (block, mirrored, top) in [(body, mirrored, 10), (PREVIEW_HEAD, false, 2 - raised)]
            {
                for y in 0..16 {
                    for x in 0..16 {
                        // A block's lower tiles are one row of 16 tiles after its upper tiles.
                        let tile = &self.graphics[block + y / 8 * 0x200 + x / 8 * 0x20..];
                        let row = y % 8 * 2;
                        let shift = 7 - x % 8;
                        let mut color = 0;
                        for (bit, offset) in
                            [row, row + 1, row + 16, row + 17].into_iter().enumerate()
                        {
                            color |= usize::from(tile[offset] >> shift & 1) << bit;
                        }
                        if color == 0 {
                            continue;
                        }
                        let entry = &self.mail_palettes[(color - 1) * 2..];
                        let bgr555 = u16::from_le_bytes([entry[0], entry[1]]);
                        let column = frame * 16 + if mirrored { 15 - x } else { x };
                        let pixel = ((top + y) * PREVIEW_WIDTH + column) * 4;
                        for channel in 0..3 {
                            let value = (bgr555 >> (channel * 5) & 0x1f) as u8;
                            image[pixel + channel] = value << 3 | value >> 2;
                        }
                        image[pixel + 3] = 0xff;
                    }
                }
            }
        }
        image
    }
}

/// Read UTF-16 code units through the next null.
fn read_utf16(units: &mut std::slice::Iter<[u8; 2]>) -> String {
    let mut text = Vec::new();
    for unit in units {
        let unit = u16::from_le_bytes(*unit);
        if unit == 0 {
            break;
        }
        text.push(unit);
    }
    String::from_utf16_lossy(&text)
}
