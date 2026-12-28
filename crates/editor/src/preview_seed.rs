//! Seed data for launching the game into an area as the editor previews it.

use anyhow::Result;
use common_types::Item;
use patch_catalog::{CollectedFlag, PatchCatalog};
use preset_catalog::PresetCatalog;
use seed_data::{
    BorderSide, ItemPlacement, MapBorder, RoomData, SeedData, SeedMetadata, SettingsMode,
};
use serde_json::json;
use std::collections::BTreeMap;

/// Build a seed with every overworld room at its vanilla position and in one theme. The area's
/// edges take the given variants, as (slot, variant) pairs named as in layer conditions, even
/// where its neighbors do not support them. Every other border is closed, as is a slot on the
/// boundary of the map. A special area has no edges, and takes the theme from its parent rooms.
/// Every item location holds a Piece of Heart, except that dungeon prizes stay vanilla, and
/// Link starts with all equipment.
pub fn build_preview_seed(
    patches: &PatchCatalog,
    presets: &PresetCatalog,
    area_id: u8,
    theme: &str,
    edges: &[(String, String)],
) -> Result<SeedData> {
    let theme = theme.to_lowercase();
    let mut room_items: BTreeMap<_, Vec<ItemPlacement>> = BTreeMap::new();
    for (id, location) in &patches.item_locations {
        // Prize locations can only encode a pendant or crystal.
        if matches!(location.collected_flag, CollectedFlag::Prize) {
            continue;
        }
        room_items
            .entry(id.room_id)
            .or_default()
            .push(ItemPlacement {
                item_id: id.item_id,
                item: Item::PieceOfHeart,
            });
    }
    let mut rooms = Vec::new();
    let mut borders = Vec::new();
    for (&room_id, area) in &patches.room_areas {
        if area.area_id >= 0x40 {
            continue;
        }
        let x = area.area_id % 8;
        let y = area.area_id / 8;
        rooms.push(RoomData {
            room_id,
            position: Some([x, y]),
            theme: Some(theme.clone()),
            items: room_items.remove(&room_id).unwrap_or_default(),
        });
        if area_id >= 0x80 || area.area_id != area_id & 0x3f {
            continue;
        }
        let [width, height] = area.size;
        for (slot, variant) in edges {
            if variant == "closed" {
                continue;
            }
            let (side, segment) = match slot.split_once('-') {
                Some((side, segment)) => (side, segment.parse::<u8>()? - 1),
                None => (slot.as_str(), 0),
            };
            let border = match side {
                "north" if y > 0 => Some(([x + segment, y - 1], BorderSide::South)),
                "south" if y + height < 8 => {
                    Some(([x + segment, y + height - 1], BorderSide::South))
                }
                "west" if x > 0 => Some(([x - 1, y + segment], BorderSide::East)),
                "east" if x + width < 8 => Some(([x + width - 1, y + segment], BorderSide::East)),
                _ => None,
            };
            if let Some((position, side)) = border {
                borders.push(MapBorder {
                    position,
                    side,
                    variant: variant.clone(),
                });
            }
        }
    }
    for (room_id, items) in room_items {
        rooms.push(RoomData {
            room_id,
            position: None,
            theme: None,
            items,
        });
    }

    let document = json!({
        "preset": presets.root[0].id,
        "starting_state": {
            "preset": "all_equipment",
            "maps": {"overworld_maps": true},
        },
    });
    let settings = presets
        .process_generation_settings(&document, SettingsMode::Strict, "preview")?
        .finish_processing()?;
    Ok(SeedData {
        metadata: SeedMetadata {
            seed_name: "preview".to_owned(),
            generator_version: "preview".to_owned(),
            generator_commit: None,
            logic_catalog_hash: String::new(),
            retiling_catalog_hash: String::new(),
            rng_seed: "0".to_owned(),
            generated_at: String::new(),
        },
        settings: settings.values,
        settings_document: settings.document,
        added_scopes: Vec::new(),
        vanilla_map: false,
        rooms,
        borders,
        progression: Vec::new(),
    })
}
