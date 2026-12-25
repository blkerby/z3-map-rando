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

pub struct CompiledWorldMap {
    pub(crate) graphics: Vec<u8>,
    pub(crate) maps: Vec<EncodedMap>,
    pub(crate) towers: TowerSprites,
}

/// The tops of the Tower of Hera and Ganon's Tower, drawn over the clouds that cover them.
pub(crate) struct TowerSprites {
    /// Both towers' top row of characters, then their bottom row.
    pub characters: Vec<u8>,
    pub palette: Vec<u8>,
    /// Their left and top edges in map pixels, the same in both worlds.
    pub position: [u16; 2],
    /// The offset of their row of screens in the Light World's `!UncoveredRows`, in
    /// `overworld_world_map.asm`.
    pub row: u16,
    /// The bits of the two screens they span in that row.
    pub screens: u16,
    /// The offset of the two tiles of their bases in either world's tilemap.
    pub base: u16,
}

pub(crate) struct EncodedMap {
    pub tilemap: Vec<u8>,
    /// The tilemap with every screen covered by clouds.
    pub cloud_tilemap: Vec<u8>,
    /// The words of a covered 2x2-tile cell for each mask of its uncovered neighbors and whether
    /// it is narrow (see `get_cloud_edge`), with zero keeping the cloud.
    pub cloud_edges: Vec<u8>,
    pub palette: Vec<u8>,
}

/// Each world's palette for clouds. The tiles used from it have the same IDs in both worlds.
const CLOUD_PALETTES: [PaletteId; 2] = [111, 118];

/// Each world's tower top in its cloud palette: top left, top right, bottom left, bottom right.
const TOWER_TILES: [usize; 4] = [66, 67, 68, 69];
/// The towers' logical area, and the offset of the tower top in its map artwork.
const TOWER_AREA: u8 = 0x03;
const TOWER_OFFSET: [u16; 2] = [40, 0];

/// Assigns the characters shared by both worlds and the palettes of one world.
struct MapEncoder<'a> {
    palettes: &'a BTreeMap<PaletteId, Palette>,
    name: &'a str,
    tiles: &'a mut BTreeMap<Pixels, u16>,
    palette_ids: BTreeMap<PaletteId, usize>,
    colors: Vec<u8>,
}

/// The Mode 7 map that the intro zooms into, with vanilla room positions.
pub(crate) struct IntroMap {
    pub graphics: Vec<u8>,
    pub tilemap: Vec<u8>,
    pub palette: Vec<u8>,
}

impl CompiledWorldMap {
    /// Encode each compiled map (Light World, then Dark World) as a PNG, cropping `margin`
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
                    let cell = y / 8 * 64 + x / 8;
                    let word =
                        u16::from_le_bytes([map.tilemap[cell * 2], map.tilemap[cell * 2 + 1]]);
                    let dx = if word & 0x4000 != 0 { 7 - x % 8 } else { x % 8 };
                    let dy = if word & 0x8000 != 0 { 7 - y % 8 } else { y % 8 };
                    let row = usize::from(word & 0x3ff) * 32 + dy * 2;
                    let mut pixel = 0;
                    for (bit, offset) in [0, 1, 16, 17].into_iter().enumerate() {
                        pixel |= ((self.graphics[row + offset] >> (7 - dx)) & 1) << bit;
                    }
                    if pixel != 0 {
                        pixel |= ((word >> 6) & 0x70) as u8;
                    }
                    pixels.push(pixel);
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
    world_count: usize,
) -> Result<CompiledWorldMap> {
    let towers = build_tower_sprites(palettes, layout)?;
    let base = usize::from(towers.base);
    let mut maps = Vec::new();
    let mut tiles = BTreeMap::from([([[0; 8]; 8], 0u16)]);
    for world in 0..world_count {
        let mut encoder = MapEncoder {
            palettes,
            name: ["Light World", "Dark World"][world],
            tiles: &mut tiles,
            palette_ids: BTreeMap::new(),
            colors: vec![0; 256],
        };
        let placements = place_map_tiles(areas, catalog, world, Some(layout))?;
        let mut tilemap = encoder.encode_tilemap(&placements)?;
        // The tower's base has BG priority, to cover the lower half of the tower top's sprite.
        tilemap[base + 1] |= 0x20;
        tilemap[base + 3] |= 0x20;
        let cloud_tilemap = encoder.encode_tilemap(&place_cloud_cover(catalog, world))?;
        let cloud_edges = encoder.encode_cloud_edges(world)?;
        eprintln!(
            "{} map: {}/1024 shared Mode 1 tiles used so far (including blank), {}/8 palettes",
            encoder.name,
            encoder.tiles.len(),
            encoder.palette_ids.len()
        );
        maps.push(EncodedMap {
            tilemap,
            cloud_tilemap,
            cloud_edges,
            palette: encoder.colors,
        });
    }
    // Both tilemaps stay resident so switching only changes BG1SC and the palette.
    let mut graphics = vec![0; 0x8000];
    for (pixels, id) in tiles {
        let offset = usize::from(id) * 32;
        graphics[offset..offset + 32].copy_from_slice(&encode_4bpp_tile(&pixels, false));
    }
    Ok(CompiledWorldMap {
        graphics,
        maps,
        towers,
    })
}

fn build_tower_sprites(
    palettes: &BTreeMap<PaletteId, Palette>,
    layout: &WorldLayout,
) -> Result<TowerSprites> {
    // Both towers share one OBJ palette, whose last 3 colors are the portal markers'.
    let mut color_ids = BTreeMap::new();
    let mut palette = vec![0; 32];
    let mut characters = Vec::new();
    for row in TOWER_TILES.chunks(2) {
        for id in CLOUD_PALETTES {
            let source = &palettes[&id];
            for &tile in row {
                let mut pixels = source.tiles[tile].pixels;
                for pixel in pixels.iter_mut().flatten() {
                    if *pixel == 0 {
                        continue;
                    }
                    let color = encode_bgr555(source.colors[usize::from(*pixel)]);
                    let next_id = color_ids.len() + 1;
                    let color_id = *color_ids.entry(color).or_insert(next_id);
                    ensure!(color_id < 13, "tower tops need more than 12 colors");
                    palette[color_id * 2..color_id * 2 + 2].copy_from_slice(&color.to_le_bytes());
                    *pixel = color_id as u8;
                }
                characters.extend_from_slice(&encode_4bpp_tile(&pixels, false));
            }
        }
    }
    let room = layout
        .rooms
        .iter()
        .find(|room| room.vanilla_map_id == TOWER_AREA)
        .unwrap();
    let x = u16::from(room.position % 8) * 32 + TOWER_OFFSET[0];
    let y = u16::from(room.position / 8) * 32 + TOWER_OFFSET[1];
    let position = [128 + x, 128 + y];
    Ok(TowerSprites {
        characters,
        palette,
        position,
        // Rows are words after a border row, and screens are 16x16 map pixels.
        row: (y / 16 + 1) * 2,
        screens: 0b11 << (x / 16),
        // The base is the row of tiles below the top.
        base: ((position[1] / 8 + 1) * 64 + position[0] / 8) * 2,
    })
}

/// Lay out a world's clouds and areas on the 64x64 map grid. Areas use their map tiles at their
/// layout positions, or without a layout, their intro map tiles at their vanilla positions.
fn place_map_tiles(
    areas: &[ThemeArea],
    catalog: &RetilingCatalog,
    world: usize,
    layout: Option<&WorldLayout>,
) -> Result<Vec<Option<Placement>>> {
    let mut placements = vec![None; 4096];
    place_cloud_layer(catalog, world, "Main", &mut placements);
    for area in areas {
        if area.id / 0x40 != world {
            continue;
        }
        let logical = area.id as u8 & 0x3f;
        let (anchor, tiles) = if let Some(layout) = layout {
            let room = layout
                .rooms
                .iter()
                .find(|room| room.vanilla_map_id == logical)
                .unwrap();
            (room.position, &area.map_tiles)
        } else {
            (logical, &area.intro_map_tiles)
        };
        let origin_x = 16 + usize::from(anchor % 8) * 4;
        let origin_y = 16 + usize::from(anchor / 8) * 4;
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
    Ok(placements)
}

/// Lay out a layer of a world's cloud area over the 64x64 map grid.
fn place_cloud_layer(
    catalog: &RetilingCatalog,
    world: usize,
    name: &str,
    placements: &mut [Option<Placement>],
) {
    let clouds = &catalog.areas[WORLD_MAP_CLOUDS[world]].themes["base"];
    for layer in &clouds.layers {
        if layer.background != Background::Bg2 || layer.name != name {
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
}

/// Lay out a world's map with every screen covered. The Light World's clouds, in the world's own
/// palette, cover both worlds.
fn place_cloud_cover(catalog: &RetilingCatalog, world: usize) -> Vec<Option<Placement>> {
    let mut placements = vec![None; 4096];
    place_cloud_layer(catalog, world, "Main", &mut placements);
    let mut cover = vec![None; 4096];
    place_cloud_layer(catalog, 0, "Full Cloud Cover", &mut cover);
    for (placement, cloud) in placements.iter_mut().zip(cover) {
        if let Some(cloud) = cloud {
            *placement = Some(Placement {
                palette: CLOUD_PALETTES[world],
                ..cloud
            });
        }
    }
    placements
}

/// Choose the tile at (`x`, `y`) of a covered 2x2-tile cell, or none to keep the cloud. `mask`
/// holds its uncovered neighbors from bit 0, in the order of `overworld_world_map.asm`, then
/// whether it is one of exactly two covered cells between uncovered ones in its row.
///
/// The edges follow the "one room visible" example layer: ground shows between the clouds at every
/// other tile corner along an uncovered cell, with a row of cliff above it. The map never leaves a
/// covered cell directly between two uncovered ones, whose edges would not fit.
fn get_cloud_edge(world: usize, mask: usize, x: usize, y: usize) -> Option<Placement> {
    let [nw, n, ne, w, e, sw, s, se, narrow] = std::array::from_fn(|bit| mask & (1 << bit) != 0);
    let cloud = |tile| {
        Some(Placement {
            palette: CLOUD_PALETTES[world],
            tile,
            flip: 0,
        })
    };
    // The clouds round an inside corner below an uncovered cell, whether the cells beside it are
    // uncovered from this row or from the next, where a cliff begins.
    let corner_w = n && (w || sw);
    let corner_e = n && (e || se);
    match (x, y) {
        (0, 1) if s => cloud(24),
        (1, 1) if s => cloud(25),
        // Inside corners. The top edge between two of them in a narrow pair of cells is two whole
        // puffs. Otherwise, a smaller puff joins the corner to the straight edge.
        (0, 0) if corner_w => cloud(16),
        (1, 0) if corner_e => cloud(17),
        (1, 0) if narrow && w && n && ne => cloud(17),
        (0, 0) if narrow && e && n && nw => cloud(16),
        (1, 0) if corner_w => cloud(70),
        (0, 0) if corner_e => cloud(70),
        (0, 1) if corner_w => cloud(72),
        (1, 1) if corner_e => cloud(71),
        // Straight edges and outside corners.
        (0, 0) if n => cloud(17),
        (1, 0) if n => cloud(16),
        (0, 0) if s || w || sw => cloud(18),
        (1, 0) if s || e || se => cloud(65),
        (0, 0) if nw => cloud(10),
        (1, 0) if ne => cloud(12),
        (0, 1) if w || sw => cloud(20),
        (1, 1) if e || se => cloud(21),
        // A narrow pair of cells has plain cloud inside its edges.
        (1, 1) if narrow && n => cloud(14),
        _ if narrow => cloud(10),
        _ => None,
    }
}

impl MapEncoder<'_> {
    fn encode_word(&mut self, placement: &Placement) -> Result<u16> {
        let palette = &self.palettes[&placement.palette];
        let palette_id = if let Some(&id) = self.palette_ids.get(&placement.palette) {
            id
        } else {
            let id = self.palette_ids.len();
            ensure!(
                id < 8,
                "{} map needs more than eight Mode 1 palettes",
                self.name
            );
            self.palette_ids.insert(placement.palette, id);
            for (i, &color) in palette.colors.iter().enumerate().skip(1) {
                let offset = id * 32 + i * 2;
                self.colors[offset..offset + 2]
                    .copy_from_slice(&encode_bgr555(color).to_le_bytes());
            }
            id
        };
        let pixels = &palette.tiles[placement.tile].pixels;
        let tile = if let Some(&id) = self.tiles.get(pixels) {
            id
        } else {
            let id = self.tiles.len();
            ensure!(
                id < 1024,
                "World maps need more than 1024 shared Mode 1 characters"
            );
            self.tiles.insert(*pixels, id as u16);
            id as u16
        };
        Ok(tile | ((palette_id as u16) << 10) | (u16::from(placement.flip) << 14))
    }

    /// Encode a 64x64 tilemap in row order: both 32-tile halves of a streamed row are contiguous.
    fn encode_tilemap(&mut self, placements: &[Option<Placement>]) -> Result<Vec<u8>> {
        let mut tilemap = Vec::new();
        for placement in placements {
            let word = match placement {
                Some(placement) => self.encode_word(placement)?,
                None => 0,
            };
            tilemap.extend_from_slice(&word.to_le_bytes());
        }
        Ok(tilemap)
    }

    fn encode_cloud_edges(&mut self, world: usize) -> Result<Vec<u8>> {
        let mut edges = Vec::new();
        for mask in 0..512 {
            for y in 0..2 {
                for x in 0..2 {
                    let word = match get_cloud_edge(world, mask, x, y) {
                        Some(placement) => self.encode_word(&placement)?,
                        None => 0,
                    };
                    edges.extend_from_slice(&word.to_le_bytes());
                }
            }
        }
        Ok(edges)
    }
}

pub(super) fn build_intro_map(
    areas: &[ThemeArea],
    palettes: &BTreeMap<PaletteId, Palette>,
    catalog: &RetilingCatalog,
) -> Result<IntroMap> {
    let placements = place_map_tiles(areas, catalog, 0, None)?;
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
                                "intro map needs more than 128 background colors"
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
                    "intro map needs more than 256 Mode 7 characters"
                );
                let id = next_id as u8;
                tile_ids.insert(tile, id);
                characters[next_id * 64..next_id * 64 + 64].copy_from_slice(&tile);
                next_id += 1;
                id
            };
            // The Mode 7 uploader reads four 32x32 quadrants.
            tilemap[(y / 32 * 2 + x / 32) * 1024 + y % 32 * 32 + x % 32] = id;
        }
    }
    eprintln!(
        "Intro map: {}/256 Mode 7 tiles used (including reserved blank tile)",
        tile_ids.len(),
    );
    Ok(IntroMap {
        graphics: characters,
        tilemap,
        palette: colors,
    })
}
