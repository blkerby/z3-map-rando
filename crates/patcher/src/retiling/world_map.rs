use super::{
    areas::select_areas,
    graphics::{Palette, Pixels, resolve_palettes},
};
use crate::{
    graphics::{TileGraphicResolver, encode_4bpp_tile, encode_bgr555},
    import::Importer,
};
use anyhow::{Context, Result, ensure};
use retiling_catalog::{
    Background, PaletteId, RetilingCatalog,
    resolved::{Placement, ThemeArea},
};
use seed_data::WorldLayout;
use std::collections::BTreeMap;

pub(super) const WORLD_MAP_CLOUDS: [&str; 2] = ["Light World Clouds", "Dark World Clouds"];

// The intro always uses Mode 7 for the castle zoom.
pub(crate) const USE_MODE1_MAP: bool = true;

pub struct CompiledWorldMap {
    pub(crate) mode1_graphics: Vec<u8>,
    pub(crate) maps: Vec<EncodedMap>,
}

pub(crate) struct EncodedMap {
    pub mode7_graphics: Option<Vec<u8>>,
    pub tilemap: Vec<u8>,
    pub palette: Vec<u8>,
}

// The Mode 7 uploader reads four 32x32 quadrants.
fn get_mode7_cell(x: usize, y: usize) -> usize {
    (y / 32 * 2 + x / 32) * 1024 + y % 32 * 32 + x % 32
}

impl CompiledWorldMap {
    /// Encode each compiled map (Light World, Dark World, intro) as a PNG, cropping `margin`
    /// pixels from each edge of the 512x512 map.
    pub fn encode_pngs(&self, margin: usize) -> Result<Vec<Vec<u8>>> {
        let size = 512 - 2 * margin;
        let mut pngs = Vec::new();
        for map in &self.maps {
            let mut palette = Vec::new();
            for bytes in map.palette.as_chunks::<2>().0 {
                let color = u16::from_le_bytes([bytes[0], bytes[1]]);
                for shift in [0, 5, 10] {
                    let component = ((color >> shift) & 31) as u8;
                    palette.push((component << 3) | (component >> 2));
                }
            }
            let mut pixels = Vec::new();
            for y in margin..margin + size {
                for x in margin..margin + size {
                    if let Some(graphics) = &map.mode7_graphics {
                        let cell = get_mode7_cell(x / 8, y / 8);
                        let tile = usize::from(map.tilemap[cell]);
                        pixels.push(graphics[tile * 64 + y % 8 * 8 + x % 8]);
                    } else {
                        let cell = y / 8 * 64 + x / 8;
                        let word =
                            u16::from_le_bytes([map.tilemap[cell * 2], map.tilemap[cell * 2 + 1]]);
                        let dx = if word & 0x4000 != 0 { 7 - x % 8 } else { x % 8 };
                        let dy = if word & 0x8000 != 0 { 7 - y % 8 } else { y % 8 };
                        let row = usize::from(word & 0x3ff) * 32 + dy * 2;
                        let mut pixel = 0;
                        for (bit, offset) in [0, 1, 16, 17].into_iter().enumerate() {
                            pixel |= ((self.mode1_graphics[row + offset] >> (7 - dx)) & 1) << bit;
                        }
                        if pixel != 0 {
                            pixel |= ((word >> 6) & 0x70) as u8;
                        }
                        pixels.push(pixel);
                    }
                }
            }
            let mut output = Vec::new();
            let mut encoder = png::Encoder::new(&mut output, size as u32, size as u32);
            encoder.set_color(png::ColorType::Indexed);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_palette(palette);
            let mut writer = encoder.write_header()?;
            writer.write_image_data(&pixels)?;
            writer.finish()?;
            pngs.push(output);
        }
        Ok(pngs)
    }
}

/// Compile just the gameplay maps, without allocating gameplay graphics or patching a ROM.
pub fn compile_world_map(
    catalog: &RetilingCatalog,
    importer: &Importer,
    layout: &WorldLayout,
    both_worlds: bool,
) -> Result<CompiledWorldMap> {
    let mut graphics = TileGraphicResolver::create(importer);
    let palettes = resolve_palettes(catalog, &mut graphics)?;
    let selected;
    let areas = if let Some(resolved) = &catalog.resolved {
        &resolved.selected.areas
    } else {
        selected = select_areas(catalog, layout)?;
        &selected.areas
    };
    build_world_map(
        areas,
        &palettes,
        layout,
        catalog,
        if both_worlds { 2 } else { 1 },
    )
}

pub(super) fn build_world_map(
    areas: &[ThemeArea],
    palettes: &BTreeMap<PaletteId, Palette>,
    layout: &WorldLayout,
    catalog: &RetilingCatalog,
    map_count: usize,
) -> Result<CompiledWorldMap> {
    let mut maps = Vec::new();
    let mut tiles = BTreeMap::from([([[0; 8]; 8], 0u16)]);
    for map in 0..map_count {
        let intro = map == 2;
        let world = if intro { 0 } else { map };
        let name = WORLD_MAP_CLOUDS[world];
        let mut placements = vec![None; 4096];
        let clouds = &catalog.areas[name].themes["base"];
        for layer in &clouds.layers {
            if layer.background != Background::Bg2 || layer.name != "Main" {
                continue;
            }
            for placement in &layer.grid.tiles {
                placements[usize::from(placement.y) * 64 + usize::from(placement.x)] =
                    Some(Placement {
                        palette: placement.palette,
                        tile: usize::from(placement.tile),
                        flip: placement.flip as u8,
                    });
            }
        }
        for area in areas {
            if area.id / 0x40 != world {
                continue;
            }
            let logical = area.id as u8 & 0x3f;
            let anchor = if intro {
                logical
            } else {
                layout
                    .rooms
                    .iter()
                    .find(|room| room.vanilla_map_id == logical)
                    .unwrap()
                    .position
            };
            let origin_x = 16 + usize::from(anchor % 8) * 4;
            let origin_y = 16 + usize::from(anchor / 8) * 4;
            let tiles = if intro {
                &area.intro_map_tiles
            } else {
                &area.map_tiles
            };
            let width = area.width / 16;
            for (index, placement) in tiles.iter().enumerate() {
                let placement = placement.with_context(|| {
                    format!(
                        "area ${:02X} has no authored map tile at ({}, {}); update the retiling source",
                        area.id,
                        index % width,
                        index / width
                    )
                })?;
                placements[(origin_y + index / width) * 64 + origin_x + index % width] =
                    Some(placement);
            }
        }
        let name = ["Light World", "Dark World", "Intro"][map];
        maps.push(if USE_MODE1_MAP && !intro {
            encode_mode1_map(&placements, palettes, name, &mut tiles)?
        } else {
            encode_mode7_map(&placements, palettes, world, name)?
        });
    }
    // Both tilemaps stay resident so switching only changes BG1SC and the palette.
    let mut mode1_graphics = Vec::new();
    if USE_MODE1_MAP {
        mode1_graphics.resize(0x8000, 0);
        for (pixels, id) in tiles {
            let offset = usize::from(id) * 32;
            mode1_graphics[offset..offset + 32].copy_from_slice(&encode_4bpp_tile(&pixels, false));
        }
    }
    Ok(CompiledWorldMap {
        maps,
        mode1_graphics,
    })
}

fn encode_mode1_map(
    placements: &[Option<Placement>],
    palettes: &BTreeMap<PaletteId, Palette>,
    name: &str,
    tiles: &mut BTreeMap<Pixels, u16>,
) -> Result<EncodedMap> {
    let mut palette_ids = BTreeMap::new();
    let mut colors = vec![0; 256];
    let mut tilemap = vec![0; 0x2000];
    for (index, placement) in placements.iter().enumerate() {
        let Some(placement) = placement else { continue };
        let palette = &palettes[&placement.palette];
        let palette_id = if let Some(&id) = palette_ids.get(&placement.palette) {
            id
        } else {
            let id = palette_ids.len();
            ensure!(id < 8, "{name} map needs more than eight Mode 1 palettes");
            palette_ids.insert(placement.palette, id);
            for (i, &color) in palette.colors.iter().enumerate().skip(1) {
                let offset = id * 32 + i * 2;
                colors[offset..offset + 2].copy_from_slice(&encode_bgr555(color).to_le_bytes());
            }
            id
        };
        let pixels = &palette.tiles[placement.tile].pixels;
        let tile = if let Some(&id) = tiles.get(pixels) {
            id
        } else {
            let id = tiles.len();
            ensure!(
                id < 1024,
                "World maps need more than 1024 shared Mode 1 characters"
            );
            tiles.insert(*pixels, id as u16);
            id as u16
        };
        let word = tile | ((palette_id as u16) << 10) | (u16::from(placement.flip) << 14);
        // Both 32-tile halves of a streamed row are contiguous in ROM.
        let offset = 2 * index;
        tilemap[offset..offset + 2].copy_from_slice(&word.to_le_bytes());
    }
    eprintln!(
        "{name} map: {}/1024 shared Mode 1 tiles used so far (including blank), {}/8 palettes",
        tiles.len(),
        palette_ids.len()
    );
    Ok(EncodedMap {
        mode7_graphics: None,
        tilemap,
        palette: colors,
    })
}

fn encode_mode7_map(
    placements: &[Option<Placement>],
    palettes: &BTreeMap<PaletteId, Palette>,
    world: usize,
    name: &str,
) -> Result<EncodedMap> {
    let mut color_ids = BTreeMap::from([(0, 0u8)]);
    let mut colors = vec![0; 256];
    let mut characters = vec![0; 0x4000];
    let mut tilemap = vec![0; 4096];
    // The engine uses character $EF to fill beyond the map; keep it blank.
    let mut tile_ids = BTreeMap::from([([0; 64], 0xefu8)]);
    let mut next_id = 0usize;
    for y in 0..64 {
        for x in 0..64 {
            let mut tile = [0; 64];
            if let Some(placement) = placements[y * 64 + x] {
                let palette = &palettes[&placement.palette];
                let source = &palette.tiles[placement.tile];
                for dy in 0..8 {
                    for dx in 0..8 {
                        let tx = if placement.flip & 1 != 0 { 7 - dx } else { dx };
                        let ty = if placement.flip & 2 != 0 { 7 - dy } else { dy };
                        let color =
                            encode_bgr555(palette.colors[usize::from(source.pixels[ty][tx])]);
                        let index = if let Some(&index) = color_ids.get(&color) {
                            index
                        } else {
                            ensure!(
                                color_ids.len() < 128,
                                "world {world} map needs more than 128 background colors"
                            );
                            let index = color_ids.len() as u8;
                            color_ids.insert(color, index);
                            colors[usize::from(index) * 2..usize::from(index) * 2 + 2]
                                .copy_from_slice(&color.to_le_bytes());
                            index
                        };
                        tile[dy * 8 + dx] = index;
                    }
                }
            }
            let id = if let Some(&id) = tile_ids.get(&tile) {
                id
            } else {
                if next_id == 0xef {
                    next_id += 1;
                }
                ensure!(
                    next_id < 256,
                    "world {world} map needs more than 256 Mode 7 characters"
                );
                let id = next_id as u8;
                tile_ids.insert(tile, id);
                characters[next_id * 64..next_id * 64 + 64].copy_from_slice(&tile);
                next_id += 1;
                id
            };
            tilemap[get_mode7_cell(x, y)] = id;
        }
    }
    eprintln!(
        "{} map: {}/256 Mode 7 tiles used (including reserved blank tile)",
        name,
        tile_ids.len(),
    );
    Ok(EncodedMap {
        mode7_graphics: Some(characters),
        tilemap,
        palette: colors,
    })
}
