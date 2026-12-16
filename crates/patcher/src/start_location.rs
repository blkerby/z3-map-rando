//! Start a new save outdoors at a chosen position instead of Link's House.
//!
//! `new_game.asm` loads the overworld from vanilla's unused underworld exit record 5 (room ID
//! `$FFFF`), as vanilla loads the Pyramid restart from room `$0020`'s record. The patcher fills
//! that record with the area, Link's coordinates, and a camera centered on Link.
//!
//! A start in a special area also needs the overworld position Link returns to on leaving it.
//! Record 5 then holds that return point: Link on the trigger tile of the room leading into the
//! special area. After loading it, `new_game.asm` enters the special area as stepping on the
//! trigger does, and replaces vanilla's entry position with the start's from
//! `StartSpecialEntry`.

use crate::{PatchContext, Patcher, SnesAddr};
use anyhow::{Context, Result, bail};
use patch_catalog::PatchCatalog;
use retiling_catalog::{Entrance, EntranceKind};
use seed_data::WorldLayout;
use std::collections::BTreeMap;

/// Where a new save first loads.
#[derive(Clone, Copy, Debug)]
pub struct StartLocation {
    /// Overworld area ID below `$80`, with `$40` set for the Dark World, or special area `$80`
    /// or `$81`.
    pub area: u8,
    /// Link's coordinates in pixels from the area's top-left.
    pub x: u16,
    pub y: u16,
}

/// Index of the unused record in vanilla's underworld exit tables.
pub(crate) const START_EXIT_RECORD: u32 = 5;

/// Exit record tables holding words, in the order `compute_exit_values` returns them.
const EXIT_WORD_TABLES: [u32; 7] = [
    0x82dbdb, 0x82dc79, 0x82dd17, 0x82ddb5, 0x82de53, 0x82def1, 0x82df8f,
];
/// The camera follows the point this far from Link's coordinates, as [x, y].
const FOCUS_OFFSET: [i32; 2] = [0x08, 0x0C];
/// Position of the followed point on screen when the camera is centered on Link, as [x, y].
/// The camera's triggers keep this offset from the scroll.
const SCREEN_FOCUS: [i32; 2] = [0x7F, 0x6D];
/// Scroll range from an area's top-left, for small and large areas, as [x, y].
const SCROLL_RANGE: [[i32; 2]; 2] = [[0x100, 0x11E], [0x300, 0x31E]];
/// Special area views: the area, the first column of the view in pixels, its special area ID,
/// and its scroll bounds in special-world coordinates as [[min x, max x], [min y, max y]], from
/// `LoadSpecialOverworld`'s camera tables.
const SPECIAL_VIEWS: [(u8, u16, u16, [[i32; 2]; 2]); 3] = [
    // Sacred Grove.
    (0x80, 0x000, 0x0180, [[0x000, 0x000], [0x000, 0x120]]),
    // Under the Bridge.
    (0x80, 0x100, 0x0181, [[0x100, 0x100], [0x000, 0x020]]),
    // Zora's Waterfall.
    (0x81, 0x000, 0x0182, [[0x200, 0x500], [0x000, 0x320]]),
];

pub(crate) fn write_start_location(
    patcher: &mut Patcher,
    layout: &WorldLayout,
    location: &StartLocation,
    entrances: &BTreeMap<usize, Vec<Entrance>>,
    patches: &PatchCatalog,
) -> Result<()> {
    let mut return_point = *location;
    if location.area >= 0x80 {
        let mut view = None;
        for (area, first_x, special_area, bounds) in SPECIAL_VIEWS {
            if area == location.area && location.x >= first_x {
                view = Some((special_area, bounds));
            }
        }
        let Some((special_area, bounds)) = view else {
            bail!("start area ${:02X} is not a special area", location.area);
        };
        // Link stands on the trigger tile, centered on the point vanilla tests for triggers.
        // The lowest tile keeps Link's coordinates positive.
        let mut trigger: Option<(usize, [u8; 2], _)> = None;
        for (&area, area_entrances) in entrances {
            for entrance in area_entrances {
                if entrance.kind == Some(EntranceKind::Special)
                    && entrance.destination == special_area
                {
                    for &tile in entrance.tiles.as_ref().unwrap() {
                        if trigger.is_none_or(|(_, lowest, _)| tile[1] >= lowest[1]) {
                            trigger = Some((area, tile, entrance.direction));
                        }
                    }
                }
            }
        }
        let (area, tile, direction) = trigger
            .with_context(|| format!("no trigger leads into special area ${special_area:04X}"))?;
        let direction = direction.context("special transition has no direction")?;
        return_point = StartLocation {
            area: area as u8,
            x: u16::from(tile[0]) * 16 + 8 - FOCUS_OFFSET[0] as u16,
            y: u16::from(tile[1]) * 16 + 8 - FOCUS_OFFSET[1] as u16,
        };

        let origin = [i32::from(location.area & 0x3f) * 0x200, 0];
        let link = [
            origin[0] + i32::from(location.x),
            origin[1] + i32::from(location.y),
        ];
        let mut entry = special_area.to_le_bytes().to_vec();
        // The walk direction as one bit ($08 up, $04 down, $02 left, $01 right), then as an
        // index in that order.
        entry.push(0x08 >> direction as u8);
        entry.push(direction as u8);
        for value in compute_exit_values(origin, bounds, link) {
            entry.extend((value as u16).to_le_bytes());
        }
        patcher
            .context("special start location")
            .write(patches.symbols.start_special_entry.to_pc(), entry)?;
    }

    let mut context = patcher.context("start location");
    write_exit_record(
        &mut context,
        layout,
        return_point.area,
        [i32::from(return_point.x), i32::from(return_point.y)],
        START_EXIT_RECORD,
    )?;
    context.write(patches.symbols.start_outdoors.to_pc(), vec![1])
}

/// Write underworld exit record `index` for Link at `link`, in pixels from the top-left of `area`
/// as placed in `layout`, with a camera centered on Link as far as the area allows.
pub(crate) fn write_exit_record(
    context: &mut PatchContext,
    layout: &WorldLayout,
    area: u8,
    link: [i32; 2],
    index: u32,
) -> Result<()> {
    let mut placement = None;
    for room in &layout.rooms {
        if room.vanilla_map_id == area & 0x3f {
            placement = Some(room);
        }
    }
    let Some(room) = placement else {
        bail!("area ${area:02X} is not an overworld room");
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
    let bounds = [
        [origin[0], origin[0] + range[0]],
        [origin[1], origin[1] + range[1]],
    ];
    let values = compute_exit_values(origin, bounds, [origin[0] + link[0], origin[1] + link[1]]);
    for (i, table) in EXIT_WORD_TABLES.into_iter().enumerate() {
        context.write(
            (SnesAddr(table) + index * 2).to_pc(),
            (values[i] as u16).to_le_bytes().to_vec(),
        )?;
    }
    // The area, then zero scroll counters: the streamer does not use them.
    context.write((SnesAddr(0x82db8c) + index).to_pc(), vec![area])?;
    context.write((SnesAddr(0x82e02d) + index).to_pc(), vec![0])?;
    context.write((SnesAddr(0x82e07c) + index).to_pc(), vec![0])
}

/// Exit record values for Link at `link`, given the area's top-left `origin` and the scroll's
/// `bounds` as [[min x, max x], [min y, max y]]: the Map16 offset, vertical and horizontal
/// scroll, Link's Y and X, and vertical and horizontal camera triggers.
fn compute_exit_values(origin: [i32; 2], bounds: [[i32; 2]; 2], link: [i32; 2]) -> [i32; 7] {
    let mut scroll = [0; 2];
    let mut trigger = [0; 2];
    for axis in 0..2 {
        scroll[axis] = (link[axis] + FOCUS_OFFSET[axis] - SCREEN_FOCUS[axis])
            .clamp(bounds[axis][0], bounds[axis][1]);
        trigger[axis] = scroll[axis] + SCREEN_FOCUS[axis];
    }
    // Vanilla's Map16 cursor at the scroll position. The tilemap streamer draws from the scroll
    // itself; only the rain tilemap reads this.
    let map16_offset = (scroll[1] - origin[1]) / 16 * 0x80 + (scroll[0] - origin[0]) / 16 * 2;
    [
        map16_offset,
        scroll[1],
        scroll[0],
        link[1],
        link[0],
        trigger[1],
        trigger[0],
    ]
}
