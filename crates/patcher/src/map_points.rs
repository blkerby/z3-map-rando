//! Positions of overworld items and entrances in their vanilla areas, in 16x16 tiles from the
//! area's top-left, shared by the spoiler's route map and fortune-teller hint markers.

use crate::import::{OverworldEntrance, SPECIAL_TRANSITIONS};
use common_types::ItemLocationId;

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

/// Overworld pit entrances as (ROM entrance ID, x, y), with the hole's center in 16x16 tiles
/// from its area's top-left. Vanilla's pit tables hold Link's position after the fall moves him
/// to the top of the screen, 120 to 144 pixels above the hole, so these are measured instead:
/// from the hidden-item table for holes under bushes, from the overlay and gravestone routines
/// for the Lumberjack tree, Pyramid, and Cemetery grave, and from the Map16 grid otherwise.
const PIT_TILES: [(u8, f32, f32); 12] = [
    (0x76, 48.5, 32.5), // Skull Woods bush
    (0x77, 40.0, 45.0), // Skull Woods bottom left
    (0x78, 50.0, 43.0), // Skull Woods bottom right
    (0x79, 31.0, 23.0), // Skull Woods top left
    (0x7a, 48.5, 32.5), // Lost Woods Hideout bush
    (0x7b, 31.5, 8.5),  // Ganon drop in the Pyramid
    (0x7c, 4.5, 14.5),  // North Great Fairy bush
    (0x7d, 56.5, 10.5), // Hyrule Castle secret entrance bush
    (0x7e, 19.0, 16.0), // Magic Bat Cave
    (0x7f, 13.0, 19.0), // Lumberjack tree
    (0x80, 6.0, 13.0),  // Kakariko Well
    (0x81, 5.0, 11.0),  // Hyrule Castle Sewers grave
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

/// Locate an overworld entrance in a vanilla area (with $40 added in the Dark World), given the
/// ROM's door entrances by area: a pit at its hole, a door at the center of its tiles, or, without
/// a ROM entrance ID, a special area's entrance at the middle of its transition tiles. Each area
/// leads to at most one special area.
pub fn locate_entrance(
    doors: &[Vec<OverworldEntrance>],
    area: usize,
    rom_entrance_id: Option<u8>,
) -> Option<[f32; 2]> {
    let mut offsets = Vec::new();
    if let Some(entrance_id) = rom_entrance_id {
        for (pit_entrance_id, x, y) in PIT_TILES {
            if pit_entrance_id == entrance_id {
                return Some([x, y]);
            }
        }
        for door in &doors[area] {
            if door.entrance_id == entrance_id {
                offsets.push(door.map16_offset);
            }
        }
    } else {
        for (transition_area, offset, special_area, _) in SPECIAL_TRANSITIONS {
            if transition_area == area && special_area != 0 {
                offsets.push(offset);
            }
        }
    }
    if offsets.is_empty() {
        return None;
    }
    // The center of the matching tiles. Map16 buffer rows are 64 two-byte entries.
    let mut x_sum = 0.0;
    let mut y_sum = 0.0;
    for &offset in &offsets {
        x_sum += f32::from(offset % 0x80 / 2) + 0.5;
        y_sum += f32::from(offset / 0x80) + 0.5;
    }
    let count = offsets.len() as f32;
    Some([x_sum / count, y_sum / count])
}
