//! Start a new save outdoors at a chosen position instead of Link's House.
//!
//! `new_game.asm` loads the overworld from vanilla's unused underworld exit record 5 (room ID
//! `$FFFF`), as vanilla loads the Pyramid restart from room `$0020`'s record. The patcher fills
//! that record with the area, Link's coordinates, and a camera centered on Link.

use crate::{Patcher, SnesAddr};
use anyhow::{Result, bail};
use patch_catalog::PatchCatalog;
use seed_data::WorldLayout;

/// Where a new save first loads.
#[derive(Clone, Copy, Debug)]
pub struct StartLocation {
    /// Overworld area ID below `$80`, with `$40` set for the Dark World.
    pub area: u8,
    /// Link's coordinates in pixels from the area's top-left.
    pub x: u16,
    pub y: u16,
}

/// Index of the unused record in vanilla's underworld exit tables.
pub(crate) const START_EXIT_RECORD: u32 = 5;

/// The camera follows the point this far from Link's coordinates, as [x, y].
const FOCUS_OFFSET: [i32; 2] = [0x08, 0x0C];
/// Position of the followed point on screen when the camera is centered on Link, as [x, y].
/// The camera's triggers keep this offset from the scroll.
const SCREEN_FOCUS: [i32; 2] = [0x7F, 0x6D];
/// Scroll range from an area's top-left, for small and large areas, as [x, y].
const SCROLL_RANGE: [[i32; 2]; 2] = [[0x100, 0x11E], [0x300, 0x31E]];

pub(crate) fn write_start_location(
    patcher: &mut Patcher,
    layout: &WorldLayout,
    location: &StartLocation,
    patches: &PatchCatalog,
) -> Result<()> {
    let mut placement = None;
    for room in &layout.rooms {
        if room.vanilla_map_id == location.area & 0x3f {
            placement = Some(room);
        }
    }
    let Some(room) = placement else {
        bail!("start area ${:02X} is not an overworld room", location.area);
    };
    let range = if room.size[0] == 2 {
        SCROLL_RANGE[1]
    } else {
        SCROLL_RANGE[0]
    };
    let origin = [
        i32::from(room.position % 8) * 0x200,
        i32::from(room.position / 8) * 0x200,
    ];
    let link = [
        origin[0] + i32::from(location.x),
        origin[1] + i32::from(location.y),
    ];
    let mut scroll = [0; 2];
    let mut trigger = [0; 2];
    for axis in 0..2 {
        scroll[axis] = (link[axis] + FOCUS_OFFSET[axis] - SCREEN_FOCUS[axis])
            .clamp(origin[axis], origin[axis] + range[axis]);
        trigger[axis] = scroll[axis] + SCREEN_FOCUS[axis];
    }
    // Vanilla's Map16 cursor at the scroll position. The tilemap streamer draws from the scroll
    // itself; only the rain tilemap reads this.
    let map16_offset = (scroll[1] - origin[1]) / 16 * 0x80 + (scroll[0] - origin[0]) / 16 * 2;

    let index = START_EXIT_RECORD;
    let mut context = patcher.context("start location");
    let mut write_word = |table: u32, value: i32| {
        context.write(
            (SnesAddr(table) + index * 2).to_pc(),
            (value as u16).to_le_bytes().to_vec(),
        )
    };
    write_word(0x82dbdb, map16_offset)?;
    write_word(0x82dc79, scroll[1])?;
    write_word(0x82dd17, scroll[0])?;
    write_word(0x82ddb5, link[1])?;
    write_word(0x82de53, link[0])?;
    write_word(0x82def1, trigger[1])?;
    write_word(0x82df8f, trigger[0])?;
    // The area, then zero scroll counters: the streamer does not use them.
    context.write((SnesAddr(0x82db8c) + index).to_pc(), vec![location.area])?;
    context.write((SnesAddr(0x82e02d) + index).to_pc(), vec![0])?;
    context.write((SnesAddr(0x82e07c) + index).to_pc(), vec![0])?;
    context.write(patches.symbols.start_outdoors.to_pc(), vec![1])
}
