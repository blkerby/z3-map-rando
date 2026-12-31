use anyhow::{Context, Result};
use common_types::{ItemKind, ItemLocationId, ItemTier, SourceRoomId};
use serde::Deserialize;
use std::{fs, path::Path};

/// Source item entries without a randomizer location. The second items of the
/// Waterfall of Wishing and Pyramid fairies are replaced by one upgrade per fairy.
pub const RETIRED_ITEM_LOCATIONS: [ItemLocationId; 2] = [
    ItemLocationId {
        room_id: SourceRoomId(52),
        item_id: 2,
    },
    ItemLocationId {
        room_id: SourceRoomId(109),
        item_id: 2,
    },
];

/// Item locations collected in the Light World that count as Dark World checks, since their quests
/// begin there. The overworld progress screen lists them on its Dark World page.
pub const DARK_WORLD_QUEST_LOCATIONS: [ItemLocationId; 2] = [
    // Purple Chest
    ItemLocationId {
        room_id: SourceRoomId(37),
        item_id: 1,
    },
    // Rescue Dwarf
    ItemLocationId {
        room_id: SourceRoomId(91),
        item_id: 1,
    },
];

/// A record of the randomizer's item definitions (`items` in catalog-build.toml).
#[derive(Deserialize)]
pub struct ItemRecord {
    /// The item kind, written as its token, e.g. `fire_rod`.
    pub name: ItemKind,
    /// The item's display name.
    pub label: String,
    /// The z3-json-data item name of its receipt, which vanilla locations also use for it; none
    /// for an item unique to the randomizer.
    pub upstream_name: Option<String>,
    /// Further z3-json-data item names that vanilla locations use for it.
    pub other_names: Vec<String>,
    /// The placement tier; none for prizes.
    pub tier: Option<ItemTier>,
}

pub fn read_item_records(path: &Path) -> Result<Vec<ItemRecord>> {
    serde_json::from_slice(&fs::read(path)?).with_context(|| format!("reading {}", path.display()))
}

#[derive(Deserialize)]
pub struct PairedKey {
    pub door_id: u32,
    pub simple_item_id: u32,
    pub friendly_sub_areas: Option<Vec<String>>,
    pub bad_sub_areas: Option<Vec<String>>,
}

#[derive(Deserialize)]
pub struct PairedKeyDungeon {
    pub room_id: SourceRoomId,
    pub big_key_friendly_sub_areas: Option<Vec<String>>,
    pub keys: Vec<PairedKey>,
}

pub fn read_paired_keys(path: &Path) -> Result<Vec<PairedKeyDungeon>> {
    crate::z3_json_data::read_source(path)
}

/// The dungeon progress screen's dungeons and item locations, in display order
/// (`dungeon_progress` in catalog-build.toml).
#[derive(Deserialize)]
pub struct DungeonProgressPages {
    pub light: Vec<DungeonProgressEntry>,
    pub dark: Vec<DungeonProgressEntry>,
}

#[derive(Deserialize)]
pub struct DungeonProgressEntry {
    pub room_id: SourceRoomId,
    pub name: String,
    /// Label of the floor of the dungeon's main entrance, such as "B1" or "2F", on which its map
    /// opens when Link is elsewhere.
    pub entrance_floor: String,
    /// Upstream `items[].id` of every location in the room except the boss prize.
    pub item_ids: Vec<u32>,
}

pub fn read_dungeon_progress(path: &Path) -> Result<DungeonProgressPages> {
    crate::z3_json_data::read_source(path)
}

/// Positions of item symbols, locks, and staircase arrows on a dungeon map.
#[derive(Deserialize)]
pub struct DungeonMapEntry {
    pub room_id: SourceRoomId,
    pub items: Vec<DungeonMapItem>,
    pub locks: Vec<DungeonMapLock>,
    pub stairs: Vec<DungeonMapStair>,
}

/// Supertile IDs use the hexadecimal notation of the room data.
#[derive(Deserialize)]
pub struct DungeonMapStair {
    pub supertile: String,
    pub direction: patch_catalog::StairDirection,
    pub door_id: Option<u32>,
    pub position: [i8; 2],
}

/// A location's upstream `items[].id` and the top-left of its symbol's 8×8 OBJ, in pixels from the
/// top-left of its supertile's 32×32 cell. Each location also has a `name` for reading.
#[derive(Deserialize)]
pub struct DungeonMapItem {
    pub item_id: u32,
    pub position: [u8; 2],
}

/// A Small Key door's upstream `lockedDoors[].id` and its symbol's top-left in the same
/// coordinates as items. Locks on the north or west wall can extend outside the cell.
#[derive(Deserialize)]
pub struct DungeonMapLock {
    pub door_id: u32,
    pub position: [i8; 2],
}

pub fn read_dungeon_maps(path: &Path) -> Result<Vec<DungeonMapEntry>> {
    crate::z3_json_data::read_source(path)
}

/// The overworld progress screen's layout (`overworld_progress` in catalog-build.toml): each
/// world's names and the item locations whose symbols follow them. Positions are the tile column
/// and row of the top-left of the name's or symbol's 8×8 cell.
#[derive(Deserialize)]
pub struct OverworldProgressPages {
    pub light: Vec<OverworldProgressEntry>,
    pub dark: Vec<OverworldProgressEntry>,
}

#[derive(Deserialize)]
pub struct OverworldProgressEntry {
    /// Drawn as written, in the small font.
    pub name: String,
    pub position: [u8; 2],
    pub locations: Vec<OverworldProgressLocation>,
}

/// A location's upstream room ID and `items[].id`, and the position of its symbol.
#[derive(Deserialize)]
pub struct OverworldProgressLocation {
    pub room_id: SourceRoomId,
    pub item_id: u32,
    pub position: [u8; 2],
}

pub fn read_overworld_progress(path: &Path) -> Result<OverworldProgressPages> {
    crate::z3_json_data::read_source(path)
}
