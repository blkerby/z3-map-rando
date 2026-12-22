//! Migration of identifiers saved in generation results to their current names (see
//! `docs/reference/data-formats/seed-data.md#versioning-and-migration`).

use serde_json::Value;

/// Retired border variant names and their replacements, oldest first. Add new ones at the end.
/// `SeedData::read` applies each entry in order, so a name renamed again later reaches its
/// current form. A retired name is never reused.
pub const RENAMED_EDGE_VARIANTS: &[(&str, &str)] = &[
    ("horizonal-water-land", "horizontal-water-land"),
    ("horizonal-water-land_v2", "horizontal-water-land-v2"),
    ("horizonal-water-land_v3", "horizontal-water-land-v3"),
    ("vertical-water-land_v2", "vertical-water-land-v2"),
];

/// Replace retired saved items in a seed record's room placements, before deserializing and before
/// migrating its settings. A dungeon Compass saved as `compass` with its dungeon's room ID becomes
/// 20 Rupees. A seed whose settings lack the starting Maps and Compasses starts with every Map
/// (see `GENERATION_MIGRATIONS`), and its placed Maps, which revealed items, become Compasses:
/// `dungeon_map`, or earlier `map`, and `overworld_map`, or earlier `compass` with a world. Add new
/// migrations at the end.
pub fn migrate_items(seed: &mut Value) {
    let maps_reveal_items = seed.pointer("/settings/starting_state/maps").is_none();
    let Some(rooms) = seed.get_mut("rooms").and_then(Value::as_array_mut) else {
        return;
    };
    for room in rooms {
        let Some(placements) = room.get_mut("items").and_then(Value::as_array_mut) else {
            continue;
        };
        for placement in placements {
            let item = &mut placement["item"];
            if item.get("compass").is_some_and(Value::is_u64) {
                *item = Value::from("twenty_rupees");
            }
            if maps_reveal_items {
                if let Some(room_id) = item.get("map").or(item.get("dungeon_map")) {
                    *item = serde_json::json!({"dungeon_compass": room_id});
                }
                if let Some(world) = item.get("compass").or(item.get("overworld_map")) {
                    *item = serde_json::json!({"overworld_compass": world});
                }
            }
        }
    }
}
