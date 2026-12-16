//! Positions of overworld items and entrances in their vanilla areas, in 16x16 tiles from the
//! area's top-left, shared by the spoiler's route map and fortune-teller hint markers.

use crate::import::SPECIAL_TRANSITIONS;
use common_types::ItemLocationId;
use retiling_catalog::{Entrance, EntranceKind};

/// Overworld item locations as (room ID, item ID, x, y), with the item's position in 16x16
/// tiles from its room's top-left, from vanilla sprite lists and tile checks.
const OVERWORLD_ITEM_TILES: [(u32, u32, u8, u8); 18] = [
    (1, 1, 30, 21),  // Mushroom
    (3, 2, 34, 22),  // Spectacle Rock
    (3, 3, 11, 4),   // Ether Tablet
    (4, 1, 47, 3),   // Floating Island
    (6, 1, 24, 8),   // Bumper Cave Ledge
    (7, 1, 4, 11),   // Catfish
    (16, 1, 32, 26), // Weathervane
    (16, 2, 24, 22), // Bottle Merchant
    (18, 1, 52, 18), // Pyramid Ledge
    (23, 1, 7, 19),  // Maze Race
    (23, 2, 14, 17), // Digging Game
    (25, 1, 9, 9),   // Flute dig spot
    (25, 2, 14, 15), // Stumpy
    (31, 1, 6, 42),  // Desert Ledge
    (31, 2, 55, 43), // Bombos Tablet
    (35, 1, 25, 19), // Lake Hylia Island
    (37, 1, 23, 5),  // Purple Chest
    (38, 1, 20, 14), // Sunken Item
];

/// Find the center of an item sitting on the overworld, or None for an item elsewhere.
pub fn find_item_tile(id: ItemLocationId) -> Option<[f32; 2]> {
    for (room_id, item_id, x, y) in OVERWORLD_ITEM_TILES {
        if id.room_id.0 == room_id && id.item_id == item_id {
            return Some([f32::from(x) + 0.5, f32::from(y) + 0.5]);
        }
    }
    None
}

/// Locate an overworld entrance in an area (with $40 added in the Dark World), given the
/// entrances by area: a door at the center of its tiles, a pit near its hole, or, without a ROM
/// entrance ID, a special area's entrance at the middle of its transition tiles. Each area leads
/// to at most one special area.
pub fn locate_entrance(
    entrances: &[Vec<Entrance>],
    area: usize,
    rom_entrance_id: Option<u8>,
) -> Option<[f32; 2]> {
    let mut tiles = Vec::new();
    if let Some(entrance_id) = rom_entrance_id {
        for entrance in &entrances[area] {
            if entrance.destination != entrance_id {
                continue;
            }
            let entrance_tiles = entrance.tiles.as_ref()?;
            if entrance.kind == Some(EntranceKind::Pit) {
                // A pit's tiles lie about half a screen above its hole. For every vanilla pit,
                // this lands within 1.5 tiles of the hole's center.
                let mut corner = [u8::MAX; 2];
                for tile in entrance_tiles {
                    corner[0] = corner[0].min(tile[0]);
                    corner[1] = corner[1].min(tile[1]);
                }
                return Some([f32::from(corner[0]) + 1.0, f32::from(corner[1]) + 9.0]);
            }
            tiles.extend_from_slice(entrance_tiles);
        }
    } else {
        for (transition_area, offset, special_area, _) in SPECIAL_TRANSITIONS {
            if transition_area == area && special_area != 0 {
                tiles.push([(offset % 0x80 / 2) as u8, (offset / 0x80) as u8]);
            }
        }
    }
    if tiles.is_empty() {
        return None;
    }
    // The center of the matching tiles.
    let mut x_sum = 0.0;
    let mut y_sum = 0.0;
    for tile in &tiles {
        x_sum += f32::from(tile[0]) + 0.5;
        y_sum += f32::from(tile[1]) + 0.5;
    }
    let count = tiles.len() as f32;
    Some([x_sum / count, y_sum / count])
}
