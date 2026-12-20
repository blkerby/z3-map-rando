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

/// Replace retired saved items in a seed record's room placements, before deserializing, by their
/// shape: a dungeon Compass, which carried its dungeon's room ID, becomes 20 Rupees; a world
/// Compass, which carried a world, becomes that world's overworld Map; and a Map becomes a dungeon
/// Map. Add new migrations at the end.
pub fn migrate_items(seed: &mut Value) {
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
            if let Some(world) = item.get("compass") {
                *item = serde_json::json!({"overworld_map": world});
            }
            if let Some(room_id) = item.get("map") {
                *item = serde_json::json!({"dungeon_map": room_id});
            }
        }
    }
}
