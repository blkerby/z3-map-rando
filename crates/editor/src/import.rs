use anyhow::{Context, Result, bail, ensure};
use hashbrown::{HashMap, hash_map::Entry};
use itertools::Itertools;
use log::{info, warn};
use std::path::Path;

use crate::{
    persist::{load_area, load_project, save_area_json, save_area_png, save_json, save_project},
    state::{
        AnimatedTileGroup, Area, AreaId, AreaName, Background, BackgroundLayering, ColorRGB,
        DynamicTileGrid, DynamicTileGroup, DynamicTileType, DynamicTileVariant, DynamicTiles,
        EditorState, Flip, Layer, Palette, PaletteId, Tile, TileIdx, TilePixels, TilePlacement,
        World, get_cloud_world,
    },
    update::update_palette_order,
};
use common_types::SnesAddr;
use patcher::import::Importer as VanillaImporter;
use retiling_catalog::{CutsceneAction, CutsceneEvent};
use retiling_compiler::source;

mod world_map;

const ANIMATED_TILE_START: u16 = 0x1C0;
const ANIMATED_TILE_COUNT: u16 = 32;

fn animated_tile_slot(gfx_char: u16) -> Option<u16> {
    gfx_char
        .checked_sub(ANIMATED_TILE_START)
        .filter(|&slot| slot < ANIMATED_TILE_COUNT)
}

fn add_vanilla_animated_tile_groups(palette: &mut Palette) -> TileIdx {
    palette
        .tiles
        .resize(palette.tiles.len().div_ceil(16) * 16, Tile::default());
    let base_tile = palette.tiles.len() as TileIdx;
    palette.tiles.resize(
        palette.tiles.len() + ANIMATED_TILE_COUNT as usize,
        Tile::default(),
    );

    for row in 0..2 {
        palette.animated_tile_groups.push(AnimatedTileGroup {
            base_tile: base_tile + row as TileIdx * 16,
            frames: vec![[TilePixels::default(); 16]; 2],
            frame_hold: 9,
            phase_offset: 0,
        });
    }

    base_tile
}

fn set_vanilla_animated_tile(
    palette: &mut Palette,
    tiles8: &[TilePixels],
    tile_types: &[u8],
    base_sheet: u16,
    base_tile: TileIdx,
    slot: u16,
    priority: bool,
) {
    let slot = slot as usize;
    palette.tiles[base_tile as usize + slot] = Tile {
        priority,
        collision: tile_types[ANIMATED_TILE_START as usize + slot],
        pixels: tiles8[base_sheet as usize * 64 + slot],
        ..Tile::default()
    };

    let group_base = base_tile + (slot / 16 * 16) as TileIdx;
    let group = palette
        .animated_tile_groups
        .iter_mut()
        .find(|group| group.base_tile == group_base)
        .unwrap();
    let column = slot % 16;
    let frame_start = (base_sheet - 1) as usize * 64 + slot;
    group.frames[0][column] = tiles8[frame_start];
    group.frames[1][column] = tiles8[frame_start + 32];
}

fn convert_flip(flip: patcher::import::Flip) -> Flip {
    match flip {
        patcher::import::Flip::None => Flip::None,
        patcher::import::Flip::Horizontal => Flip::Horizontal,
        patcher::import::Flip::Vertical => Flip::Vertical,
        patcher::import::Flip::Both => Flip::Both,
    }
}

fn strip_tile(mut tile: Tile) -> Tile {
    // These fields vary as matching tiles are reused while importing.
    tile.id = None;
    tile.h_flippable = false;
    tile.v_flippable = false;
    tile
}

type CutsceneWrite = (u16, u16, u16); // WRAM offset, first Map16 ID, count

const LUMBERJACK_WRITES: &[(u16, &[u16])] = &[
    (0x0E2C, &[0x0816, 0x0818, 0x081A, 0x081C, 0x0896, 0x089C]),
    (0x0E2D, &[0x0898]),
    (0x0E2E, &[0x089A]),
    (0x0E2F, &[0x0916]),
    (0x0E30, &[0x0918]),
    (0x0E31, &[0x091A]),
    (0x0E32, &[0x091C]),
    (0x0E33, &[0x0996]),
    (0x0E34, &[0x0998]),
    (0x0E35, &[0x099A]),
    (0x0E36, &[0x099C]),
    (0x0E37, &[0x0A18]),
    (0x0E38, &[0x0A1A]),
];

const BIRD_STATUE_WRITES: &[(u16, &[u16])] = &[
    (0x0E1B, &[0x0C3E, 0x0C42]),
    (0x0E1C, &[0x0C40]),
    (0x0E1D, &[0x0CBE]),
    (0x0E1E, &[0x0CC0]),
    (0x0E1F, &[0x0CC2]),
];

const TURTLE_ROCK_PORTAL_WRITES: &[(u16, &[u16])] = &[(0x0212, &[0x0720])];

const THIEVES_TOWN_WRITES: &[(u16, &[u16])] = &[
    (0x0E15, &[0x0D3E]),
    (0x0E16, &[0x0D40]),
    (0x0E17, &[0x0DBE]),
    (0x0E18, &[0x0DC0]),
    (0x0E19, &[0x0E3E]),
    (0x0E1A, &[0x0E40]),
];

const PURPLE_CHEST_RUINS_WRITES: &[(u16, &[u16])] = &[
    (0x0912, &[0x0D20]),
    (0x0913, &[0x0D22]),
    (0x0914, &[0x0DA0]),
    (0x0915, &[0x0DA2]),
];

const PYRAMID_HOLE_WRITES: &[(u16, &[u16])] = &[
    (0x0E39, &[0x03BC]),
    (0x0E3A, &[0x03BE]),
    (0x0E3B, &[0x03C0]),
    (0x0E3C, &[0x043C]),
    (0x0E3D, &[0x043E]),
    (0x0E3E, &[0x0440]),
    (0x0E3F, &[0x04BC]),
    (0x0E40, &[0x04BE]),
    (0x0E41, &[0x04C0]),
];

const DRAINED_DAM_WRITES: &[(u16, &[u16])] = &[
    (0x0DD9, &[0x03AC, 0x0424, 0x04A0, 0x051E, 0x061C, 0x0734]),
    (0x0DDA, &[0x03AE, 0x04A2]),
    (0x0DDB, &[0x03B0, 0x0438, 0x04BA, 0x05AA, 0x073A]),
    (0x0DDC, &[0x0426, 0x0428, 0x042A, 0x0432, 0x0434, 0x0436]),
    (0x0DDD, &[0x042C, 0x04A4, 0x0520, 0x061E]),
    (
        0x0DDE,
        &[
            0x042E, 0x04A6, 0x04A8, 0x04B0, 0x04B6, 0x0522, 0x0524, 0x0526, 0x0538, 0x05A0, 0x05A2,
            0x05A4, 0x05A6, 0x0620, 0x0622, 0x069E, 0x06A0, 0x071E, 0x0720, 0x0826, 0x08A6, 0x08A8,
            0x0926,
        ],
    ),
    (0x0DDF, &[0x0430, 0x04B8, 0x05A8, 0x062A]),
    (0x0DE0, &[0x04AA, 0x04B2, 0x0528, 0x05B8, 0x08AA, 0x0928]),
    (0x0DE1, &[0x04AC, 0x0530, 0x079E, 0x07A0, 0x09A6, 0x09B8]),
    (0x0DE2, &[0x04AE, 0x04B4, 0x0536, 0x07A2, 0x0824]),
    (0x0DE3, &[0x052E, 0x0534, 0x079C, 0x0822, 0x0934, 0x09B6]),
    (0x0DE4, &[0x053A, 0x0638, 0x06B8, 0x093A]),
    (
        0x0DE5,
        &[
            0x059E, 0x05B6, 0x0636, 0x069C, 0x06B6, 0x071C, 0x08A4, 0x0924,
        ],
    ),
    (0x0DE6, &[0x0624, 0x06A2]),
    (0x0DE7, &[0x0626]),
    (0x0DE8, &[0x0628]),
    (0x0DE9, &[0x06A4, 0x07B6]),
    (
        0x0DEA,
        &[0x06A6, 0x0726, 0x0728, 0x072A, 0x07AA, 0x0836, 0x0838],
    ),
    (0x0DEB, &[0x06A8, 0x07B8]),
    (0x0DEC, &[0x06AA]),
    (0x0DED, &[0x0722, 0x07A4, 0x0828]),
    (0x0DEE, &[0x0724]),
    (0x0DEF, &[0x07A6]),
    (0x0DF0, &[0x07A8, 0x08B6]),
    (0x0DF1, &[0x07B4]),
    (0x0DF2, &[0x07BA]),
    (0x0DF3, &[0x082A]),
    (0x0DF4, &[0x0834]),
    (0x0DF5, &[0x083A]),
    (0x0DF6, &[0x08B4]),
    (0x0DF7, &[0x08B8]),
    (0x0DF8, &[0x08BA]),
    (0x0DF9, &[0x0936]),
    (0x0DFA, &[0x0938]),
    (0x0DFB, &[0x052A, 0x0532, 0x092A]),
    (0x0DFC, &[0x05BA, 0x09A8, 0x09BA]),
    (0x0DFD, &[0x09A4]),
    (0x0DFE, &[0x0736]),
    (0x0DFF, &[0x0738]),
];

pub struct Importer<'a> {
    state: &'a mut EditorState,
    vanilla: VanillaImporter,
    theme: String,
    area_name_by_map_id: HashMap<u8, AreaName>,
    hud_palette_ids: Vec<[PaletteId; 2]>,
    main_palette_ids: Vec<[PaletteId; 5]>,
    aux_palette_ids: Vec<[PaletteId; 3]>,
    animated_palette_ids: Vec<PaletteId>,
    pal_bg_color: HashMap<PaletteId, ColorRGB>,
}

impl<'a> Importer<'a> {
    pub fn import(state: &'a mut EditorState, path: &Path) -> Result<()> {
        info!("Importing from ROM at {}", path.display());
        let mut importer = Self::new(state, path)?;
        importer.import_all()?;
        Ok(())
    }

    fn new(state: &'a mut EditorState, path: &Path) -> Result<Self> {
        let mut vanilla = VanillaImporter::new(std::fs::read(path)?)?;
        vanilla.import_all()?;
        let theme = state.main_area().theme.clone();
        Ok(Self {
            state,
            vanilla,
            theme,
            area_name_by_map_id: HashMap::new(),
            hud_palette_ids: vec![],
            main_palette_ids: vec![],
            aux_palette_ids: vec![],
            animated_palette_ids: vec![],
            pal_bg_color: HashMap::new(),
        })
    }

    fn import_all(&mut self) -> Result<()> {
        let world_maps = world_map::import_world_maps(&self.vanilla, self.state, &self.theme)?;
        let starting_palette_id = self.state.palettes.iter().map(|x| x.id).max().unwrap() + 1;
        self.load_area_names()?;
        self.import_all_palettes(starting_palette_id)?;
        self.load_areas(&world_maps)?;
        self.load_dynamic_tiles()?;
        self.ensure_palette_full_rows()?;
        self.assign_bg_colors()?;
        save_project(self.state)?;
        load_project(self.state)?;
        for area_name in &self.state.area_names.clone() {
            if get_cloud_world(area_name).is_some() {
                continue;
            }
            let area_id = AreaId {
                theme: self.theme.clone(),
                area: area_name.clone(),
            };
            self.state.load_area(&area_id)?;
            save_area_png(self.state, &area_id)?;
            self.state.areas.remove(&area_id);
        }
        load_project(self.state)?; // Load again to open the first room.
        Ok(())
    }

    fn load_area_names(&mut self) -> Result<()> {
        for area_name in &self.state.area_names {
            if get_cloud_world(area_name).is_some() {
                continue;
            }
            let area_id = AreaId {
                area: area_name.clone(),
                theme: self.theme.clone(),
            };
            let area = load_area(self.state, &area_id)?;
            if let Some(id) = area.vanilla_map_id {
                self.area_name_by_map_id.insert(id, area_name.clone());
            }
        }
        Ok(())
    }

    fn import_all_palettes(&mut self, mut next_id: PaletteId) -> Result<()> {
        let palette_groups = [
            ("HUD", 1, 2),
            ("Main", 6, 5),
            ("Aux", 20, 3),
            ("Animated", 14, 1),
        ];

        let mut pal_by_colors: HashMap<[ColorRGB; 16], PaletteId> = HashMap::new();
        for pal in &self.state.palettes {
            let mut colors = pal.colors;
            colors[0] = [0, 0, 0];
            let _ = pal_by_colors.try_insert(colors, pal.id);
        }

        let mut rom_palettes = self.vanilla.palettes.iter();
        for (group_name, cnt_pal, cnt_rows) in palette_groups {
            for i in 0..cnt_pal {
                let mut palette_ids: Vec<PaletteId> = vec![];
                for j in 0..cnt_rows {
                    let colors = *rom_palettes.next().context("missing ROM palette")?;

                    if let Some(&id) = pal_by_colors.get(&colors) {
                        palette_ids.push(id);
                    } else {
                        let mut name = format!("{} {:x}-{}", group_name, i, j);
                        if self.theme != "Base" {
                            name += &format!(" ({})", self.theme);
                        }
                        self.state.palettes.push(Palette {
                            modified: true,
                            name,
                            id: next_id,
                            colors,
                            tiles: vec![],
                            animated_tile_groups: vec![],
                        });
                        pal_by_colors.insert(colors, next_id);
                        palette_ids.push(next_id);
                        next_id += 1;
                    }
                }
                match group_name {
                    "HUD" => {
                        self.hud_palette_ids.push(palette_ids.try_into().unwrap());
                    }
                    "Main" => {
                        self.main_palette_ids.push(palette_ids.try_into().unwrap());
                    }
                    "Aux" => {
                        self.aux_palette_ids.push(palette_ids.try_into().unwrap());
                    }
                    "Animated" => {
                        self.animated_palette_ids.push(palette_ids[0]);
                    }
                    _ => panic!("unexpected group_name"),
                }
            }
        }
        update_palette_order(self.state);
        Ok(())
    }

    fn load_areas(&mut self, world_maps: &[Vec<Vec<Option<TilePlacement>>>; 2]) -> Result<()> {
        let tile32_offsets = [(0, 0), (2, 0), (0, 2), (2, 2)];
        let tile16_offsets = [(0, 0), (1, 0), (0, 1), (1, 1)];

        let mut tile_lookup: Vec<HashMap<Tile, (TileIdx, Flip)>> =
            vec![HashMap::new(); self.state.palettes.len()];
        let mut animated_groups: HashMap<(usize, u16), TileIdx> = HashMap::new();
        let mut animated_priorities: HashMap<(usize, u16, u16), bool> = HashMap::new();

        for (palette, lookup) in self.state.palettes.iter().zip(&mut tile_lookup) {
            for (idx, tile) in palette.tiles.iter().enumerate() {
                for flip in [Flip::None, Flip::Horizontal, Flip::Vertical, Flip::Both] {
                    lookup.insert(
                        strip_tile(flip.apply_to_tile(*tile)),
                        (idx as TileIdx, flip),
                    );
                }
            }
        }

        let mut entrances = self.vanilla.load_entrances()?;
        let mut secrets = self.vanilla.load_secrets()?;
        let mut sprites = self.vanilla.load_sprites()?;
        for parent in 0..=0x81 {
            if self.vanilla.map_parents[parent] as usize != parent {
                continue;
            }
            self.area_name_by_map_id
                .entry(parent as u8)
                .or_insert_with(|| {
                    let world = match parent / 64 {
                        0 => "Light World",
                        1 => "Dark World",
                        _ => "Special World",
                    };
                    format!("{:02X} {}", parent, world)
                });
        }

        for parent in 0..=0x81 {
            if self.vanilla.map_parents[parent] as usize != parent {
                continue;
            }
            let block_y = (parent / 8) % 8;
            let block_x = parent % 8;
            let size = if block_x <= 6 && self.vanilla.map_parents[parent + 1] as usize == parent {
                (2, 2)
            } else {
                (1, 1)
            };
            let mut gfx_idxs: Vec<u16> = vec![];
            for idx in self.vanilla.map_gfx[parent] {
                gfx_idxs.extend((idx as u16 * 64)..((idx + 1) as u16 * 64));
            }
            let animated_gfx = if [0x03, 0x05, 0x07, 0x43, 0x45, 0x47].contains(&parent) {
                0x59
            } else {
                0x5B
            };
            gfx_idxs[0x1C0..0x1E0]
                .copy_from_slice(&((animated_gfx * 64)..(animated_gfx * 64 + 32)).collect_vec());

            let pal = &self.vanilla.map_palettes[parent];
            let bg_color =
                if let Some(custom_bg_colors_addr) = self.vanilla.constants.custom_bg_colors_addr {
                    let c = self
                        .vanilla
                        .rom
                        .read_u16((custom_bg_colors_addr + parent as u32 * 2).to_pc())?;
                    [
                        (c & 31) as u8,
                        ((c >> 5) & 31) as u8,
                        ((c >> 10) & 31) as u8,
                    ]
                } else {
                    match parent {
                        0x03 | 0x05 | 0x07 | 0x43 | 0x45 | 0x47 => [0, 0, 0], // Death mountain: black background
                        0x80 | 0x81 => [6, 14, 6], // Special World: dark green background
                        0x40..0x80 => [18, 17, 10], // Dark world: tan background
                        _ => [9, 19, 9],           // Default: green background
                    }
                };

            let area_name = self.area_name_by_map_id[&(parent as u8)].clone();
            let other_world_area = if parent < 0x80 {
                self.area_name_by_map_id
                    .get(&(parent as u8 ^ 0x40))
                    .cloned()
            } else {
                None
            };
            let overlays: &[(usize, &str)] = match parent {
                0x00 => &[(0x9D, "Woods Fog"), (0x9E, "Woods Clear")],
                0x03 | 0x05 | 0x07 => &[(0x95, "Mountain Overlay")],
                0x40 => &[(0x9D, "Woods Fog")],
                0x43 | 0x45 | 0x47 => &[(0x9C, "Dark Mountain Overlay")],
                0x5B => &[(0x96, "Pyramid Background")],
                0x80 => &[(0x97, "Grove Fog"), (0x94, "Bridge Shadow")],
                _ => &[],
            };
            let (
                bg_layering,
                bg_camera_follow_x,
                bg_camera_drift_x,
                bg_camera_follow_y,
                bg_camera_drift_y,
            ) = match parent {
                0x00 | 0x40 | 0x80 => (BackgroundLayering::HalfAdd, 0.0, 0.125, 0.0, 0.125),
                0x03 | 0x05 | 0x07 => (BackgroundLayering::Backdrop, 0.25, 0.0, 0.5, 0.0),
                0x43 | 0x45 => (BackgroundLayering::Backdrop, 1.0, 0.0, 1.5, -0.125),
                0x47 | 0x5B => (BackgroundLayering::Backdrop, 0.5, 0.0, 0.5, 0.0),
                _ => (BackgroundLayering::None, 1.0, 0.0, 1.0, 0.0),
            };
            let bg_color = match parent {
                0x03 | 0x05 | 0x07 => [6, 12, 12],
                0x43 | 0x45 | 0x47 => [6, 10, 7],
                0x5B => [19, 15, 9],
                _ => bg_color,
            };
            let mut area: Area = Area {
                modified: false,
                name: area_name,
                theme: self.theme.clone(),
                vanilla_map_id: Some(parent as u8),
                world: match parent {
                    0x00..=0x3F => World::Light,
                    0x40..=0x7F => World::Dark,
                    _ => World::Special,
                },
                other_world_area,
                bg_color,
                bg_layering,
                bg_camera_follow_x,
                bg_camera_drift_x,
                bg_camera_follow_y,
                bg_camera_drift_y,
                size: (size.0 * 2, size.1 * 2),
                layers: vec![Layer {
                    entrances: std::mem::take(&mut entrances[parent]),
                    secrets: std::mem::take(&mut secrets[parent]),
                    sprites: std::mem::take(&mut sprites[parent].0),
                    sprites_after_agahnim: sprites[parent].1.take(),
                    modified: true,
                    condition: String::new(),
                    name: "Main".to_string(),
                    background: Background::Bg2,
                    map: None,
                    tiles: vec![
                        vec![Some(TilePlacement::default()); size.0 as usize * 64];
                        size.1 as usize * 64
                    ],
                }],
            };
            if parent < 0x80 {
                // Vanilla terrain starts 16 tiles inside the full world map's border.
                let left = 16 + block_x * 4;
                let top = 16 + block_y * 4;
                let (width, height) = area.get_grid_size(true);
                let mut map = Vec::new();
                for row in &world_maps[parent / 64][top..top + height as usize] {
                    map.push(row[left..left + width as usize].to_vec());
                }
                area.layers[0].map = Some(map);
            }
            self.state.area_names.push(area.name.clone());
            for my in 0..size.1 as usize {
                for mx in 0..size.0 as usize {
                    let map_idx = parent + my * 8 + mx;
                    let tiles = &self.vanilla.map_tiles[map_idx];
                    for (ty, row) in tiles.iter().enumerate() {
                        for (tx, &t32_idx) in row.iter().enumerate() {
                            let t32 = self.vanilla.tiles32[t32_idx as usize];
                            for i in 0..4 {
                                let t16_idx = t32[i];
                                let t16 = self.vanilla.tiles16[t16_idx as usize];
                                for j in 0..4 {
                                    let t8 = t16[j];
                                    let x = mx * 64
                                        + tx * 4
                                        + tile32_offsets[i].0
                                        + tile16_offsets[j].0;
                                    let y = my * 64
                                        + ty * 4
                                        + tile32_offsets[i].1
                                        + tile16_offsets[j].1;
                                    let tiles8_idx = gfx_idxs[t8.gfx_char as usize];
                                    let gfx_sheet = t8.gfx_char / 64;
                                    ensure!(gfx_sheet < 8);
                                    let pal_high = [0, 3, 4, 5].contains(&gfx_sheet);
                                    let pal_id = match (t8.pal_idx, pal_high) {
                                        (p @ (0 | 1), _) => self.hud_palette_ids[0][p as usize],
                                        (p @ 2..=6, false) => {
                                            self.main_palette_ids[pal.main as usize][p as usize - 2]
                                        }
                                        (7, false) => {
                                            self.animated_palette_ids[pal.animated as usize]
                                        }
                                        (p @ 2..=4, true) => {
                                            self.aux_palette_ids[pal.aux1 as usize][p as usize - 2]
                                        }
                                        (p @ 5..=7, true) => {
                                            self.aux_palette_ids[pal.aux2 as usize][p as usize - 5]
                                        }
                                        _ => {
                                            bail!("unexpected palette: {} {}", t8.pal_idx, pal_high)
                                        }
                                    };
                                    let palette_idx = self.state.palettes_id_idx_map[&pal_id];
                                    let collision = self.vanilla.tile_types[t8.gfx_char as usize];
                                    let (tile_idx, flip) = if let Some(slot) =
                                        animated_tile_slot(t8.gfx_char)
                                    {
                                        let key = (palette_idx, animated_gfx);
                                        let base_tile = match animated_groups.get(&key) {
                                            Some(&base_tile) => base_tile,
                                            None => {
                                                let base_tile = add_vanilla_animated_tile_groups(
                                                    &mut self.state.palettes[palette_idx],
                                                );
                                                animated_groups.insert(key, base_tile);
                                                base_tile
                                            }
                                        };
                                        let tile_idx = base_tile + slot;
                                        match animated_priorities.entry((
                                            palette_idx,
                                            animated_gfx,
                                            slot,
                                        )) {
                                            Entry::Vacant(entry) => {
                                                entry.insert(t8.priority);
                                                set_vanilla_animated_tile(
                                                    &mut self.state.palettes[palette_idx],
                                                    &self.vanilla.tiles8,
                                                    &self.vanilla.tile_types,
                                                    animated_gfx,
                                                    base_tile,
                                                    slot,
                                                    t8.priority,
                                                );
                                            }
                                            Entry::Occupied(entry)
                                                if *entry.get() != t8.priority =>
                                            {
                                                warn!(
                                                    "Conflicting priority for animated tile ${:03X} in palette {}; keeping the first value",
                                                    t8.gfx_char, pal_id
                                                );
                                            }
                                            Entry::Occupied(_) => {}
                                        }
                                        (tile_idx, convert_flip(t8.flip))
                                    } else {
                                        let collision = match convert_flip(t8.flip) {
                                            Flip::Horizontal | Flip::Both
                                                if (0x10..0x1c).contains(&collision) =>
                                            {
                                                collision | 1
                                            }
                                            _ => collision,
                                        };
                                        let tile = Tile {
                                            id: None,
                                            priority: t8.priority,
                                            h_flippable: false,
                                            v_flippable: false,
                                            collision,
                                            pixels: convert_flip(t8.flip).apply_to_pixels(
                                                self.vanilla.tiles8[tiles8_idx as usize],
                                            ),
                                        };
                                        match tile_lookup[palette_idx].get(&tile) {
                                            Some(x) => *x,
                                            None => {
                                                let idx =
                                                    self.state.palettes[palette_idx].tiles.len()
                                                        as TileIdx;
                                                self.state.palettes[palette_idx].tiles.push(tile);
                                                for flip in [
                                                    Flip::None,
                                                    Flip::Horizontal,
                                                    Flip::Vertical,
                                                    Flip::Both,
                                                ] {
                                                    tile_lookup[palette_idx].insert(
                                                        strip_tile(flip.apply_to_tile(tile)),
                                                        (idx, flip),
                                                    );
                                                }
                                                (idx, Flip::None)
                                            }
                                        }
                                    };

                                    match flip {
                                        Flip::None => {}
                                        Flip::Horizontal => {
                                            self.state.palettes[palette_idx].tiles
                                                [tile_idx as usize]
                                                .h_flippable = true;
                                        }
                                        Flip::Vertical => {
                                            self.state.palettes[palette_idx].tiles
                                                [tile_idx as usize]
                                                .v_flippable = true;
                                        }
                                        Flip::Both => {
                                            self.state.palettes[palette_idx].tiles
                                                [tile_idx as usize]
                                                .h_flippable = true;
                                            self.state.palettes[palette_idx].tiles
                                                [tile_idx as usize]
                                                .v_flippable = true;
                                        }
                                    }

                                    area.set_layer_placement(
                                        false,
                                        0,
                                        x as u16,
                                        y as u16,
                                        Some(TilePlacement {
                                            palette: pal_id,
                                            tile: tile_idx,
                                            flip,
                                        }),
                                    )?;

                                    match self.pal_bg_color.entry(pal_id) {
                                        Entry::Occupied(mut occupied_entry) => {
                                            if occupied_entry.get() != &bg_color {
                                                // Use black as a marker of ambiguous BG color
                                                occupied_entry.insert([0, 0, 0]);
                                            }
                                        }
                                        Entry::Vacant(vacant_entry) => {
                                            vacant_entry.insert(bg_color);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            for &(map_id, name) in overlays {
                let map16 = self.build_map16(map_id);
                let overlay = self.build_dynamic_grid(parent, &map16, false)?;
                let width = size.0 as usize * 64;
                let height = size.1 as usize * 64;
                let mut tiles = vec![vec![None; width]; height];
                for y in 0..height {
                    for x in 0..width {
                        let Some(placement) = overlay.tiles[y % 64][x % 64] else {
                            continue;
                        };
                        let palette_idx = self.state.palettes_id_idx_map[&placement.palette];
                        let tile = self.state.palettes[palette_idx].tiles[placement.tile as usize];
                        let mut visible = false;
                        for row in tile.pixels {
                            for color in row {
                                if color != 0 {
                                    visible = true;
                                }
                            }
                        }
                        if visible {
                            tiles[y][x] = Some(placement);
                        }
                    }
                }
                area.layers.insert(
                    area.layers.len() - 1,
                    Layer {
                        entrances: Vec::new(),
                        secrets: Vec::new(),
                        sprites: Vec::new(),
                        sprites_after_agahnim: None,
                        modified: true,
                        condition: String::new(),
                        name: name.to_string(),
                        background: Background::Bg1,
                        map: None,
                        tiles,
                    },
                );
            }
            let state_layer = match parent {
                0x02 => Some(("Lumberjack", LUMBERJACK_WRITES)),
                0x07 => Some(("Turtle Rock Portal", TURTLE_ROCK_PORTAL_WRITES)),
                0x18 => Some(("Bird Statue", BIRD_STATUE_WRITES)),
                0x3B | 0x7B => Some(("Drained", DRAINED_DAM_WRITES)),
                0x58 => Some(("Thieves' Town", THIEVES_TOWN_WRITES)),
                0x5B => Some(("Pyramid Hole", PYRAMID_HOLE_WRITES)),
                0x62 => Some(("Hidden Stairs", PURPLE_CHEST_RUINS_WRITES)),
                _ => None,
            };
            if let Some((name, writes)) = state_layer {
                let width = size.0 as usize * 64;
                let height = size.1 as usize * 64;
                let mut tiles = vec![vec![None; width]; height];
                for &(map16_id, offsets) in writes {
                    let grid = self.build_dynamic_grid(parent, &[vec![map16_id]], true)?;
                    for &offset in offsets {
                        let base_x = (offset & 0x7E) as usize;
                        let base_y = (offset >> 7) as usize * 2;
                        for y in 0..2 {
                            for x in 0..2 {
                                tiles[base_y + y][base_x + x] = grid.tiles[y][x];
                            }
                        }
                    }
                }
                area.layers.push(Layer {
                    entrances: Vec::new(),
                    secrets: Vec::new(),
                    sprites: Vec::new(),
                    sprites_after_agahnim: None,
                    modified: true,
                    condition: String::new(),
                    name: name.to_string(),
                    background: Background::Bg2,
                    map: None,
                    tiles,
                });
            }
            if let Some(cutscenes) = self.add_vanilla_cutscene(parent, &mut area)? {
                let project_dir = self
                    .state
                    .global_config
                    .project_dir
                    .as_ref()
                    .context("Project directory not set.")?;
                let path = project_dir
                    .join("Areas")
                    .join(&area.name)
                    .join("Shared")
                    .join("cutscenes.json");
                save_json(&path, &cutscenes)?;
            }
            self.state
                .set_area(crate::state::AreaPosition::Main, area)?;
            save_area_json(self.state, &self.state.main_area_id.clone())?;
        }
        Ok(())
    }

    fn add_vanilla_cutscene(
        &mut self,
        parent: usize,
        area: &mut Area,
    ) -> Result<Option<source::Cutscenes>> {
        let phases: &[&[CutsceneWrite]] = match parent {
            0x5E => &[
                &[
                    (0x01E6, 0x0E2B, 1),
                    (0x02EA, 0x0E2A, 1),
                    (0x026A, 0x0E20, 1),
                    (0x02EA, 0x0E21, 1),
                ],
                &[(0x026A, 0x0E22, 1), (0x02EA, 0x0E23, 1)],
                &[
                    (0x026A, 0x0E24, 1),
                    (0x02EA, 0x0E25, 1),
                    (0x036A, 0x0E26, 1),
                ],
                &[
                    (0x026A, 0x0E27, 1),
                    (0x02EA, 0x0E28, 1),
                    (0x036A, 0x0E29, 1),
                ],
            ],
            0x40 => &[
                &[(0x0812, 0x0E00, 1), (0x0814, 0x0E00, 1)],
                &[(0x0790, 0x0E01, 1), (0x0792, 0x0E02, 3)],
                &[(0x0710, 0x0E01, 1), (0x0712, 0x0E02, 3)],
                &[
                    (0x0590, 0x0E0B, 1),
                    (0x0596, 0x0E0C, 1),
                    (0x0610, 0x0E07, 4),
                    (0x0692, 0x0E05, 2),
                ],
                &[
                    (0x0590, 0x0E0D, 1),
                    (0x0596, 0x0E0E, 1),
                    (0x0610, 0x0E0F, 4),
                    (0x0692, 0x0E13, 2),
                ],
            ],
            0x70 => &[
                &[
                    (0x0622, 0x0E42, 1),
                    (0x0624, 0x0E43, 3),
                    (0x06A2, 0x0E46, 4),
                    (0x0722, 0x0E4A, 4),
                ],
                &[
                    (0x05A2, 0x0E4E, 1),
                    (0x05A4, 0x0E4F, 3),
                    (0x0622, 0x0E52, 4),
                    (0x06A2, 0x0E56, 4),
                    (0x0722, 0x0E5A, 4),
                ],
                &[
                    (0x0522, 0x0E5E, 1),
                    (0x0524, 0x0E5F, 3),
                    (0x05A2, 0x0E62, 4),
                    (0x0622, 0x0E66, 4),
                    (0x06A2, 0x0E6A, 4),
                    (0x0722, 0x0E6E, 4),
                ],
            ],
            0x47 => &[&[
                (0x099E, 0x0E72, 1),
                (0x09A0, 0x0E73, 3),
                (0x0A1E, 0x0E76, 4),
                (0x0A9E, 0x0E7A, 4),
                (0x0B1E, 0x0E7E, 4),
            ]],
            0x43 => &[
                &[
                    (0x045E, 0x0E82, 1),
                    (0x0460, 0x0E83, 1),
                    (0x04DE, 0x0E9C, 2),
                    (0x055E, 0x0E84, 2),
                ],
                &[
                    (0x045E, 0x0E86, 1),
                    (0x0460, 0x0E87, 1),
                    (0x04DE, 0x0E88, 2),
                    (0x055E, 0x0E8A, 2),
                ],
                &[
                    (0x045E, 0x0E8C, 1),
                    (0x0460, 0x0E8D, 1),
                    (0x04DE, 0x0E8E, 1),
                    (0x04E0, 0x0E8E, 1),
                    (0x055E, 0x0E8F, 1),
                    (0x0560, 0x0E8F, 1),
                ],
                &[
                    (0x045E, 0x0E90, 1),
                    (0x0460, 0x0E91, 1),
                    (0x04DE, 0x0E92, 2),
                ],
                &[(0x04DE, 0x0E94, 1), (0x04E0, 0x0E95, 1)],
                &[
                    (0x04DE, 0x0E96, 1),
                    (0x04E0, 0x0E97, 1),
                    (0x055E, 0x0E98, 2),
                ],
                &[(0x055E, 0x0E94, 1), (0x0560, 0x0E95, 1)],
                &[
                    (0x055E, 0x0E96, 1),
                    (0x0560, 0x0E97, 1),
                    (0x05DE, 0x0E9A, 1),
                    (0x05E0, 0x0E9B, 1),
                ],
                &[(0x05DE, 0x0E94, 1), (0x05E0, 0x0E95, 1)],
            ],
            _ => return Ok(None),
        };

        let width = area.size.0 as usize * 32;
        let height = area.size.1 as usize * 32;
        for (phase_idx, phase) in phases.iter().enumerate() {
            let mut tiles = vec![vec![None; width]; height];
            for &(offset, first_tile, count) in *phase {
                let map16 = vec![(first_tile..first_tile + count).collect()];
                let grid = self.build_dynamic_grid(parent, &map16, true)?;
                let base_x = (offset & 0x7E) as usize;
                let base_y = (offset >> 7) as usize * 2;
                for y in 0..2 {
                    for x in 0..grid.tiles[0].len() {
                        tiles[base_y + y][base_x + x] = grid.tiles[y][x];
                    }
                }
            }
            let name = if phase_idx + 1 == phases.len() {
                "Cutscene open".to_string()
            } else {
                format!("Cutscene phase {}", phase_idx + 1)
            };
            area.layers.push(Layer {
                entrances: Vec::new(),
                secrets: Vec::new(),
                sprites: Vec::new(),
                sprites_after_agahnim: None,
                modified: true,
                condition: String::new(),
                name,
                background: Background::Bg2,
                map: None,
                tiles,
            });
        }

        let mut actions = vec![];
        let event = match parent {
            0x5E => {
                actions.push(CutsceneAction::Wait {
                    frames: 64,
                    fast_frames: None,
                });
                actions.push(CutsceneAction::SetComplete);
                for phase_idx in 0..4 {
                    actions.push(CutsceneAction::PlaySound {
                        channel: 2,
                        sound: 12,
                    });
                    actions.push(CutsceneAction::PlaySound {
                        channel: 3,
                        sound: 7,
                    });
                    let layer = if phase_idx == 3 {
                        "Cutscene open".to_string()
                    } else {
                        format!("Cutscene phase {}", phase_idx + 1)
                    };
                    actions.push(CutsceneAction::Draw { layer });
                    actions.push(CutsceneAction::Wait {
                        frames: 32,
                        fast_frames: None,
                    });
                }
                actions.push(CutsceneAction::PlaySound {
                    channel: 3,
                    sound: 27,
                });
                actions.push(CutsceneAction::End);
                CutsceneEvent::PalaceOfDarknessEntranceOpened
            }
            0x40 => {
                actions.push(CutsceneAction::Wait {
                    frames: 4,
                    fast_frames: None,
                });
                actions.push(CutsceneAction::SetComplete);
                for phase_idx in 0..5 {
                    let layer = if phase_idx == 4 {
                        "Cutscene open".to_string()
                    } else {
                        format!("Cutscene phase {}", phase_idx + 1)
                    };
                    actions.push(CutsceneAction::Draw { layer });
                    actions.push(CutsceneAction::PlaySound {
                        channel: 3,
                        sound: 22,
                    });
                    if phase_idx < 4 {
                        actions.push(CutsceneAction::Wait {
                            frames: 12,
                            fast_frames: None,
                        });
                    }
                }
                actions.push(CutsceneAction::PlaySound {
                    channel: 3,
                    sound: 27,
                });
                actions.push(CutsceneAction::End);
                CutsceneEvent::SkullWoodsEntranceOpened
            }
            0x70 => {
                actions.extend([
                    CutsceneAction::Wait {
                        frames: 16,
                        fast_frames: None,
                    },
                    CutsceneAction::PlaySound {
                        channel: 1,
                        sound: 7,
                    },
                    CutsceneAction::StartShake,
                    CutsceneAction::Wait {
                        frames: 56,
                        fast_frames: None,
                    },
                    CutsceneAction::SetComplete,
                ]);
                for (phase_idx, frames) in [72, 80, 128].into_iter().enumerate() {
                    actions.push(CutsceneAction::PlaySound {
                        channel: 2,
                        sound: 12,
                    });
                    actions.push(CutsceneAction::PlaySound {
                        channel: 3,
                        sound: 7,
                    });
                    let layer = if phase_idx == 2 {
                        "Cutscene open".to_string()
                    } else {
                        format!("Cutscene phase {}", phase_idx + 1)
                    };
                    actions.push(CutsceneAction::Draw { layer });
                    actions.push(CutsceneAction::Wait {
                        frames,
                        fast_frames: None,
                    });
                }
                actions.extend([
                    CutsceneAction::PlaySound {
                        channel: 1,
                        sound: 5,
                    },
                    CutsceneAction::PlaySound {
                        channel: 3,
                        sound: 27,
                    },
                    CutsceneAction::StopShake,
                    CutsceneAction::End,
                ]);
                CutsceneEvent::MiseryMireEntranceOpened
            }
            0x47 => {
                actions.extend([
                    CutsceneAction::SetComplete,
                    CutsceneAction::StartShake,
                    CutsceneAction::PlaySound {
                        channel: 3,
                        sound: 2,
                    },
                    CutsceneAction::Wait {
                        frames: 16,
                        fast_frames: None,
                    },
                    CutsceneAction::Draw {
                        layer: "Cutscene open".to_owned(),
                    },
                    CutsceneAction::PlaySound {
                        channel: 3,
                        sound: 2,
                    },
                    CutsceneAction::Wait {
                        frames: 16,
                        fast_frames: None,
                    },
                    CutsceneAction::PlaySound {
                        channel: 1,
                        sound: 5,
                    },
                    CutsceneAction::PlaySound {
                        channel: 3,
                        sound: 27,
                    },
                    CutsceneAction::StopShake,
                    CutsceneAction::End,
                ]);
                CutsceneEvent::TurtleRockEntranceOpened
            }
            0x43 => {
                actions.push(CutsceneAction::SetComplete);
                actions.push(CutsceneAction::PlaySound {
                    channel: 1,
                    sound: 7,
                });
                for (phase_idx, frames) in
                    [48, 48, 52, 32, 32, 32, 32, 32, 32].into_iter().enumerate()
                {
                    actions.push(CutsceneAction::Wait {
                        frames,
                        fast_frames: None,
                    });
                    if phase_idx == 8 {
                        actions.push(CutsceneAction::PlaySound {
                            channel: 1,
                            sound: 5,
                        });
                    }
                    actions.push(CutsceneAction::PlaySound {
                        channel: 2,
                        sound: 12,
                    });
                    actions.push(CutsceneAction::PlaySound {
                        channel: 3,
                        sound: 7,
                    });
                    let layer = if phase_idx == 8 {
                        "Cutscene open".to_string()
                    } else {
                        format!("Cutscene phase {}", phase_idx + 1)
                    };
                    actions.push(CutsceneAction::Draw { layer });
                }
                actions.extend([
                    CutsceneAction::Wait {
                        frames: 72,
                        fast_frames: None,
                    },
                    CutsceneAction::PlaySound {
                        channel: 3,
                        sound: 27,
                    },
                    CutsceneAction::PlayMusic { song: 13 },
                    CutsceneAction::PlaySound {
                        channel: 1,
                        sound: 9,
                    },
                    CutsceneAction::End,
                ]);
                CutsceneEvent::GanonsTowerEntranceOpened
            }
            _ => unreachable!(),
        };

        Ok(Some(source::Cutscenes {
            cutscenes: vec![source::Cutscene { actions, event }],
        }))
    }

    fn build_dynamic_grid(
        &mut self,
        parent: usize,
        map16: &[Vec<u16>],
        jp_indices: bool,
    ) -> Result<DynamicTileGrid> {
        let mut gfx_idxs: Vec<u16> = vec![];
        for idx in self.vanilla.map_gfx[parent] {
            gfx_idxs.extend((idx as u16 * 64)..((idx + 1) as u16 * 64));
        }
        let animated_gfx = if [0x03, 0x05, 0x07, 0x43, 0x45, 0x47].contains(&parent) {
            0x59
        } else {
            0x5B
        };
        for slot in 0..ANIMATED_TILE_COUNT {
            gfx_idxs[ANIMATED_TILE_START as usize + slot as usize] = animated_gfx * 64 + slot;
        }

        let pal = &self.vanilla.map_palettes[parent];
        let mut tiles = vec![vec![None; map16[0].len() * 2]; map16.len() * 2];
        for (map_y, row) in map16.iter().enumerate() {
            for (map_x, &tile16_idx) in row.iter().enumerate() {
                let tile16_idx = if jp_indices {
                    self.vanilla.constants.convert_map16(tile16_idx)
                } else {
                    tile16_idx
                };
                for (tile8_idx, tile8) in
                    self.vanilla.tiles16[tile16_idx as usize].iter().enumerate()
                {
                    let gfx_sheet = tile8.gfx_char / 64;
                    ensure!(gfx_sheet < 8);
                    let pal_high = [0, 3, 4, 5].contains(&gfx_sheet);
                    let palette_id = match (tile8.pal_idx, pal_high) {
                        (p @ (0 | 1), _) => self.hud_palette_ids[0][p as usize],
                        (p @ 2..=6, false) => {
                            self.main_palette_ids[pal.main as usize][p as usize - 2]
                        }
                        (7, false) => self.animated_palette_ids[pal.animated as usize],
                        (p @ 2..=4, true) => {
                            self.aux_palette_ids[pal.aux1 as usize][p as usize - 2]
                        }
                        (p @ 5..=7, true) => {
                            self.aux_palette_ids[pal.aux2 as usize][p as usize - 5]
                        }
                        _ => bail!("unexpected palette: {} {}", tile8.pal_idx, pal_high),
                    };
                    let palette_idx = self.state.palettes_id_idx_map[&palette_id];
                    let mut collision = self.vanilla.tile_types[tile8.gfx_char as usize];
                    if matches!(convert_flip(tile8.flip), Flip::Horizontal | Flip::Both)
                        && (0x10..0x1c).contains(&collision)
                    {
                        collision |= 1;
                    }
                    let tile = Tile {
                        id: None,
                        priority: tile8.priority,
                        collision,
                        pixels: convert_flip(tile8.flip).apply_to_pixels(
                            self.vanilla.tiles8[gfx_idxs[tile8.gfx_char as usize] as usize],
                        ),
                        ..Tile::default()
                    };

                    let mut placement = None;
                    for (idx, candidate) in
                        self.state.palettes[palette_idx].tiles.iter().enumerate()
                    {
                        for flip in [Flip::None, Flip::Horizontal, Flip::Vertical, Flip::Both] {
                            if strip_tile(flip.apply_to_tile(*candidate)) == tile {
                                placement = Some(TilePlacement {
                                    palette: palette_id,
                                    tile: idx as TileIdx,
                                    flip,
                                });
                                break;
                            }
                        }
                        if placement.is_some() {
                            break;
                        }
                    }
                    let placement = match placement {
                        Some(placement) => placement,
                        None => {
                            let tile_idx = self.state.palettes[palette_idx].tiles.len() as TileIdx;
                            self.state.palettes[palette_idx].modified = true;
                            self.state.palettes[palette_idx].tiles.push(tile);
                            TilePlacement {
                                palette: palette_id,
                                tile: tile_idx,
                                flip: Flip::None,
                            }
                        }
                    };
                    match placement.flip {
                        Flip::None => {}
                        Flip::Horizontal => {
                            self.state.palettes[palette_idx].tiles[placement.tile as usize]
                                .h_flippable = true;
                        }
                        Flip::Vertical => {
                            self.state.palettes[palette_idx].tiles[placement.tile as usize]
                                .v_flippable = true;
                        }
                        Flip::Both => {
                            self.state.palettes[palette_idx].tiles[placement.tile as usize]
                                .h_flippable = true;
                            self.state.palettes[palette_idx].tiles[placement.tile as usize]
                                .v_flippable = true;
                        }
                    }
                    let x = map_x * 2 + tile8_idx % 2;
                    let y = map_y * 2 + tile8_idx / 2;
                    tiles[y][x] = Some(placement);
                }
            }
        }
        Ok(DynamicTileGrid { tiles })
    }

    fn add_dynamic_variant(
        &mut self,
        kind: DynamicTileType,
        parent: usize,
        before: Vec<Vec<u16>>,
        after_frames: Vec<Vec<Vec<u16>>>,
    ) -> Result<()> {
        let before = self.build_dynamic_grid(parent, &before, false)?;
        let mut frames = Vec::with_capacity(after_frames.len());
        for frame in after_frames {
            frames.push(self.build_dynamic_grid(parent, &frame, true)?);
        }
        let variant = DynamicTileVariant {
            before,
            after_frames: frames,
        };
        let group = self
            .state
            .dynamic_tiles
            .groups
            .iter_mut()
            .find(|group| group.kind == kind)
            .unwrap();
        if !group.variants.contains(&variant) {
            group.variants.push(variant);
        }
        Ok(())
    }

    fn build_map16(&self, parent: usize) -> Vec<Vec<u16>> {
        let block_x = parent % 8;
        let map_size = if block_x <= 6 && self.vanilla.map_parents[parent + 1] as usize == parent {
            2
        } else {
            1
        };
        let mut map16 = vec![vec![0; map_size * 32]; map_size * 32];
        for map_y in 0..map_size {
            for map_x in 0..map_size {
                let map_idx = parent + map_y * 8 + map_x;
                for (tile32_y, row) in self.vanilla.map_tiles[map_idx].iter().enumerate() {
                    for (tile32_x, &tile32_idx) in row.iter().enumerate() {
                        let tile32 = self.vanilla.tiles32[tile32_idx as usize];
                        let x = map_x * 32 + tile32_x * 2;
                        let y = map_y * 32 + tile32_y * 2;
                        map16[y][x] = tile32[0];
                        map16[y][x + 1] = tile32[1];
                        map16[y + 1][x] = tile32[2];
                        map16[y + 1][x + 1] = tile32[3];
                    }
                }
            }
        }
        map16
    }

    fn load_dynamic_tiles(&mut self) -> Result<()> {
        self.state.dynamic_tiles = DynamicTiles {
            modified: true,
            groups: DynamicTileType::ALL
                .into_iter()
                .map(|kind| DynamicTileGroup {
                    kind,
                    variants: vec![],
                })
                .collect(),
        };

        let small_patterns = [
            (DynamicTileType::CutGrass, 0x037D, 0x0DBF),
            (DynamicTileType::GreenBush, 0x0036, 0x0DC1),
            (DynamicTileType::HeavyBush, 0x0727, 0x0DC2),
            (DynamicTileType::HammerPeg, 0x021B, 0x0DC5),
            (DynamicTileType::LiftSign, 0x0101, 0x0DC0),
            (DynamicTileType::SmallGrayRock, 0x020F, 0x0DC4),
            (DynamicTileType::SmallBlackRock, 0x0239, 0x0DC4),
        ];
        let dig_tiles = [
            0x0034, 0x0035, 0x0071, 0x00DA, 0x00E1, 0x00E2, 0x00F8, 0x010D, 0x010E, 0x010F,
        ];
        let large_patterns = [
            (
                DynamicTileType::LargeGrayRock,
                [[0x036C, 0x036D], [0x0373, 0x0374]],
            ),
            (
                DynamicTileType::LargeBlackRock,
                [[0x023B, 0x023C], [0x023D, 0x023E]],
            ),
            (
                DynamicTileType::RockPile,
                [[0x0226, 0x0227], [0x0228, 0x0229]],
            ),
        ];
        let large_after = vec![vec![0x0DC7, 0x0DC8], vec![0x0DC9, 0x0DCA]];

        for parent in 0..=0x81 {
            if self.vanilla.map_parents[parent] as usize != parent {
                continue;
            }
            let map16 = self.build_map16(parent);
            let width = map16[0].len();
            let height = map16.len();

            for y in 0..height {
                for x in 0..width {
                    let current = map16[y][x];
                    for &(kind, source, replacement) in &small_patterns {
                        if current == self.vanilla.constants.convert_map16(source) {
                            self.add_dynamic_variant(
                                kind,
                                parent,
                                vec![vec![current]],
                                vec![vec![vec![replacement]]],
                            )?;
                        }
                    }
                    if dig_tiles
                        .iter()
                        .any(|&tile| current == self.vanilla.constants.convert_map16(tile))
                    {
                        self.add_dynamic_variant(
                            DynamicTileType::DigTerrain,
                            parent,
                            vec![vec![current]],
                            vec![vec![vec![0x0DC3]]],
                        )?;
                    }

                    for &(kind, source) in &large_patterns {
                        let mut quadrant = None;
                        for (source_y, row) in source.iter().enumerate() {
                            for (source_x, &tile) in row.iter().enumerate() {
                                if current == self.vanilla.constants.convert_map16(tile) {
                                    quadrant = Some((source_x, source_y));
                                }
                            }
                        }
                        if let Some((source_x, source_y)) = quadrant
                            && x >= source_x
                            && y >= source_y
                            && x - source_x + 1 < width
                            && y - source_y + 1 < height
                        {
                            let start_x = x - source_x;
                            let start_y = y - source_y;
                            let before = vec![
                                map16[start_y][start_x..start_x + 2].to_vec(),
                                map16[start_y + 1][start_x..start_x + 2].to_vec(),
                            ];
                            self.add_dynamic_variant(
                                kind,
                                parent,
                                before,
                                vec![large_after.clone()],
                            )?;
                        }
                    }
                }
            }

            if parent == 0x18 {
                for (x, y) in [(0x0C, 0x17), (0x34, 0x1B)] {
                    self.add_dynamic_variant(
                        DynamicTileType::WoodenDoor,
                        parent,
                        vec![vec![map16[y][x], map16[y][x + 1]]],
                        vec![vec![vec![0x0D9E, 0x0DA0]]],
                    )?;
                }
            }

            'entrances: for entrance in 0..129 {
                let screen = self
                    .vanilla
                    .rom
                    .read_u16((SnesAddr(0x1BB96F) + entrance * 2).to_pc())?
                    as usize;
                if self.vanilla.map_parents[screen] as usize != parent {
                    continue;
                }
                let offset = self
                    .vanilla
                    .rom
                    .read_u16((SnesAddr(0x1BBA71) + entrance * 2).to_pc())?
                    as usize;
                let x = (offset & 0x7F) / 2;
                let y = offset / 0x80;
                if x >= width || y >= height {
                    continue;
                }
                for door_y in y..=(y + 1).min(height - 1) {
                    let tile16 = self.vanilla.tiles16[map16[door_y][x] as usize];
                    let (door_x, door_gfx) = if convert_flip(tile16[1].flip) == Flip::None {
                        (x, tile16[1].gfx_char)
                    } else if x > 0 && convert_flip(tile16[0].flip) == Flip::Horizontal {
                        (x - 1, tile16[0].gfx_char)
                    } else {
                        continue;
                    };
                    if door_x + 1 >= width
                        || door_y == 0
                        || (door_gfx != 0x0149 && door_gfx != 0x0169)
                    {
                        continue;
                    }
                    let kind = if door_gfx == 0x0149 {
                        DynamicTileType::SanctuaryDoor
                    } else {
                        DynamicTileType::HyruleCastleDoor
                    };
                    let before = vec![
                        vec![map16[door_y - 1][door_x], map16[door_y - 1][door_x + 1]],
                        vec![map16[door_y][door_x], map16[door_y][door_x + 1]],
                    ];
                    let after = if kind == DynamicTileType::SanctuaryDoor {
                        vec![
                            vec![vec![0x0DA2, 0x0DA3], vec![0x0DA4, 0x0DA5]],
                            vec![vec![0x0DA6, 0x0DA7], vec![0x0DA8, 0x0DA9]],
                            vec![vec![0x0DAA, 0x0DAB], vec![0x0DAC, 0x0DAD]],
                        ]
                    } else {
                        vec![
                            vec![vec![0x0DB0, 0x0DB1], vec![0x0DB2, 0x0DB3]],
                            vec![vec![0x0DB4, 0x0DB5], vec![0x0DB6, 0x0DB7]],
                        ]
                    };
                    self.add_dynamic_variant(kind, parent, before, after)?;
                    continue 'entrances;
                }
            }

            for screen in 0..0x80 {
                if self.vanilla.map_parents[screen] as usize != parent {
                    continue;
                }
                let pointer = self
                    .vanilla
                    .rom
                    .read_u16((SnesAddr(0x1BC2F9) + screen as u32 * 2).to_pc())?;
                let mut address = SnesAddr::from_bank_offset(0x1B, pointer);
                loop {
                    let offset = self.vanilla.rom.read_u16(address.to_pc())?;
                    if offset == 0xFFFF {
                        break;
                    }
                    let secret = self.vanilla.rom.read_u8((address + 2).to_pc())?;
                    address = address + 3;
                    let (kind, after) = match secret {
                        0x80 => (DynamicTileType::SecretHole, vec![vec![0x0DC6]]),
                        0x82 => (DynamicTileType::SecretPortal, vec![vec![0x0212]]),
                        0x84 => (
                            DynamicTileType::SecretStairs,
                            vec![vec![0x0912, 0x0913], vec![0x0914, 0x0915]],
                        ),
                        0x86 => (
                            DynamicTileType::SecretBombableEntrance,
                            vec![vec![0x0DAE, 0x0DAF]],
                        ),
                        _ => continue,
                    };
                    let x = (offset as usize & 0x7F) / 2;
                    let y = offset as usize / 0x80;
                    let map_width = after[0].len();
                    let map_height = after.len();
                    if x + map_width > width || y + map_height > height {
                        continue;
                    }
                    let mut before = Vec::with_capacity(map_height);
                    for row in &map16[y..y + map_height] {
                        before.push(row[x..x + map_width].to_vec());
                    }
                    self.add_dynamic_variant(kind, parent, before, vec![after])?;
                }
            }
        }

        let gate_parent = self.vanilla.map_parents[0x1B] as usize;
        let gate_map = self.build_map16(gate_parent);
        let gate_x = 0x1E;
        let gate_y = 0x27;
        self.add_dynamic_variant(
            DynamicTileType::HyruleCastleGate,
            gate_parent,
            vec![
                gate_map[gate_y][gate_x..gate_x + 4].to_vec(),
                gate_map[gate_y + 1][gate_x..gate_x + 4].to_vec(),
            ],
            vec![vec![
                vec![0x0DBB, 0x0DBC, 0x0DBC, 0x0DBD],
                vec![0x0DB8, 0x0DB9, 0x0DB9, 0x0DBA],
            ]],
        )?;

        let grave_parent = self.vanilla.map_parents[0x14] as usize;
        let grave_map = self.build_map16(grave_parent);
        for grave in 0..15 {
            if grave == 5 {
                continue;
            }
            let offset = self
                .vanilla
                .rom
                .read_u16((self.vanilla.constants.grave_tilemap_addr + grave * 2).to_pc())?
                as usize;
            let revealed = self
                .vanilla
                .rom
                .read_u16((self.vanilla.constants.grave_reveal_addr + grave * 2).to_pc())?;
            let (kind, after) = match revealed {
                0x30 => (
                    DynamicTileType::GraveCorpse,
                    vec![
                        vec![0x0DCB, 0x0DCC],
                        vec![0x0DCD, 0x0DCE],
                        vec![0x0DCF, 0x0DD0],
                    ],
                ),
                0x38 => (
                    DynamicTileType::GraveStairs,
                    vec![
                        vec![0x0DCB, 0x0DCC],
                        vec![0x0DD1, 0x0DD2],
                        vec![0x0DD3, 0x0DD4],
                    ],
                ),
                0x58 => (
                    DynamicTileType::GravePit,
                    vec![
                        vec![0x0DCB, 0x0DCC],
                        vec![0x0DD5, 0x0DD6],
                        vec![0x0DD7, 0x0DD8],
                    ],
                ),
                _ => continue,
            };
            let x = (offset & 0x7F) / 2;
            let y = offset / 0x80;
            if y == 0 || y + 1 >= grave_map.len() || x + 1 >= grave_map[0].len() {
                continue;
            }
            let before = vec![
                grave_map[y - 1][x..x + 2].to_vec(),
                grave_map[y][x..x + 2].to_vec(),
                grave_map[y + 1][x..x + 2].to_vec(),
            ];
            self.add_dynamic_variant(kind, grave_parent, before, vec![after])?;
        }

        for group in &self.state.dynamic_tiles.groups {
            info!("Imported {} {} variants", group.variants.len(), group.kind);
        }
        Ok(())
    }

    fn ensure_palette_full_rows(&mut self) -> Result<()> {
        for pal in &mut self.state.palettes {
            let size = (pal.tiles.len().div_ceil(16) * 16).max(16);
            pal.tiles.resize(size, Tile::default());
            pal.modified = true;
        }
        Ok(())
    }

    fn assign_bg_colors(&mut self) -> Result<()> {
        // If a given BG color is consistently used with a palette, then assign
        // it to color 0 of the palette. This won't have any effect in-game, but
        // it helps with rendering the tileset more accurately in the editor.
        for p in &mut self.state.palettes {
            if let Some(&c) = self.pal_bg_color.get(&p.id) {
                p.colors[0] = c;
            }
        }
        Ok(())
    }
}
