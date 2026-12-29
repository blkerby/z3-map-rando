//! Vanilla overworld data read from the ROM, used by the patcher and by the editor's project
//! import.
#![allow(dead_code)]

use crate::graphics::{decode_3bpp_tiles, encode_4bpp_tile, encode_bgr555};
use anyhow::{Result, bail, ensure};
use common_types::{PcAddr, SnesAddr, allows_frog_dwarf};
use retiling_catalog::{
    Direction, DoorKind, Entrance, EntranceKind, Secret, SecretKind, Sprite, SpriteKind,
};
use std::collections::HashMap;

pub struct Constants {
    hud_palettes_addr: SnesAddr,
    main_palettes_addr: SnesAddr,
    aux_palettes_addr: SnesAddr,
    animated_palettes_addr: SnesAddr,
    gfx_bank_addr: SnesAddr,
    gfx_high_addr: SnesAddr,
    gfx_low_addr: SnesAddr,
    sprite_gfx_bank_addr: SnesAddr,
    sprite_gfx_high_addr: SnesAddr,
    sprite_gfx_low_addr: SnesAddr,
    sprite_sets_addr: SnesAddr,
    sprite_sheet_sets_addr: SnesAddr,
    special_sprite_sets_addr: SnesAddr,
    tiles16_addr: SnesAddr,
    tiles16_cnt: u32,
    tiles32_tl_addr: SnesAddr,
    tiles32_tr_addr: SnesAddr,
    tiles32_bl_addr: SnesAddr,
    tiles32_br_addr: SnesAddr,
    tiles32_cnt: u32,
    map_high_addr: SnesAddr,
    map_low_addr: SnesAddr,
    map_cnt: u32,
    custom_map_main_pal_set_addr: Option<SnesAddr>,
    map_aux_pal_set_addr: SnesAddr,
    special_map_pal_set_addr: SnesAddr,
    pal_set_addr: SnesAddr,
    global_gfx_set_addr: SnesAddr,
    local_gfx_set_addr: SnesAddr,
    map_gfx_set_addr: SnesAddr,
    custom_gfx_set_addr: Option<SnesAddr>,
    special_gfx_set_addr: SnesAddr,
    tile_types: SnesAddr,
    pub custom_bg_colors_addr: Option<SnesAddr>,
    us_map16: bool,
    pub grave_tilemap_addr: SnesAddr,
    pub grave_reveal_addr: SnesAddr,
    pub world_map_addr: SnesAddr,
}

impl Constants {
    fn jp() -> Self {
        Self {
            hud_palettes_addr: SnesAddr(0x1bd660),
            main_palettes_addr: SnesAddr(0x1be6c8),
            aux_palettes_addr: SnesAddr(0x1be86c),
            animated_palettes_addr: SnesAddr(0x1be604),
            gfx_bank_addr: SnesAddr(0x00e7d0),
            gfx_high_addr: SnesAddr(0x00e7d5),
            gfx_low_addr: SnesAddr(0x00e7da),
            sprite_gfx_bank_addr: SnesAddr(0x00d033),
            sprite_gfx_high_addr: SnesAddr(0x00d112),
            sprite_gfx_low_addr: SnesAddr(0x00d1f1),
            sprite_sets_addr: SnesAddr(0x00fa41),
            sprite_sheet_sets_addr: SnesAddr(0x00db97),
            special_sprite_sets_addr: SnesAddr(0x02e575),
            tiles16_addr: SnesAddr(0x0f8000),
            tiles16_cnt: 3742,
            tiles32_tl_addr: SnesAddr(0x038000),
            tiles32_tr_addr: SnesAddr(0x03b3c0),
            tiles32_bl_addr: SnesAddr(0x048000),
            tiles32_br_addr: SnesAddr(0x04b3c0),
            tiles32_cnt: 8828,
            map_high_addr: SnesAddr(0x02f6b1),
            map_low_addr: SnesAddr(0x02f891),
            map_cnt: 0xa0,
            custom_map_main_pal_set_addr: None,
            map_aux_pal_set_addr: SnesAddr(0x00fd1c),
            special_map_pal_set_addr: SnesAddr(0x02e595),
            pal_set_addr: SnesAddr(0x0cfe74),
            global_gfx_set_addr: SnesAddr(0x00e0b3),
            local_gfx_set_addr: SnesAddr(0x00ddd7),
            map_gfx_set_addr: SnesAddr(0x00fc9c),
            custom_gfx_set_addr: None,
            special_gfx_set_addr: SnesAddr(0x02e585),
            tile_types: SnesAddr(0x0ffd94),
            custom_bg_colors_addr: None,
            us_map16: false,
            grave_tilemap_addr: SnesAddr(0x099990),
            grave_reveal_addr: SnesAddr(0x0999ae),
            world_map_addr: SnesAddr(0x0ac739),
        }
    }

    fn us() -> Self {
        Self {
            hud_palettes_addr: SnesAddr(0x1bd660),
            main_palettes_addr: SnesAddr(0x1be6c8),
            aux_palettes_addr: SnesAddr(0x1be86c),
            animated_palettes_addr: SnesAddr(0x1be604),
            gfx_bank_addr: SnesAddr(0x00e790),
            gfx_high_addr: SnesAddr(0x00e795),
            gfx_low_addr: SnesAddr(0x00e79a),
            sprite_gfx_bank_addr: SnesAddr(0x00cff3),
            sprite_gfx_high_addr: SnesAddr(0x00d0d2),
            sprite_gfx_low_addr: SnesAddr(0x00d1b1),
            sprite_sets_addr: SnesAddr(0x00fa41),
            sprite_sheet_sets_addr: SnesAddr(0x00db57),
            special_sprite_sets_addr: SnesAddr(0x02e811),
            tiles16_addr: SnesAddr(0x0f8000),
            tiles16_cnt: 3748,
            tiles32_tl_addr: SnesAddr(0x038000),
            tiles32_tr_addr: SnesAddr(0x03b400),
            tiles32_bl_addr: SnesAddr(0x048000),
            tiles32_br_addr: SnesAddr(0x04b400),
            tiles32_cnt: 8864,
            map_high_addr: SnesAddr(0x02f94d),
            map_low_addr: SnesAddr(0x02fb2d),
            map_cnt: 0xa0,
            custom_map_main_pal_set_addr: None,
            map_aux_pal_set_addr: SnesAddr(0x00fd1c),
            special_map_pal_set_addr: SnesAddr(0x02e831),
            pal_set_addr: SnesAddr(0x0ed504),
            global_gfx_set_addr: SnesAddr(0x00e073),
            local_gfx_set_addr: SnesAddr(0x00dd97),
            map_gfx_set_addr: SnesAddr(0x00fc9c),
            custom_gfx_set_addr: None,
            special_gfx_set_addr: SnesAddr(0x02e821),
            tile_types: SnesAddr(0x0e9459),
            custom_bg_colors_addr: None,
            us_map16: true,
            grave_tilemap_addr: SnesAddr(0x0999a4),
            grave_reveal_addr: SnesAddr(0x0999c2),
            world_map_addr: SnesAddr(0x0ac727),
        }
    }

    fn auto(rom: &Rom) -> Result<Self> {
        if rom.read_snes_addr(SnesAddr(0x008865).to_pc())? == SnesAddr(0xbd8000) {
            let mut constants = Self::us();
            constants.tiles16_addr = SnesAddr(0xbd8000);
            constants.tiles16_cnt = 4096;
            constants.tiles32_tr_addr = SnesAddr(0x048000);
            constants.tiles32_bl_addr = SnesAddr(0x3e8000);
            constants.tiles32_br_addr = SnesAddr(0x3f8000);
            constants.tiles32_cnt = 17728;

            if rom.read_u8(SnesAddr(0x288148).to_pc())? != 0 {
                constants.custom_gfx_set_addr = Some(SnesAddr(0x288480));
            }
            if rom.read_u8(SnesAddr(0x288141).to_pc())? != 0 {
                constants.custom_map_main_pal_set_addr = Some(SnesAddr(0x288160));
            }
            if rom.read_u8(SnesAddr(0x288140).to_pc())? != 0 {
                constants.custom_bg_colors_addr = Some(SnesAddr(0x288000));
            }
            Ok(constants)
        } else if rom.read_u16(SnesAddr(0x00e7d2).to_pc())? == 0xca85 {
            Ok(Self::jp())
        } else if rom.read_u16(SnesAddr(0x00e792).to_pc())? == 0xca85 {
            Ok(Self::us())
        } else {
            bail!("Unknown ROM format.")
        }
    }

    /// Convert a JP Map16 ID to this ROM's numbering.
    pub fn convert_map16(&self, idx: u16) -> u16 {
        if !self.us_map16 {
            return idx;
        }
        // The US version inserted six Map16 entries at different points in the table.
        idx + match idx {
            ..=0x023e => 0,
            0x023f..=0x0391 => 1,
            0x0392..=0x0395 => 2,
            0x0396..=0x0881 => 3,
            0x0882..=0x088d => 4,
            0x088e => 5,
            _ => 6,
        }
    }
}

#[derive(Clone)]
pub struct Rom {
    data: Vec<u8>,
}

impl Rom {
    fn new(data: Vec<u8>) -> Self {
        Self { data }
    }

    pub fn read_u8(&self, addr: PcAddr) -> Result<u8> {
        ensure!(
            addr.as_usize() < self.data.len(),
            "read_u8 address out of bounds"
        );
        Ok(self.data[addr.as_usize()])
    }

    pub fn read_u16(&self, addr: PcAddr) -> Result<u16> {
        ensure!(
            addr.as_usize() + 1 < self.data.len(),
            "read_u16 address out of bounds"
        );
        Ok(u16::from_le_bytes([
            self.data[addr.as_usize()],
            self.data[addr.as_usize() + 1],
        ]))
    }

    pub fn read_snes_addr(&self, addr: PcAddr) -> Result<SnesAddr> {
        ensure!(
            addr.as_usize() + 2 < self.data.len(),
            "read_snes_addr address out of bounds"
        );
        Ok(SnesAddr::from_le_bytes([
            self.data[addr.as_usize()],
            self.data[addr.as_usize() + 1],
            self.data[addr.as_usize() + 2],
        ]))
    }

    pub fn read_n(&self, addr: PcAddr, n: usize) -> Result<&[u8]> {
        ensure!(
            addr.as_usize() + n <= self.data.len(),
            "read_n address out of bounds"
        );
        Ok(&self.data[addr.as_usize()..addr.as_usize() + n])
    }
}

#[derive(Copy, Clone, Debug)]
pub enum Flip {
    None,
    Horizontal,
    Vertical,
    Both,
}

#[derive(Copy, Clone, Debug)]
pub struct Tile8 {
    pub gfx_char: u16,
    pub pal_idx: u8,
    pub priority: bool,
    pub flip: Flip,
}

impl Tile8 {
    pub fn from_vram_tilemap_word(word: u16) -> Self {
        Self {
            gfx_char: word & 0x3ff,
            pal_idx: ((word >> 10) & 7) as u8,
            priority: (word >> 13) & 1 == 1,
            flip: match word >> 14 {
                0 => Flip::None,
                1 => Flip::Horizontal,
                2 => Flip::Vertical,
                3 => Flip::Both,
                _ => unreachable!(),
            },
        }
    }

    pub fn to_vram_tilemap_word(self) -> u16 {
        self.gfx_char
            | u16::from(self.pal_idx) << 10
            | u16::from(self.priority) << 13
            | match self.flip {
                Flip::None => 0,
                Flip::Horizontal => 1 << 14,
                Flip::Vertical => 2 << 14,
                Flip::Both => 3 << 14,
            }
    }
}

pub type Tile16 = [Tile8; 4];
type Tile16Idx = u16;
type Tile32 = [Tile16Idx; 4];
type Tile32Idx = u16;
type MapIdx = u16;
type ColorRgb = [u8; 3];

#[derive(Debug)]
pub struct MapPalettes {
    pub main: u8,
    pub aux1: u8,
    pub aux2: u8,
    pub animated: u8,
    pub transition_groups: [bool; 2],
}

pub struct Importer {
    pub constants: Constants,
    pub rom: Rom,
    /// HUD, main, auxiliary and animated palette rows, in ROM order.
    pub palettes: Vec<[ColorRgb; 16]>,
    pub tiles8: Vec<[[u8; 8]; 8]>,
    pub tiles16: Vec<Tile16>,
    pub tiles32: Vec<Tile32>,
    pub map_tiles: Vec<[[Tile32Idx; 16]; 16]>,
    map_pointers: Vec<(SnesAddr, SnesAddr)>,
    pub map_parents: Vec<MapIdx>,
    pub map_palettes: Vec<MapPalettes>,
    pub map_gfx: Vec<[u8; 8]>,
    sprite_character_rows: HashMap<u8, Vec<[u8; 512]>>,
    pub tile_types: Vec<u8>,
}

pub struct FlatMap16 {
    pub maps: Vec<u8>,
    pub screen_pointers: Vec<u8>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct OverworldSpriteVariant {
    pub max_game_state: u8,
    pub character_rows: Vec<(u8, [u8; 512])>,
}

#[derive(Clone)]
pub struct OverworldAnimationTrack {
    pub destination_rows: Vec<u8>,
    pub frames: Vec<Vec<[u8; 512]>>,
    pub frame_hold: u8,
    pub phase_offset: usize,
}

#[derive(Clone)]
pub struct OverworldAreaAssets {
    pub palette_rows: Vec<[u8; 32]>,
    pub character_rows: Vec<[u8; 512]>,
    pub transition_palette_ranges: Vec<OverworldPaletteRange>,
    pub animation_tracks: Vec<OverworldAnimationTrack>,
    pub sprite_variants: Vec<OverworldSpriteVariant>,
    pub entrances: Vec<OverworldEntrance>,
    pub pit_entrances: Vec<OverworldPitEntrance>,
    pub special_transitions: Vec<OverworldSpecialTransition>,
    pub secrets: Vec<Secret>,
    pub sprites: Vec<Sprite>,
    pub sprites_after_agahnim: Vec<Sprite>,
    pub background: OverworldBackgroundSettings,
}

#[derive(Clone, Copy)]
pub struct OverworldPaletteRange {
    pub start_color: u8,
    pub color_count: u8,
}

#[derive(Clone, Copy)]
pub struct OverworldBackgroundSettings {
    pub layering: u8,
    pub camera_follow_x: i8,
    pub camera_drift_x: i8,
    pub camera_follow_y: i8,
    pub camera_drift_y: i8,
}

impl OverworldBackgroundSettings {
    pub const VANILLA: Self = Self {
        layering: 0xff,
        camera_follow_x: 0,
        camera_drift_x: 0,
        camera_follow_y: 0,
        camera_drift_y: 0,
    };
}

#[derive(Clone, Copy)]
pub struct OverworldEntrance {
    pub map16_offset: u16,
    pub entrance_id: u8,
    pub allows_frog_dwarf: bool,
}

#[derive(Clone, Copy)]
pub struct OverworldPitEntrance {
    pub map16_offset: u16,
    pub entrance_id: u8,
}

#[derive(Clone, Copy)]
pub struct OverworldSpecialTransition {
    pub map16_offset: u16,
    pub special_area: u16,
    pub direction: u8,
}

/// Final $8A for each scripted credits scene; None marks a dungeon.
pub const CREDITS_SCENE_AREAS: [Option<u8>; 16] = [
    Some(0x1b),
    None,
    Some(0x18),
    Some(0x30),
    Some(0x03),
    Some(0x2c),
    Some(0x81),
    Some(0x16),
    Some(0x02),
    Some(0x2a),
    None,
    None,
    Some(0x18),
    Some(0x05),
    Some(0x00),
    Some(0x80),
];

/// Vanilla overworld tiles that lead to or return from special areas, as (area, Map16 offset,
/// special area, direction). Those in a special area (`$80` and up) return to the overworld from
/// the special area given.
pub const SPECIAL_TRANSITIONS: [(usize, u16, u16, u8); 22] = [
    // Lost Woods to Sacred Grove.
    (0x00, 0x0514, 0x0180, 0x08),
    // Camper's Bridge to Under the Bridge.
    (0x2d, 0x08aa, 0x0181, 0x02),
    (0x2d, 0x092a, 0x0181, 0x02),
    (0x2d, 0x09aa, 0x0181, 0x02),
    // Waterfall of Wishing to Zora's Waterfall.
    (0x0f, 0x0028, 0x0182, 0x08),
    (0x0f, 0x002a, 0x0182, 0x08),
    (0x0f, 0x002c, 0x0182, 0x08),
    (0x0f, 0x00a8, 0x0182, 0x08),
    (0x0f, 0x00aa, 0x0182, 0x08),
    (0x0f, 0x00ac, 0x0182, 0x08),
    // Sacred Grove return.
    (0x80, 0x0f90, 0x0180, 0x04),
    // Under the Bridge return.
    (0x80, 0x033e, 0x0181, 0x01),
    (0x80, 0x03be, 0x0181, 0x01),
    (0x80, 0x043e, 0x0181, 0x01),
    (0x80, 0x04be, 0x0181, 0x01),
    (0x80, 0x053e, 0x0181, 0x01),
    (0x80, 0x05be, 0x0181, 0x01),
    (0x80, 0x063e, 0x0181, 0x01),
    // Zora's Waterfall return.
    (0x81, 0x1f92, 0x0182, 0x04),
    (0x81, 0x1f94, 0x0182, 0x04),
    (0x81, 0x1f96, 0x0182, 0x04),
    (0x81, 0x1f98, 0x0182, 0x04),
];

impl Importer {
    pub fn new(data: Vec<u8>) -> Result<Self> {
        let rom = Rom::new(data);
        Ok(Self {
            constants: Constants::auto(&rom)?,
            rom,
            palettes: Vec::new(),
            tiles8: Vec::new(),
            tiles16: Vec::new(),
            tiles32: Vec::new(),
            map_tiles: Vec::new(),
            map_pointers: Vec::new(),
            map_parents: Vec::new(),
            map_palettes: Vec::new(),
            map_gfx: Vec::new(),
            sprite_character_rows: HashMap::new(),
            tile_types: Vec::new(),
        })
    }

    pub fn import_all(&mut self) -> Result<()> {
        self.load_palettes()?;
        self.load_graphics()?;
        self.load_16x16_tiles()?;
        self.load_32x32_tiles()?;
        self.load_map_tiles()?;
        self.load_map_parents();
        self.load_map_palettes()?;
        self.load_map_gfx()?;
        self.load_tile_types()?;
        Ok(())
    }

    pub fn flat_map16(&mut self, first_bank: u8) -> Result<FlatMap16> {
        if self.tiles32.is_empty() {
            self.load_32x32_tiles()?;
        }
        if self.map_tiles.is_empty() {
            self.load_map_tiles()?;
        }

        let mut indices = HashMap::new();
        let mut maps = Vec::with_capacity(124 * 2048);
        let mut screen_pointers = Vec::with_capacity(self.map_tiles.len() * 3);
        for (pointers, map) in self.map_pointers.iter().zip(&self.map_tiles) {
            let index = if let Some(&index) = indices.get(pointers) {
                index
            } else {
                let index = u8::try_from(indices.len()).expect("too many flat Map16 maps");
                indices.insert(*pointers, index);

                let mut flat = [0u16; 32 * 32];
                for (y, row) in map.iter().enumerate() {
                    for (x, &tile32) in row.iter().enumerate() {
                        let tile32 = self.tiles32[tile32 as usize];
                        let offset = y * 2 * 32 + x * 2;
                        flat[offset] = tile32[0];
                        flat[offset + 1] = tile32[1];
                        flat[offset + 32] = tile32[2];
                        flat[offset + 33] = tile32[3];
                    }
                }
                maps.extend(flat.into_iter().flat_map(u16::to_le_bytes));
                index
            };

            let pointer = SnesAddr::from_bank_offset(
                first_bank + index / 16,
                0x8000 + u16::from(index % 16) * 0x0800,
            );
            screen_pointers.extend_from_slice(&pointer.to_le_bytes());
        }
        ensure!(
            indices.len() == 124,
            "expected 124 unique maps, found {}",
            indices.len()
        );
        ensure!(
            screen_pointers.len() == 160 * 3,
            "expected 160 screen pointers, found {}",
            screen_pointers.len() / 3
        );
        Ok(FlatMap16 {
            maps,
            screen_pointers,
        })
    }

    pub fn tiles16(&mut self) -> Result<&[Tile16]> {
        if self.tiles16.is_empty() {
            self.load_16x16_tiles()?;
        }
        Ok(&self.tiles16)
    }

    pub fn tile_types(&mut self) -> Result<&[u8]> {
        if self.tile_types.is_empty() {
            self.load_tile_types()?;
        }
        Ok(&self.tile_types)
    }

    pub fn overworld_area_assets(&mut self) -> Result<Vec<OverworldAreaAssets>> {
        if self.palettes.is_empty() {
            self.load_palettes()?;
        }
        if self.tiles8.is_empty() {
            self.load_graphics()?;
        }
        if self.map_parents.is_empty() {
            self.load_map_parents();
        }
        if self.map_palettes.is_empty() {
            self.load_map_palettes()?;
        }
        if self.map_gfx.is_empty() {
            self.load_map_gfx()?;
        }

        let (entrances, pit_entrances) = self.load_overworld_entrances()?;
        let mut special_transitions = vec![Vec::new(); 0xa0];
        for (area, offset, special_area, direction) in SPECIAL_TRANSITIONS {
            special_transitions[area].push(OverworldSpecialTransition {
                map16_offset: offset,
                special_area: if area >= 0x80 { 0 } else { special_area },
                direction,
            });
        }
        let mut assets = Vec::with_capacity(self.map_gfx.len());
        for area in 0..self.map_gfx.len() {
            let mut area_assets =
                self.encode_overworld_area_assets(&self.map_gfx[area], &self.map_palettes[area])?;
            let track = self.build_overworld_animation_track(area);
            area_assets.animation_tracks.push(track);
            area_assets.sprite_variants = self.overworld_sprite_variants(area)?;
            area_assets.entrances = entrances[area].clone();
            area_assets.pit_entrances = pit_entrances[area].clone();
            area_assets.special_transitions = special_transitions[area].clone();
            assets.push(area_assets);
        }
        Ok(assets)
    }

    /// Overworld entrances by area, as the Main layer defines them: doors from the entrance
    /// tables, with the exits of the rooms they lead to, and pits from the pit tables. A pit's
    /// tiles are where the fall moves Link before the lookup, 16 pixels above the top of the
    /// screen, so they lie about half a screen above the hole; vanilla lists several when Link
    /// can fall with the camera in different rows.
    pub fn load_entrances(&self) -> Result<Vec<Vec<Entrance>>> {
        let (doors, pits) = self.load_overworld_entrances()?;
        // Each trigger as (area, Map16 offset, destination, kind, direction).
        let mut triggers = Vec::new();
        for (area, area_doors) in doors.iter().enumerate() {
            for door in area_doors {
                let destination = u16::from(door.entrance_id);
                triggers.push((
                    area,
                    door.map16_offset,
                    destination,
                    EntranceKind::Door,
                    None,
                ));
            }
        }
        for (area, area_pits) in pits.iter().enumerate() {
            for pit in area_pits {
                let destination = u16::from(pit.entrance_id);
                triggers.push((area, pit.map16_offset, destination, EntranceKind::Pit, None));
            }
        }
        for (area, offset, special_area, direction) in SPECIAL_TRANSITIONS {
            let kind = if area >= 0x80 {
                EntranceKind::Return
            } else {
                EntranceKind::Special
            };
            let direction = match direction {
                0x08 => Direction::Up,
                0x04 => Direction::Down,
                0x02 => Direction::Left,
                _ => Direction::Right,
            };
            triggers.push((area, offset, special_area, kind, Some(direction)));
        }
        let mut entrances: Vec<Vec<Entrance>> = vec![Vec::new(); 0xa0];
        for (area, offset, destination, kind, direction) in triggers {
            let tile = [(offset % 0x80 / 2) as u8, (offset / 0x80) as u8];
            let mut found = false;
            for entrance in &mut entrances[area] {
                if entrance.destination == destination {
                    let tiles = entrance.tiles.as_mut().unwrap();
                    if !tiles.contains(&tile) {
                        tiles.push(tile);
                    }
                    found = true;
                }
            }
            if !found {
                entrances[area].push(Entrance {
                    destination,
                    kind: Some(kind),
                    tiles: Some(vec![tile]),
                    exit_offset: None,
                    door: None,
                    direction,
                    removed: false,
                });
            }
        }
        for (area, area_entrances) in entrances.iter_mut().enumerate() {
            for entrance in area_entrances {
                if entrance.kind == Some(EntranceKind::Door) {
                    (entrance.exit_offset, entrance.door) = self.load_exit(area, entrance)?;
                }
            }
        }
        for area_entrances in &mut entrances {
            area_entrances.sort_by_key(|entrance| entrance.destination);
        }
        Ok(entrances)
    }

    /// The vanilla overworld secrets by area ID, as entries of a layer.
    pub fn load_secrets(&self) -> Result<Vec<Vec<Secret>>> {
        let mut secrets = vec![Vec::new(); 0xa0];
        for (area, area_secrets) in secrets.iter_mut().enumerate().take(0x80) {
            if usize::from(self.map_parents[area]) != area {
                continue;
            }
            let pointer = self
                .rom
                .read_u16((SnesAddr(0x1bc2f9) + area as u32 * 2).to_pc())?;
            let mut address = SnesAddr::from_bank_offset(0x1b, pointer);
            loop {
                let offset = self.rom.read_u16(address.to_pc())?;
                if offset == 0xffff {
                    break;
                }
                let id = self.rom.read_u8((address + 2).to_pc())?;
                address = address + 3;
                // The game ignores bit 15.
                let offset = offset & 0x7fff;
                let Some(kind) = SecretKind::ALL.into_iter().find(|&kind| kind as u8 == id) else {
                    bail!("unknown secret ID ${id:02X} in area ${area:02X}");
                };
                area_secrets.push(Secret {
                    tile: [(offset % 0x80 / 2) as u8, (offset / 0x80) as u8],
                    kind,
                });
            }
            area_secrets.sort_by_key(|secret| secret.tile);
        }
        Ok(secrets)
    }

    /// The vanilla overworld sprites by area ID, as a layer's `sprites` and `sprites_after_agahnim`.
    #[allow(clippy::type_complexity)]
    pub fn load_sprites(&self) -> Result<Vec<(Vec<Sprite>, Option<Vec<Sprite>>)>> {
        let mut sprites = vec![(Vec::new(), None); 0xa0];
        for (area, (area_sprites, after_agahnim)) in sprites.iter_mut().enumerate().take(0x90) {
            if usize::from(self.map_parents[area]) != area {
                continue;
            }
            // The table for the time before Zelda's rescue is not used, as the randomizer starts
            // after it.
            *area_sprites = self.load_sprite_list(SnesAddr(0x09c901), area)?;
            let later_sprites = self.load_sprite_list(SnesAddr(0x09ca21), area)?;
            if later_sprites != *area_sprites {
                *after_agahnim = Some(later_sprites);
            }
        }
        Ok(sprites)
    }

    fn load_sprite_list(&self, pointer_table: SnesAddr, area: usize) -> Result<Vec<Sprite>> {
        let pointer = self
            .rom
            .read_u16((pointer_table + area as u32 * 2).to_pc())?;
        let mut address = SnesAddr::from_bank_offset(0x09, pointer);
        let mut sprites = Vec::new();
        loop {
            let y = self.rom.read_u8(address.to_pc())?;
            if y == 0xff {
                break;
            }
            let x = self.rom.read_u8((address + 1).to_pc())?;
            let id = self.rom.read_u8((address + 2).to_pc())?;
            address = address + 3;
            let Some(kind) = SpriteKind::ALL.into_iter().find(|&kind| kind as u8 == id) else {
                bail!("unknown sprite ID ${id:02X} in area ${area:02X}");
            };
            sprites.push(Sprite { tile: [x, y], kind });
        }
        sprites.sort_by_key(|sprite| sprite.tile);
        Ok(sprites)
    }

    /// Link's position on leaving through a door, relative to the top-left of its tiles, and the
    /// door drawn opened. Both come from the exit record of the room the door leads to. Rooms
    /// `$0100-$017F` other than Link's house return to where Link entered instead, and their
    /// door comes from the entrance's `EntranceData` door word.
    fn load_exit(
        &self,
        area: usize,
        entrance: &Entrance,
    ) -> Result<(Option<[i16; 2]>, Option<DoorKind>)> {
        let room = self
            .rom
            .read_u16((SnesAddr(0x02c577) + u32::from(entrance.destination) * 2).to_pc())?;
        if room >= 0x100 && room != 0x104 {
            let word = self
                .rom
                .read_u16((SnesAddr(0x02d488) + u32::from(entrance.destination) * 2).to_pc())?;
            let door = if word == 0 || word == 0xffff {
                None
            } else if word & 0x8000 != 0 {
                Some(DoorKind::Bombable)
            } else {
                Some(DoorKind::Wooden)
            };
            return Ok((None, door));
        }
        let mut corner = [u8::MAX; 2];
        for tile in entrance.tiles.as_ref().unwrap() {
            corner[0] = corner[0].min(tile[0]);
            corner[1] = corner[1].min(tile[1]);
        }
        let origin = [(area % 8) * 0x200, (area % 0x40 / 8) * 0x200];
        for index in 0..79 {
            if self
                .rom
                .read_u16((SnesAddr(0x02daee) + index * 2).to_pc())?
                != room
                || usize::from(self.rom.read_u8((SnesAddr(0x02db8c) + index).to_pc())?) != area
            {
                continue;
            }
            let y = self
                .rom
                .read_u16((SnesAddr(0x02ddb5) + index * 2).to_pc())?;
            let x = self
                .rom
                .read_u16((SnesAddr(0x02de53) + index * 2).to_pc())?;
            let graphic = self
                .rom
                .read_u16((SnesAddr(0x02e0cb) + index * 2).to_pc())?;
            let location = self
                .rom
                .read_u16((SnesAddr(0x02e169) + index * 2).to_pc())?;
            let door = if location & 0x8000 != 0 {
                Some(DoorKind::Castle)
            } else if location != 0 {
                Some(DoorKind::Sanctuary)
            } else if graphic != 0 {
                Some(DoorKind::Wooden)
            } else {
                None
            };
            let offset = [
                (usize::from(x) - origin[0]) as i16 - i16::from(corner[0]) * 16,
                (usize::from(y) - origin[1]) as i16 - i16::from(corner[1]) * 16,
            ];
            return Ok((Some(offset), door));
        }
        Ok((None, None))
    }

    #[allow(clippy::type_complexity)]
    pub fn load_overworld_entrances(
        &self,
    ) -> Result<(Vec<Vec<OverworldEntrance>>, Vec<Vec<OverworldPitEntrance>>)> {
        let mut entrances = vec![Vec::new(); 0xa0];
        for index in (0..129).rev() {
            let area = usize::from(
                self.rom
                    .read_u16((SnesAddr(0x1bb96f) + u32::try_from(index * 2)?).to_pc())?,
            );
            let entrance_id = self
                .rom
                .read_u8((SnesAddr(0x1bbb73) + u32::try_from(index)?).to_pc())?;
            entrances[area].push(OverworldEntrance {
                map16_offset: self
                    .rom
                    .read_u16((SnesAddr(0x1bba71) + u32::try_from(index * 2)?).to_pc())?,
                entrance_id,
                allows_frog_dwarf: allows_frog_dwarf(entrance_id),
            });
        }

        let mut pit_entrances = vec![Vec::new(); 0xa0];
        for index in (0..19).rev() {
            let area = usize::from(
                self.rom
                    .read_u16((SnesAddr(0x1bb826) + u32::try_from(index * 2)?).to_pc())?,
            );
            pit_entrances[area].push(OverworldPitEntrance {
                map16_offset: self
                    .rom
                    .read_u16((SnesAddr(0x1bb800) + u32::try_from(index * 2)?).to_pc())?,
                entrance_id: self
                    .rom
                    .read_u8((SnesAddr(0x1bb84c) + u32::try_from(index)?).to_pc())?,
            });
        }
        Ok((entrances, pit_entrances))
    }

    pub fn credits_overworld_assets(
        &mut self,
        areas: &[OverworldAreaAssets],
    ) -> Result<Vec<(u8, OverworldAreaAssets)>> {
        let sprite_sets = [
            0x28, 0x46, 0x27, 0x2e, 0x2b, 0x2b, 0x0e, 0x2c, 0x1a, 0x29, 0x47, 0x28, 0x27, 0x28,
            0x2a, 0x28,
        ];
        let mut credits = Vec::new();
        for (scene, area) in CREDITS_SCENE_AREAS.into_iter().enumerate() {
            if let Some(area) = area {
                let mut assets = areas[usize::from(area)].clone();
                assets.sprite_variants = vec![self.sprite_variant(0xff, sprite_sets[scene])?];
                credits.push((u8::try_from(scene)?, assets));
            }
        }
        Ok(credits)
    }

    pub fn overworld_sprite_seed(&mut self) -> Result<OverworldSpriteVariant> {
        let rows = self.sprite_sheet_rows(0x46)?.clone();
        Ok(OverworldSpriteVariant {
            max_game_state: 0xff,
            character_rows: (0..4)
                .flat_map(|slot| {
                    rows.iter()
                        .cloned()
                        .enumerate()
                        .map(move |(row, data)| (0x50 + slot * 4 + row as u8, data))
                })
                .collect(),
        })
    }

    pub fn credits_cool_background_assets(&mut self) -> Result<OverworldAreaAssets> {
        if self.palettes.is_empty() {
            self.load_palettes()?;
        }
        if self.tiles8.is_empty() {
            self.load_graphics()?;
        }
        if self.map_parents.is_empty() {
            self.load_map_parents();
        }
        if self.map_palettes.is_empty() {
            self.load_map_palettes()?;
        }
        if self.map_gfx.is_empty() {
            self.load_map_gfx()?;
        }

        let area = 0x5b;
        let ordinary = &self.map_palettes[area];
        let palettes = MapPalettes {
            main: ordinary.main,
            aux1: ordinary.aux1,
            aux2: 3,
            animated: ordinary.animated,
            transition_groups: [false; 2],
        };
        let mut assets = self.encode_overworld_area_assets(&self.map_gfx[area], &palettes)?;
        let track = self.build_overworld_animation_track(area);
        assets.animation_tracks.push(track);
        assets.sprite_variants = vec![self.sprite_variant(0xff, 0x2d)?];
        Ok(assets)
    }

    fn build_overworld_animation_track(&self, area: usize) -> OverworldAnimationTrack {
        let first_sheet = if matches!(area & 0x3f, 0x03 | 0x05 | 0x07) {
            0x58
        } else {
            0x5a
        };
        let mut frames = Vec::with_capacity(3);
        for frame in 0..3 {
            let mut rows = Vec::with_capacity(2);
            for row_index in 0..2 {
                let mut row = [0; 512];
                for tile_index in 0..16 {
                    let index = frame * 32 + row_index * 16 + tile_index;
                    let sheet = first_sheet + index / 64;
                    let tile = &self.tiles8[sheet * 64 + index % 64];
                    row[tile_index * 32..tile_index * 32 + 32]
                        .copy_from_slice(&encode_4bpp_tile(tile, false));
                }
                rows.push(row);
            }
            frames.push(rows);
        }
        OverworldAnimationTrack {
            destination_rows: vec![28, 29],
            frames,
            frame_hold: 9,
            phase_offset: 0,
        }
    }

    fn encode_overworld_area_assets(
        &self,
        gfx: &[u8; 8],
        palettes: &MapPalettes,
    ) -> Result<OverworldAreaAssets> {
        let mut character_rows = Vec::with_capacity(32);
        for (slot, &sheet) in gfx.iter().enumerate() {
            let right_palette = matches!(slot, 0 | 3 | 4 | 5);
            let start = usize::from(sheet) * 64;
            ensure!(
                start + 64 <= self.tiles8.len(),
                "overworld graphics sheet {sheet:02X} is unavailable"
            );
            let tiles = &self.tiles8[start..start + 64];
            for tiles in tiles.as_chunks::<16>().0 {
                let mut row = [0; 512];
                for (tile, output) in tiles.iter().zip(row.as_chunks_mut::<32>().0) {
                    *output = encode_4bpp_tile(tile, right_palette);
                }
                character_rows.push(row);
            }
        }

        let mut palette_rows = vec![[0; 32]; 6];
        let main = 2 + usize::from(palettes.main) * 5;
        for (row, palette) in palette_rows[..5]
            .iter_mut()
            .zip(&self.palettes[main..main + 5])
        {
            encode_palette_half(palette, &mut row[..16]);
        }

        let aux1 = 32 + usize::from(palettes.aux1) * 3;
        for (row, palette) in palette_rows[..3]
            .iter_mut()
            .zip(&self.palettes[aux1..aux1 + 3])
        {
            encode_palette_half(palette, &mut row[16..]);
        }

        let aux2 = 32 + usize::from(palettes.aux2) * 3;
        for (row, palette) in palette_rows[3..]
            .iter_mut()
            .zip(&self.palettes[aux2..aux2 + 3])
        {
            encode_palette_half(palette, &mut row[16..]);
        }

        let animated = 92 + usize::from(palettes.animated);
        encode_palette_half(&self.palettes[animated], &mut palette_rows[5][..16]);

        let mut transition_palette_ranges = Vec::new();
        for (group, load) in palettes.transition_groups.into_iter().enumerate() {
            if load {
                transition_palette_ranges.push(OverworldPaletteRange {
                    start_color: (2 + group * 3) as u8 * 16,
                    color_count: 48,
                });
            }
        }

        Ok(OverworldAreaAssets {
            palette_rows,
            character_rows,
            transition_palette_ranges,
            animation_tracks: Vec::new(),
            sprite_variants: Vec::new(),
            entrances: Vec::new(),
            pit_entrances: Vec::new(),
            special_transitions: Vec::new(),
            secrets: Vec::new(),
            sprites: Vec::new(),
            sprites_after_agahnim: Vec::new(),
            background: OverworldBackgroundSettings::VANILLA,
        })
    }

    fn overworld_sprite_variants(&mut self, area: usize) -> Result<Vec<OverworldSpriteVariant>> {
        let parent = usize::from(self.map_parents[area]);
        let variants = if area < 0x40 {
            // Three Light World progress blocks followed by the fixed Dark World block.
            [(0x01, area), (0x02, 0x40 + area), (0xff, 0x80 + area)]
                .into_iter()
                .map(|(max_state, index)| {
                    let set = self
                        .rom
                        .read_u8((self.constants.sprite_sets_addr + index as u32).to_pc())?;
                    self.sprite_variant(max_state, set)
                })
                .collect::<Result<Vec<_>>>()?
        } else if area < 0x80 {
            let set = self
                .rom
                .read_u8((self.constants.sprite_sets_addr + 0xc0 + (area - 0x40) as u32).to_pc())?;
            vec![self.sprite_variant(0xff, set)?]
        } else if parent == 0x88 {
            // Triforce's $0AA3=$7D row names raw common sheet $08, which its
            // later dedicated loader installs outside the area-dependent slots.
            vec![OverworldSpriteVariant {
                max_game_state: 0xff,
                character_rows: Vec::new(),
            }]
        } else {
            let set = self.rom.read_u8(
                (self.constants.special_sprite_sets_addr + (area - 0x80) as u32).to_pc(),
            )?;
            vec![self.sprite_variant(0xff, set)?]
        };

        let mut merged: Vec<OverworldSpriteVariant> = Vec::new();
        for variant in variants {
            if let Some(previous) = merged.last_mut()
                && previous.character_rows == variant.character_rows
            {
                previous.max_game_state = variant.max_game_state;
            } else {
                merged.push(variant);
            }
        }
        Ok(merged)
    }

    fn sprite_variant(&mut self, max_game_state: u8, set: u8) -> Result<OverworldSpriteVariant> {
        let mut character_rows = Vec::new();
        for slot in 0..4 {
            let sheet = self.rom.read_u8(
                (self.constants.sprite_sheet_sets_addr + u32::from(set) * 4 + u32::try_from(slot)?)
                    .to_pc(),
            )?;
            if sheet == 0 {
                continue;
            }
            for (row, data) in self
                .sprite_sheet_rows(sheet)?
                .clone()
                .into_iter()
                .enumerate()
            {
                character_rows.push((0x50 + slot as u8 * 4 + row as u8, data));
            }
        }
        Ok(OverworldSpriteVariant {
            max_game_state,
            character_rows,
        })
    }

    /// Convert graphics IDs $00-$38 to four 4bpp tiles in native item-buffer order.
    pub(crate) fn read_item_graphics(&self) -> Result<Vec<u8>> {
        let mut sheets = Vec::new();
        for sheet in 0x5A..=0x5D {
            sheets.push(self.read_sprite_graphics_sheet(sheet)?);
        }
        let mut graphics = Vec::with_capacity(0x39 * 128);
        for id in 0..0x39 {
            let upper_sheet = if id == 0x23 || id >= 0x37 {
                3
            } else if id == 0x0C || id >= 0x24 {
                2
            } else {
                1
            };
            let offset = self.rom.read_u16((SnesAddr(0x00D4A9) + id * 2).to_pc())? as usize;
            for row in [0, 0x180] {
                let mut source = offset + row;
                for _ in 0..2 {
                    let sheet = if source < 0x600 { 0 } else { upper_sheet };
                    let tile = source % 0x600 / 24;
                    graphics.extend_from_slice(&encode_4bpp_tile(&sheets[sheet][tile], true));
                    source += 24;
                    // The native converter skips a sprite row when the tile pair wraps.
                    if source & 0x78 == 0 {
                        source += 0x180;
                    }
                }
            }
        }
        Ok(graphics)
    }

    /// Return the decompressed data of a sprite graphics sheet.
    pub(crate) fn read_sprite_sheet_data(&self, sheet: u8) -> Result<Vec<u8>> {
        let bank = self
            .rom
            .read_u8((self.constants.sprite_gfx_bank_addr + u32::from(sheet)).to_pc())?;
        let high = self
            .rom
            .read_u8((self.constants.sprite_gfx_high_addr + u32::from(sheet)).to_pc())?;
        let low = self
            .rom
            .read_u8((self.constants.sprite_gfx_low_addr + u32::from(sheet)).to_pc())?;
        decompress(
            &self.rom,
            SnesAddr::from_le_bytes([low, high, bank]).to_pc(),
            false,
        )
    }

    fn read_sprite_graphics_sheet(&self, sheet: u8) -> Result<Vec<[[u8; 8]; 8]>> {
        let data = self.read_sprite_sheet_data(sheet)?;
        ensure!(
            data.len() == 0x600,
            "unexpected sprite graphics sheet {sheet:02X} length: {}",
            data.len()
        );
        Ok(decode_3bpp_tiles(&data))
    }

    fn sprite_sheet_rows(&mut self, sheet: u8) -> Result<&Vec<[u8; 512]>> {
        if !self.sprite_character_rows.contains_key(&sheet) {
            let tiles = self.read_sprite_graphics_sheet(sheet)?;
            let right_palette = matches!(sheet, 0x52 | 0x53 | 0x5a | 0x5b | 0x5c | 0x5e | 0x5f);
            let mut rows = Vec::with_capacity(4);
            for tiles in tiles.as_chunks::<16>().0 {
                let mut row = [0; 512];
                for (tile, output) in tiles.iter().zip(row.as_chunks_mut::<32>().0) {
                    *output = encode_4bpp_tile(tile, right_palette);
                }
                rows.push(row);
            }
            self.sprite_character_rows.insert(sheet, rows);
        }
        Ok(&self.sprite_character_rows[&sheet])
    }

    fn load_palette(&self, addr: PcAddr, size: usize) -> Result<[ColorRgb; 16]> {
        let mut colors = [[0, 0, 0]; 16];
        for i in 0..size {
            let color = self.rom.read_u16(addr + i as u32 * 2)?;
            colors[i + 1] = [
                (color & 31) as u8,
                ((color >> 5) & 31) as u8,
                ((color >> 10) & 31) as u8,
            ];
        }
        Ok(colors)
    }

    fn load_palettes(&mut self) -> Result<()> {
        for (base, count, rows, size) in [
            (self.constants.hud_palettes_addr, 1, 2, 15),
            (self.constants.main_palettes_addr, 6, 5, 7),
            (self.constants.aux_palettes_addr, 20, 3, 7),
            (self.constants.animated_palettes_addr, 14, 1, 7),
        ] {
            let base = base.to_pc();
            for i in 0..count {
                for j in 0..rows {
                    self.palettes.push(
                        self.load_palette(base + ((i * rows + j) * size) * 2, size as usize)?,
                    );
                }
            }
        }
        Ok(())
    }

    pub fn read_background_graphics_sheet(&self, sheet: u8) -> Result<Vec<[[u8; 8]; 8]>> {
        let gfx_bank = self.rom.read_u16(self.constants.gfx_bank_addr.to_pc())?;
        let gfx_high = self.rom.read_u16(self.constants.gfx_high_addr.to_pc())?;
        let gfx_low = self.rom.read_u16(self.constants.gfx_low_addr.to_pc())?;

        let bank = self
            .rom
            .read_u8(SnesAddr::from_bank_offset(0, gfx_bank + u16::from(sheet)).to_pc())?;
        let high = self
            .rom
            .read_u8(SnesAddr::from_bank_offset(0, gfx_high + u16::from(sheet)).to_pc())?;
        let low = self
            .rom
            .read_u8(SnesAddr::from_bank_offset(0, gfx_low + u16::from(sheet)).to_pc())?;
        let data = decompress(
            &self.rom,
            SnesAddr::from_le_bytes([low, high, bank]).to_pc(),
            false,
        )?;
        let expected_len = if sheet <= 0x70 { 0x600 } else { 0x800 };
        ensure!(
            data.len() == expected_len,
            "unexpected graphics sheet {sheet:02X} length: {}",
            data.len()
        );
        Ok(decode_3bpp_tiles(&data))
    }

    fn load_graphics(&mut self) -> Result<()> {
        // Map graphics select sheets through $72. The last two deliberately
        // pass 4bpp sprite data through vanilla's background conversion.
        for sheet in 0..=0x72 {
            let tiles = self.read_background_graphics_sheet(sheet)?;
            self.tiles8.extend(tiles);
        }
        Ok(())
    }

    fn load_16x16_tiles(&mut self) -> Result<()> {
        for i in 0..self.constants.tiles16_cnt {
            let addr = self.constants.tiles16_addr + i * 8;
            self.tiles16.push([
                Tile8::from_vram_tilemap_word(self.rom.read_u16(addr.to_pc())?),
                Tile8::from_vram_tilemap_word(self.rom.read_u16((addr + 2).to_pc())?),
                Tile8::from_vram_tilemap_word(self.rom.read_u16((addr + 4).to_pc())?),
                Tile8::from_vram_tilemap_word(self.rom.read_u16((addr + 6).to_pc())?),
            ]);
        }
        Ok(())
    }

    fn load_32x32_tiles(&mut self) -> Result<()> {
        let bases: [PcAddr; 4] = [
            self.constants.tiles32_tl_addr.to_pc(),
            self.constants.tiles32_tr_addr.to_pc(),
            self.constants.tiles32_bl_addr.to_pc(),
            self.constants.tiles32_br_addr.to_pc(),
        ];
        let mut offset = 0;
        let size = self.constants.tiles32_cnt * 6 / 4;
        while offset < size {
            for i in 0..4 {
                let mut quadrants = [0; 4];
                for (quadrant, base) in bases.into_iter().enumerate() {
                    let addr = base + offset;
                    quadrants[quadrant] = match i {
                        0 => {
                            self.rom.read_u8(addr)? as u16
                                | (self.rom.read_u8(addr + 4)? as u16 & 0xf0) << 4
                        }
                        1 => {
                            self.rom.read_u8(addr + 1)? as u16
                                | (self.rom.read_u8(addr + 4)? as u16 & 0x0f) << 8
                        }
                        2 => {
                            self.rom.read_u8(addr + 2)? as u16
                                | (self.rom.read_u8(addr + 5)? as u16 & 0xf0) << 4
                        }
                        3 => {
                            self.rom.read_u8(addr + 3)? as u16
                                | (self.rom.read_u8(addr + 5)? as u16 & 0x0f) << 8
                        }
                        _ => unreachable!(),
                    };
                }
                self.tiles32.push(quadrants);
            }
            offset += 6;
        }
        Ok(())
    }

    fn load_map_tiles(&mut self) -> Result<()> {
        for i in 0..self.constants.map_cnt {
            let high_pointer = self
                .rom
                .read_snes_addr((self.constants.map_high_addr + i * 3).to_pc())?;
            let low_pointer = self
                .rom
                .read_snes_addr((self.constants.map_low_addr + i * 3).to_pc())?;
            let high = decompress(&self.rom, high_pointer.to_pc(), true)?;
            let low = decompress(&self.rom, low_pointer.to_pc(), true)?;
            ensure!(high.len() == 256 && low.len() == 256);

            let mut block = [[0; 16]; 16];
            for (y, row) in block.iter_mut().enumerate() {
                for (x, tile) in row.iter_mut().enumerate() {
                    let index = y * 16 + x;
                    let value = u16::from_be_bytes([high[index], low[index]]);
                    *tile = if u32::from(value) < self.constants.tiles32_cnt {
                        value
                    } else {
                        0
                    };
                }
            }
            self.map_pointers.push((high_pointer, low_pointer));
            self.map_tiles.push(block);
        }
        Ok(())
    }

    fn load_map_parents(&mut self) {
        let mut parents: Vec<MapIdx> = (0..self.constants.map_cnt as MapIdx).collect();
        for i in [0, 3, 5, 24, 27, 30, 48, 53] {
            for j in [0, 64] {
                parents[i + j + 1] = (i + j) as MapIdx;
                parents[i + j + 8] = (i + j) as MapIdx;
                parents[i + j + 9] = (i + j) as MapIdx;
            }
        }
        parents[130] = 129;
        parents[137] = 129;
        parents[138] = 129;
        self.map_parents = parents;
    }

    fn load_map_palettes(&mut self) -> Result<()> {
        for i in 0..self.constants.map_cnt as usize {
            let parent = self.map_parents[i];
            let main = if let Some(addr) = self.constants.custom_map_main_pal_set_addr {
                self.rom.read_u8((addr + u32::from(parent)).to_pc())?
            } else {
                match i {
                    3 | 5 | 7 => 2,
                    0..0x40 => 0,
                    0x43 | 0x45 | 0x47 => 3,
                    0x40..0x80 => 1,
                    0x88 => 4,
                    0x80..0xa0 => 0,
                    _ => unreachable!(),
                }
            };
            let palette_set = if i == 0x88 {
                0x0e
            } else if parent >= 0x80 {
                self.rom.read_u8(
                    (self.constants.special_map_pal_set_addr + u32::from(parent - 0x80)).to_pc(),
                )?
            } else {
                self.rom
                    .read_u8((self.constants.map_aux_pal_set_addr + u32::from(parent)).to_pc())?
            };
            let addr = self.constants.pal_set_addr + u32::from(palette_set) * 4;
            let mut aux1 = self.rom.read_u8(addr.to_pc())?;
            let mut aux2 = self.rom.read_u8((addr + 1).to_pc())?;
            let mut animated = self.rom.read_u8((addr + 2).to_pc())?;
            let transition_groups = [aux1 != 0xff, aux2 != 0xff];
            if aux1 >= 20 {
                aux1 = 0;
            }
            if aux2 >= 20 {
                aux2 = 0;
            }
            if animated >= 14 {
                animated = 0;
            }
            self.map_palettes.push(MapPalettes {
                main,
                aux1,
                aux2,
                animated,
                transition_groups,
            });
        }
        Ok(())
    }

    fn load_map_gfx(&mut self) -> Result<()> {
        for i in 0..self.constants.map_cnt as usize {
            let parent = self.map_parents[i];
            let global = match parent {
                0x40..0x80 => 0x21,
                0x88 => 0x24,
                _ => 0x20,
            };
            let mut gfx: Vec<u8> = self
                .rom
                .read_n((self.constants.global_gfx_set_addr + global * 8).to_pc(), 8)?
                .to_owned();
            if let Some(addr) = self.constants.custom_gfx_set_addr {
                let local = self.rom.read_n((addr + u32::from(parent) * 8).to_pc(), 8)?;
                for i in 0..8 {
                    if local[i] != 0xff {
                        gfx[i] = local[i];
                    }
                }
            } else {
                let local = match parent {
                    0x88 => 81,
                    0x80.. => self.rom.read_u8(
                        (self.constants.special_gfx_set_addr + u32::from(parent - 0x80)).to_pc(),
                    )?,
                    _ => self
                        .rom
                        .read_u8((self.constants.map_gfx_set_addr + u32::from(parent)).to_pc())?,
                };
                let local = self.rom.read_n(
                    (self.constants.local_gfx_set_addr + u32::from(local) * 4).to_pc(),
                    4,
                )?;
                for j in 0..4 {
                    if local[j] != 0 {
                        gfx[3 + j] = local[j];
                    }
                }
            }
            self.map_gfx.push(gfx.try_into().unwrap());
        }
        Ok(())
    }

    fn load_tile_types(&mut self) -> Result<()> {
        self.tile_types = self
            .rom
            .read_n(self.constants.tile_types.to_pc(), 512)?
            .to_owned();
        Ok(())
    }
}

fn encode_palette_half(palette: &[ColorRgb; 16], output: &mut [u8]) {
    for (&color, output) in palette[1..8].iter().zip(output[2..].as_chunks_mut::<2>().0) {
        *output = encode_bgr555(color).to_le_bytes();
    }
}

fn decompress(rom: &Rom, mut addr: PcAddr, big_endian_offset: bool) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let byte = rom.read_u8(addr)? as isize;
        addr += 1;
        if byte == 0xff {
            return Ok(out);
        }
        let mut block_type = byte >> 5;
        let size;
        if block_type != 7 {
            size = ((byte & 0x1f) + 1) as usize;
        } else {
            size = (((byte & 3) << 8 | rom.read_u8(addr)? as isize) + 1) as usize;
            addr += 1;
            block_type = byte >> 2 & 7;
        }

        match block_type {
            0 => {
                out.extend(rom.read_n(addr, size)?);
                addr += size as u32;
            }
            1 => {
                let value = rom.read_u8(addr)?;
                addr += 1;
                out.resize(out.len() + size, value);
            }
            2 => {
                let values = [rom.read_u8(addr)?, rom.read_u8(addr + 1)?];
                addr += 2;
                out.extend((0..size).map(|i| values[i % 2]));
            }
            3 => {
                let value = rom.read_u8(addr)?;
                addr += 1;
                out.extend((0..size).map(|i| value.wrapping_add(i as u8)));
            }
            4 => {
                let offset = if big_endian_offset {
                    usize::from(rom.read_u8(addr)?) << 8 | usize::from(rom.read_u8(addr + 1)?)
                } else {
                    usize::from(rom.read_u16(addr)?)
                };
                ensure!(offset < out.len(), "invalid compressed-data back-reference");
                addr += 2;
                for i in offset..offset + size {
                    out.push(out[i]);
                }
            }
            _ => bail!("Unexpected/impossible block type: {block_type}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decompresses_map_data() {
        let rom = Rom::new(vec![
            0x02, 1, 2, 3, 0x21, 4, 0x43, 0xaa, 0xbb, 0x62, 0x10, 0x83, 0, 2, 0xff,
        ]);
        assert_eq!(
            decompress(&rom, PcAddr(0), true).unwrap(),
            [
                1, 2, 3, 4, 4, 0xaa, 0xbb, 0xaa, 0xbb, 0x10, 0x11, 0x12, 3, 4, 4, 0xaa
            ]
        );
    }

    #[test]
    fn flat_map16_preserves_screen_aliases() {
        let map_pointers = (0..160)
            .map(|screen| {
                let map = SnesAddr(0x808000) + screen % 124;
                (map, map)
            })
            .collect();
        let mut importer = Importer {
            constants: Constants::jp(),
            rom: Rom::new(Vec::new()),
            palettes: Vec::new(),
            tiles8: Vec::new(),
            tiles16: Vec::new(),
            tiles32: vec![[1, 2, 3, 4]],
            map_tiles: vec![[[0; 16]; 16]; 160],
            map_pointers,
            map_parents: Vec::new(),
            map_palettes: Vec::new(),
            map_gfx: Vec::new(),
            sprite_character_rows: HashMap::new(),
            tile_types: Vec::new(),
        };

        let flat = importer.flat_map16(0xb8).unwrap();

        assert_eq!(flat.maps.len(), 124 * 2048);
        assert_eq!(&flat.screen_pointers[..3], &[0x00, 0x80, 0xb8]);
        assert_eq!(&flat.screen_pointers[123 * 3..124 * 3], &[0x00, 0xD8, 0xbf]);
        assert_eq!(&flat.screen_pointers[124 * 3..125 * 3], &[0x00, 0x80, 0xb8]);
    }

    #[test]
    fn tile8_vram_word_round_trips() {
        for word in 0..=u16::MAX {
            assert_eq!(
                Tile8::from_vram_tilemap_word(word).to_vram_tilemap_word(),
                word
            );
        }
    }
}
