//! Pages of the dungeon progress screen (`dungeon_progress.asm`), one per world. Each page is a
//! 256×224 BG2 image in palette 2: the background artwork, the title in the vanilla dialogue font,
//! and the dungeon names in `data/small_font.png`.

use crate::{Patcher, graphics::decode_glyphs};
use anyhow::{Context, Result, bail, ensure};
use patch_catalog::{PatchCatalog, ProgressDungeon};
use std::collections::HashMap;

const WIDTH: usize = 256;
const HEIGHT: usize = 224;
type Color = [u8; 3];
const BLACK: Color = [0, 0, 0];
const WHITE: Color = [255, 255, 255];
/// Outline color in the small font, drawn black. Black is transparent there.
const FONT_OUTLINE: Color = [82, 82, 82];

const TITLES: [&str; 2] = ["LIGHT WORLD DUNGEONS", "DARK WORLD DUNGEONS"];
/// Top-left of the title's 8×16 glyph cells, which the backgrounds' title gaps surround.
const TITLE_X: usize = 48;
const TITLE_Y: usize = 3;
/// Vanilla dialogue glyph of "A"; the other capitals follow.
const GLYPH_A: usize = 0xaa;

/// Left edges of the two columns of dungeon boxes, and the top of the first row.
const COLUMN_X: [usize; 2] = [32, 136];
const FIRST_ROW_Y: usize = 32;
/// Advance of a space in a dungeon name.
const NAME_SPACE: usize = 2;
/// BG2 tilemap word bits selecting palette 2.
const PALETTE_2: u16 = 0x0800;

struct Image {
    width: usize,
    pixels: Vec<Color>,
}

impl Image {
    fn get_pixel(&self, x: usize, y: usize) -> Color {
        self.pixels[y * self.width + x]
    }
}

/// Render both pages and write their characters, tilemaps, and palette.
pub(crate) fn write_dungeon_progress(
    patcher: &mut Patcher,
    rom: &[u8],
    patches: &PatchCatalog,
) -> Result<()> {
    let glyphs = decode_glyphs(rom);
    let font = read_png(include_bytes!("../../../data/small_font.png"))?;
    let backgrounds: [&[u8]; 2] = [
        include_bytes!("../../../data/dungeon_progress/background_light.png"),
        include_bytes!("../../../data/dungeon_progress/background_dark.png"),
    ];
    let mut palette = Vec::new();
    let mut characters = Vec::new();
    let mut character_indexes = HashMap::new();
    let mut tilemaps = Vec::new();
    for world in 0..2 {
        let mut page = read_png(backgrounds[world])?;
        draw_title(&mut page, &glyphs, TITLES[world]);
        let dungeons = &patches.dungeon_progress[world];
        let positions = place_dungeons(dungeons, &patches.dungeon_items.hud_slots);
        for (dungeon, &(x, y)) in dungeons.iter().zip(&positions) {
            draw_name(&mut page, &font, &dungeon.name, x, y)
                .with_context(|| format!("name of {}", dungeon.name))?;
        }
        for tile_y in 0..32 {
            for tile_x in 0..32 {
                let mut word = 0;
                if tile_y < HEIGHT / 8 {
                    let mut tile = [0u8; 64];
                    for y in 0..8 {
                        for x in 0..8 {
                            let color = page.get_pixel(tile_x * 8 + x, tile_y * 8 + y);
                            tile[y * 8 + x] = get_palette_index(&mut palette, color);
                        }
                    }
                    word =
                        add_character(&mut characters, &mut character_indexes, &tile) | PALETTE_2;
                }
                tilemaps.extend_from_slice(&word.to_le_bytes());
            }
        }
    }
    ensure!(
        palette.len() <= 15,
        "dungeon progress pages use {} colors, more than 15",
        palette.len()
    );
    let mut palette_bytes = vec![0; 2];
    for &[red, green, blue] in &palette {
        let color = u16::from(red >> 3) | u16::from(green >> 3) << 5 | u16::from(blue >> 3) << 10;
        palette_bytes.extend_from_slice(&color.to_le_bytes());
    }
    palette_bytes.resize(32, 0);

    let symbols = &patches.symbols;
    let mut context = patcher.context("dungeon progress pages");
    context.write(
        symbols.dungeon_progress_characters.to_pc(),
        characters.concat(),
    )?;
    context.write(symbols.dungeon_progress_tilemaps.to_pc(), tilemaps)?;
    context.write(symbols.dungeon_progress_palettes.to_pc(), palette_bytes)
}

/// Return the top-left of each dungeon's box. Boxes fill rows of two, each a name line, then the
/// taller box's content, then a blank line. Content is at least the Big Key's two lines, and
/// otherwise as tall as the Small Key slots, three to a line, or the item locations, five to a
/// line or six if more than 25.
fn place_dungeons(dungeons: &[ProgressDungeon], hud_slots: &[u8]) -> Vec<(usize, usize)> {
    let mut positions = Vec::new();
    let mut y = FIRST_ROW_Y;
    for row in dungeons.chunks(2) {
        let mut lines = 2usize;
        for (dungeon, &x) in row.iter().zip(&COLUMN_X) {
            let start = usize::from(dungeon.row) * 8;
            let mut keys = 0usize;
            for &slot in &hud_slots[start..start + 8] {
                if slot != 0xff {
                    keys += 1;
                }
            }
            let columns = if dungeon.locations.len() > 25 { 6 } else { 5 };
            lines = lines
                .max(keys.div_ceil(3))
                .max(dungeon.locations.len().div_ceil(columns));
            positions.push((x, y));
        }
        y += 8 * (lines + 2);
    }
    positions
}

/// Draw the title's capitals with white bodies and black outlines.
fn draw_title(page: &mut Image, glyphs: &[[u8; 44]], title: &str) {
    for (index, character) in title.chars().enumerate() {
        if character == ' ' {
            continue;
        }
        let glyph = &glyphs[GLYPH_A + usize::from(character as u8 - b'A')];
        for half in 0..2 {
            for row in 0..8 {
                let plane_0 = glyph[22 * half + 2 * row];
                let plane_1 = glyph[22 * half + 2 * row + 1];
                for column in 0..8 {
                    let shift = 7 - column;
                    let color = (plane_0 >> shift) & 1 | ((plane_1 >> shift) & 1) << 1;
                    if color == 0 {
                        continue;
                    }
                    let x = TITLE_X + 8 * index + column;
                    let y = TITLE_Y + 8 * half + row;
                    page.pixels[y * WIDTH + x] = if color == 2 { WHITE } else { BLACK };
                }
            }
        }
    }
}

/// Draw a dungeon name in uppercase, except for "of", with its glyph cells' top-left at x, y.
/// Each glyph advances by its width less one, so that adjacent outlines overlap.
fn draw_name(page: &mut Image, font: &Image, name: &str, x: usize, y: usize) -> Result<()> {
    let mut pen = x;
    for (index, word) in name.split(' ').enumerate() {
        if index > 0 {
            pen += NAME_SPACE;
        }
        let word = if word == "of" {
            word.to_owned()
        } else {
            word.to_uppercase()
        };
        for character in word.chars() {
            // The font's rows hold capitals, lowercase letters, and digits followed by '.
            let (column, row) = match character {
                'A'..='Z' => (character as usize - 'A' as usize, 0),
                'a'..='z' => (character as usize - 'a' as usize, 1),
                '0'..='9' => (character as usize - '0' as usize, 2),
                '\'' => (10, 2),
                _ => bail!("the small font has no {character:?}"),
            };
            let mut width = 0;
            for glyph_y in 0..8 {
                for glyph_x in 0..8 {
                    let color = font.get_pixel(column * 8 + glyph_x, row * 8 + glyph_y);
                    if color == BLACK {
                        continue;
                    }
                    width = width.max(glyph_x + 1);
                    let color = if color == FONT_OUTLINE { BLACK } else { color };
                    page.pixels[(y + glyph_y) * WIDTH + pen + glyph_x] = color;
                }
            }
            pen += width - 1;
        }
    }
    Ok(())
}

/// Return the index of a color in palette 2, adding it if needed. Index 0 is transparent and
/// unused, since the pages are opaque.
fn get_palette_index(palette: &mut Vec<Color>, color: Color) -> u8 {
    let index = match palette.iter().position(|&entry| entry == color) {
        Some(index) => index,
        None => {
            palette.push(color);
            palette.len() - 1
        }
    };
    index as u8 + 1
}

/// Return the tilemap word of a tile of color indexes, without its palette bits: an existing
/// character in any flip, or a new 4bpp character.
fn add_character(
    characters: &mut Vec<[u8; 32]>,
    character_indexes: &mut HashMap<[u8; 64], u16>,
    tile: &[u8; 64],
) -> u16 {
    // Horizontal flip is bit 14 and vertical flip bit 15.
    for flip in 0..4 {
        let mut flipped = [0; 64];
        for y in 0..8 {
            for x in 0..8 {
                let source_x = if flip & 1 != 0 { 7 - x } else { x };
                let source_y = if flip & 2 != 0 { 7 - y } else { y };
                flipped[y * 8 + x] = tile[source_y * 8 + source_x];
            }
        }
        if let Some(&index) = character_indexes.get(&flipped) {
            return index | flip << 14;
        }
    }
    let index = characters.len() as u16;
    let mut character = [0; 32];
    for y in 0..8 {
        for x in 0..8 {
            let color = tile[y * 8 + x];
            let bit = 0x80 >> x;
            for plane in 0..4 {
                if color & (1 << plane) != 0 {
                    character[(plane / 2) * 16 + 2 * y + plane % 2] |= bit;
                }
            }
        }
    }
    characters.push(character);
    character_indexes.insert(*tile, index);
    index
}

/// Decode a PNG into RGB pixels, ignoring any alpha channel.
fn read_png(bytes: &[u8]) -> Result<Image> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info()?;
    let mut buffer = vec![0; reader.output_buffer_size().context("PNG too large")?];
    let info = reader.next_frame(&mut buffer)?;
    let channels = info.color_type.samples();
    let mut pixels = Vec::new();
    for pixel in buffer[..info.buffer_size()].chunks(channels) {
        pixels.push([pixel[0], pixel[1], pixel[2]]);
    }
    Ok(Image {
        width: info.width as usize,
        pixels,
    })
}
