//! Seed data for launching the game into an area as the editor previews it.

use anyhow::Result;
use patch_catalog::PatchCatalog;
use preset_catalog::PresetCatalog;
use seed_data::{BorderSide, MapBorder, RoomData, SeedData, SeedMetadata, SettingsMode};
use serde_json::json;

/// Build a seed with every overworld room at its vanilla position and in one theme. The area's
/// edges take the given variants, as (slot, variant) pairs named as in layer conditions, even
/// where its neighbors do not support them. A slot on the boundary of the map has no neighbor,
/// so it stays closed. Rooms keep their vanilla items, and Link starts with all equipment.
///
/// Every other border is listed with the `closed` variant. It selects the same layers as an
/// unlisted border, but the patcher gives every listed border a scrolling transition, so edges
/// whose terrain is open even when closed lead to the neighbor instead of breaking the game.
pub fn build_preview_seed(
    patches: &PatchCatalog,
    presets: &PresetCatalog,
    area_id: u8,
    theme: &str,
    edges: &[(String, String)],
) -> Result<SeedData> {
    let theme = theme.to_lowercase();
    let mut rooms = Vec::new();
    let mut cells = [None; 64];
    let mut start_room = None;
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
            items: Vec::new(),
        });
        for dy in 0..area.size[1] {
            for dx in 0..area.size[0] {
                cells[usize::from(area.area_id + dx + dy * 8)] = Some(room_id);
            }
        }
        if area.area_id == area_id & 0x3f {
            start_room = Some((x, y, area.size));
        }
    }

    let mut borders = Vec::new();
    for (cell, room) in cells.iter().enumerate() {
        let x = cell as u8 % 8;
        let y = cell as u8 / 8;
        if x < 7 && cells[cell + 1] != *room {
            borders.push(MapBorder {
                position: [x, y],
                side: BorderSide::East,
                variant: "closed".to_owned(),
            });
        }
        if y < 7 && cells[cell + 8] != *room {
            borders.push(MapBorder {
                position: [x, y],
                side: BorderSide::South,
                variant: "closed".to_owned(),
            });
        }
    }
    if let Some((x, y, [width, height])) = start_room {
        for (slot, variant) in edges {
            let (side, segment) = match slot.split_once('-') {
                Some((side, segment)) => (side, segment.parse::<u8>()? - 1),
                None => (slot.as_str(), 0),
            };
            let border = match side {
                "north" if y > 0 => Some(([x + segment, y - 1], BorderSide::South)),
                "south" => Some(([x + segment, y + height - 1], BorderSide::South)),
                "west" if x > 0 => Some(([x - 1, y + segment], BorderSide::East)),
                "east" => Some(([x + width - 1, y + segment], BorderSide::East)),
                _ => None,
            };
            for listed in &mut borders {
                if Some((listed.position, listed.side)) == border {
                    listed.variant = variant.clone();
                }
            }
        }
    }

    let document = json!({
        "preset": presets.root[0].id,
        "starting_state": {"preset": "all_equipment"},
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
        vanilla_map: false,
        rooms,
        borders,
        progression: Vec::new(),
    })
}
