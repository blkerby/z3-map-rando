use crate::{Patcher, SnesAddr, import::Importer};
use anyhow::Result;
use retiling_catalog::{Flip, TileGraphic, graphics::canonicalize_tile};
use std::collections::BTreeMap;

/// Decode the 512 vanilla dialogue glyphs, each two 8×8 2bpp tiles with three extra columns as
/// described for `repack_font`. Glyphs drawn with outlines are shifted left a pixel so that their
/// 8-pixel tiles include the outlines.
pub(crate) fn decode_glyphs(rom: &[u8]) -> Vec<[u8; 44]> {
    let font_start = SnesAddr(0x8e8000).to_pc();
    let masks_start = SnesAddr(0x8eb844).to_pc();
    let mut source = font_start.as_usize();
    let mut glyphs = Vec::new();
    for mask in rom[masks_start.as_usize()..masks_start.as_usize() + 512 * 5]
        .as_chunks::<5>()
        .0
    {
        let mut glyph = [0u8; 44];
        for (group, &bits) in mask.iter().enumerate() {
            for bit in 0..8 {
                if bits & (0x80 >> bit) != 0 {
                    glyph[4 + group * 8 + bit] = rom[source];
                    source += 1;
                }
            }
        }
        glyphs.push(glyph);
    }

    // Shift 0–9 and A–Z ($A0–$C3) left a pixel to include the outlines in the ninth column.
    // The small credits letters and punctuation (the glyph halves in Credits_CharacterToTile)
    // need the same shift, which vanilla applied when building the BG3 font.
    for range in [
        0xa0..=0xc3,
        0xcf..=0xd1,
        0xd4..=0xd7,
        0xd9..=0xdb,
        0xec..=0xfe,
    ] {
        for glyph in &mut glyphs[range] {
            for half in glyph.as_chunks_mut::<22>().0 {
                for row in 0..8 {
                    for plane in 0..2 {
                        let ninth_pixel = (half[16 + plane] >> (7 - row)) & 1;
                        let byte = &mut half[2 * row + plane];
                        *byte = (*byte << 1) | ninth_pixel;
                    }
                }
            }
        }
    }

    glyphs
}

/// Fit the dialogue font into the 8-pixel character cells drawn by `messages.asm`.
///
/// Each vanilla glyph is 11×16: two halves, each an 8×8 2bpp tile (16 bytes) followed by three
/// extra columns (one byte per column and plane, top row in the high bit). Only the tiles are
/// drawn now, so the extra columns are dropped from every glyph after moving any needed pixels
/// into the tiles. The font is stored compressed: a 40-bit mask per glyph selects which of the
/// decompressed bytes 4–43 are present. Store the offset of each glyph in ROM so it matches
/// the packed data even when loading a save state from another build.
pub(crate) fn repack_font(
    patcher: &mut Patcher,
    rom: &[u8],
    glyph_offsets: SnesAddr,
) -> Result<()> {
    let font_start = SnesAddr(0x8e8000).to_pc();
    let masks_start = SnesAddr(0x8eb844).to_pc();
    let mut glyphs = decode_glyphs(rom);

    // The heart piece diagram pairs a left glyph using all 11 columns with a right glyph using
    // its first five, 16 pixels in all. Shift each right glyph right by three pixels and fill its
    // first three columns from the left glyph's extra columns. $E6 has the same extra columns as
    // $E5, so they share the right glyph $E7.
    for (left, right) in [(0xe5, 0xe7), (0xe8, 0xe9), (0xea, 0xeb)] {
        let left_glyph = glyphs[left];
        for half in 0..2 {
            let left_half = &left_glyph[22 * half..22 * half + 22];
            let right_half = &mut glyphs[right][22 * half..22 * half + 22];
            for row in 0..8 {
                for plane in 0..2 {
                    let mut byte = right_half[2 * row + plane] >> 3;
                    for column in 0..3 {
                        let pixel = (left_half[16 + 2 * column + plane] >> (7 - row)) & 1;
                        byte |= pixel << (7 - column);
                    }
                    right_half[2 * row + plane] = byte;
                }
            }
        }
    }

    // The wanted poster portrait, Hylian symbols, choice arrow, and direction arrows (up, down,
    // right, left, up-right, down-right, down-left, up-left) follow the English text.
    const SYMBOLS: [u16; 14] = [
        0xd2, 0xd3, 0xdd, 0xde, 0xdf, 0xe4, 0xe0, 0xe1, 0xe2, 0xe3, 0x1f0, 0x1f1, 0x1f2, 0x1f3,
    ];
    let font: &[u8; (patch_catalog::ENGLISH_GLYPHS.len() + SYMBOLS.len()) * 32] =
        include_bytes!("../../../data/english_font.2bpp");
    let letters = patch_catalog::ENGLISH_GLYPHS
        .iter()
        .map(|&(_, slot)| u16::from(slot));
    for (slot, tiles) in letters.chain(SYMBOLS).zip(font.as_chunks::<32>().0) {
        let glyph = &mut glyphs[usize::from(slot)];
        glyph[..16].copy_from_slice(&tiles[..16]);
        glyph[22..38].copy_from_slice(&tiles[16..]);
    }

    // Recolor the key glyphs from the text glyphs, which draw the body in color 2 and the
    // outline in color 1, to an outline in color 3 and the body in color 1 or color 2.
    let count = patch_catalog::KEY_GLYPH_CHARACTERS.len();
    for (index, &ch) in patch_catalog::KEY_GLYPH_CHARACTERS.iter().enumerate() {
        let source = glyphs[usize::from(patch_catalog::get_glyph(ch)?)];
        let mut color_1 = source;
        let mut color_2 = source;
        for half in [0, 22] {
            for row in 0..8 {
                let plane_0 = source[half + 2 * row];
                let plane_1 = source[half + 2 * row + 1];
                color_1[half + 2 * row] = plane_0 | plane_1;
                color_1[half + 2 * row + 1] = plane_0;
                color_2[half + 2 * row + 1] = plane_0 | plane_1;
            }
        }
        glyphs[0x100 + index] = color_1;
        glyphs[0x100 + count + index] = color_2;
    }

    let mut packed = Vec::new();
    let mut masks = Vec::new();
    let mut offsets = Vec::new();
    for glyph in &mut glyphs {
        offsets.extend_from_slice(&(packed.len() as u16).to_le_bytes());
        glyph[16..22].fill(0);
        glyph[38..44].fill(0);
        let mut mask = [0u8; 5];
        for offset in 4..44 {
            if glyph[offset] != 0 {
                mask[(offset - 4) / 8] |= 0x80 >> ((offset - 4) % 8);
                packed.push(glyph[offset]);
            }
        }
        masks.extend(mask);
    }
    // The patcher checks that the packed data and the masks do not overlap.
    patcher.context("font data").write(font_start, packed)?;
    patcher.context("font masks").write(masks_start, masks)?;
    patcher
        .context("glyph offsets")
        .write(glyph_offsets.to_pc(), offsets)
}

/// Resolve catalog graphics while decoding each referenced ROM sheet only once.
pub struct TileGraphicResolver<'a> {
    importer: &'a Importer,
    sheets: BTreeMap<u8, Vec<[[u8; 8]; 8]>>,
}

impl<'a> TileGraphicResolver<'a> {
    pub fn create(importer: &'a Importer) -> Self {
        Self {
            importer,
            sheets: BTreeMap::new(),
        }
    }

    pub fn resolve(&mut self, graphic: &TileGraphic) -> Result<[[u8; 8]; 8]> {
        let reference = match graphic {
            TileGraphic::Custom { pixels } => return Ok(*pixels),
            TileGraphic::Vanilla(reference) => reference,
        };
        if !self.sheets.contains_key(&reference.sheet) {
            self.sheets.insert(
                reference.sheet,
                self.importer
                    .read_background_graphics_sheet(reference.sheet)?,
            );
        }
        let canonical =
            canonicalize_tile(&self.sheets[&reference.sheet][usize::from(reference.tile)]);
        let mut pixels = [[0; 8]; 8];
        for (y, row) in pixels.iter_mut().enumerate() {
            let source_y = match reference.flip {
                Flip::Vertical | Flip::Both => 7 - y,
                _ => y,
            };
            for (x, pixel) in row.iter_mut().enumerate() {
                let source_x = match reference.flip {
                    Flip::Horizontal | Flip::Both => 7 - x,
                    _ => x,
                };
                let index = canonical.pixels[source_y * 8 + source_x];
                *pixel = reference.color_indexes[usize::from(index)];
            }
        }
        Ok(pixels)
    }
}

pub fn decode_3bpp_tiles(data: &[u8]) -> Vec<[[u8; 8]; 8]> {
    let mut tiles = Vec::with_capacity(64);
    for tile_index in 0..64 {
        let mut tile = [[0; 8]; 8];
        for (y, row) in tile.iter_mut().enumerate() {
            for (x, pixel) in row.iter_mut().enumerate() {
                let c0 = (data[tile_index * 24 + y * 2] >> (7 - x)) & 1;
                let c1 = (data[tile_index * 24 + y * 2 + 1] >> (7 - x)) & 1;
                let c2 = (data[tile_index * 24 + y + 16] >> (7 - x)) & 1;
                *pixel = c0 | c1 << 1 | c2 << 2;
            }
        }
        tiles.push(tile);
    }
    tiles
}

pub(crate) use retiling_catalog::graphics::encode_bgr555;

pub(crate) fn encode_4bpp_tile(pixels: &[[u8; 8]; 8], upper_half: bool) -> [u8; 32] {
    let mut output = [0; 32];
    for y in 0..8 {
        for (x, &pixel) in pixels[y].iter().enumerate() {
            let pixel = if upper_half && pixel != 0 {
                pixel + 8
            } else {
                pixel
            };
            let mask = 0x80 >> x;
            if pixel & 1 != 0 {
                output[y * 2] |= mask;
            }
            if pixel & 2 != 0 {
                output[y * 2 + 1] |= mask;
            }
            if pixel & 4 != 0 {
                output[16 + y * 2] |= mask;
            }
            if pixel & 8 != 0 {
                output[16 + y * 2 + 1] |= mask;
            }
        }
    }
    output
}
