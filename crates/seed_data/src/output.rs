use crate::seed_migration::{RENAMED_EDGE_VARIANTS, migrate_items};
use crate::settings_migration::{
    GENERATION_MIGRATIONS, migrate_resolved_settings, migrate_settings_document,
};
use crate::{GenerationSettings, SettingsDocument};
use anyhow::Result;
use common_types::{Item, ItemKind, ItemLocationId, SourceRoomId};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{BufReader, BufWriter, Read, Write};

/// Saved room choices and typed placements allow patching with the current catalogs
/// without the map pool or generation RNG.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SeedData {
    pub metadata: SeedMetadata,
    /// Authoritative resolved settings.
    pub settings: GenerationSettings,
    /// Public sparse document that the resolved settings came from.
    pub settings_document: SettingsDocument,
    /// Child scopes whose preset selection in `settings_document` comes from migration, as the
    /// seed predates them. Set when reading a seed; stored seeds lack it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added_scopes: Vec<String>,
    /// Whether the overworld uses the vanilla layout, with its own connections and edges.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub vanilla_map: bool,
    /// Rooms with any saved choice, in ascending room ID order.
    pub rooms: Vec<RoomData>,
    /// Open borders between adjacent map cells of different rooms; any other border is closed.
    /// Empty for the vanilla layout.
    pub borders: Vec<MapBorder>,
    /// Item locations needed to reach the goal, grouped by progression step in collection order.
    /// Empty when not computed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub progression: Vec<Vec<ItemLocationId>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SeedMetadata {
    /// Compact, human-readable, alphanumeric random name
    pub seed_name: String,
    /// Shared project release version, independent of Cargo package versions.
    pub generator_version: String,
    /// Full source commit hash, if available with a clean working tree.
    pub generator_commit: Option<String>,
    /// SHA-256 of the complete encoded logic catalog, in hexadecimal.
    /// Provenance only; patching does not require this catalog.
    pub logic_catalog_hash: String,
    /// SHA-256 of the complete encoded retiling catalog, in hexadecimal.
    /// Provenance only; patch preparation uses the current catalog, not this version.
    pub retiling_catalog_hash: String,
    /// RNG seed stored as a string to preserve precision in JSON.
    pub rng_seed: String,
    /// Generation timestamp in RFC 3339 UTC format.
    pub generated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoomData {
    pub room_id: SourceRoomId,
    /// Top-left map cell as [x, y], for every overworld room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[u8; 2]>,
    /// Retiling theme, for every overworld room, used in both worlds. Special areas take
    /// their parent room's theme (`common_types::SPECIAL_ROOM_AREAS`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// Final placements of all the room's locations, including empty slots, dungeon items,
    /// prizes, and Great Fairy upgrades.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<ItemPlacement>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemPlacement {
    /// The room's item entry ID, a permanent authored identity.
    pub item_id: u32,
    /// Logical item identity, Nothing for an empty slot, or the assigned door for a Small Key.
    pub item: Item,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MapBorder {
    /// Map cell as [x, y] on the west or north side of the border.
    pub position: [u8; 2],
    pub side: BorderSide,
    pub variant: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BorderSide {
    East,
    South,
}

impl SeedData {
    /// Write compact JSON; storage transports own compression.
    pub fn write(&self, writer: impl Write) -> Result<()> {
        let mut buffered = BufWriter::new(writer);
        serde_json::to_writer(&mut buffered, self)?;
        buffered.flush()?;
        Ok(())
    }

    /// Read the saved-seed JSON format, migrating its settings, retired items, and border variant
    /// names to the current representation.
    pub fn read(reader: impl Read) -> Result<Self> {
        let mut seed: Value = serde_json::from_reader(BufReader::new(reader))?;
        // Before the settings gain the entries by whose absence some items are recognized.
        migrate_items(&mut seed);
        let counts_nothing = seed.pointer("/settings/item_pool/items/nothing").is_some();
        let mut document = seed.get_mut("settings_document").map(Value::take);
        if let Some(settings) = seed.get_mut("settings") {
            let added_scopes =
                migrate_resolved_settings(&GENERATION_MIGRATIONS, settings, document.as_mut());
            if !added_scopes.is_empty() {
                seed["added_scopes"] = added_scopes.into();
            }
        }
        if let Some(mut document) = document {
            migrate_settings_document(&GENERATION_MIGRATIONS, &mut document);
            seed["settings_document"] = document;
        }
        let mut seed: SeedData = serde_json::from_value(seed)?;
        if !counts_nothing {
            // Pools without a Nothing count left the rest of their 160 locations empty. The
            // migrated starting Maps leave the same number for the pool.
            let slot_count = 160;
            let pool = seed.settings.resolve_item_pool(slot_count)?;
            let nothing = slot_count.saturating_sub(pool.values().sum());
            let items = &mut seed.settings.item_pool.items;
            items.insert(ItemKind::Nothing, nothing);
        }
        for border in &mut seed.borders {
            for (old, new) in RENAMED_EDGE_VARIANTS {
                if border.variant == *old {
                    border.variant = (*new).to_owned();
                }
            }
        }
        Ok(seed)
    }
}
