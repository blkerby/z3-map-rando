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
