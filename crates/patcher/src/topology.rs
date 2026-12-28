//! Relocate coordinate tables while keeping runtime area identities unchanged.

use crate::import::CREDITS_SCENE_AREAS;
use crate::{Patcher, SnesAddr};
use anyhow::Result;
use patch_catalog::PatchCatalog;
use retiling_catalog::Entrance;
use seed_data::WorldLayout;
use std::collections::BTreeMap;

// Area, marker slot, X, Y, door screen. The center is in map pixels from the room's
// top-left corner. The door screen is the column and row, within the room, of the
// 256x256-pixel screen where Link stands when leaving by the dungeon's main door, or in
// Skull Woods, the final section's.
const PRIZE_MARKERS: [(u8, u32, i16, i16, [u8; 2]); 10] = [
    (0x1e, 0, 51, 14, [3, 0]), // Eastern Palace
    (0x03, 1, 36, 10, [2, 0]), // Tower of Hera
    (0x30, 2, 14, 23, [1, 0]), // Desert Palace
    (0x5e, 0, 52, 12, [3, 0]), // Palace of Darkness
    (0x40, 1, 8, 11, [0, 0]),  // Skull Woods
    (0x47, 2, 17, 26, [1, 1]), // Turtle Rock
    (0x58, 3, 32, 34, [2, 1]), // Thieves' Town
    (0x70, 4, 29, 18, [1, 0]), // Misery Mire
    (0x75, 5, 42, 40, [2, 1]), // Ice Palace
    (0x7b, 6, 26, 19, [1, 0]), // Swamp Palace
];

// Area, X, Y, screen of each marked portal and whirlpool, in the order laid out in
// overworld_world_map.asm. The Hyrule Castle gate's portal is not marked. The center of the
// marker's 8x8 tile is in map pixels from the room's top-left corner. The screen is the column
// and row, within the room, of the 256x256-pixel screen that contains the portal or whirlpool.
const MAP_MARKERS: [(u8, i16, i16, [u8; 2]); 16] = [
    // Portals
    (0x03, 48, 24, [3, 1]), // Tower of Hera
    (0x05, 40, 56, [2, 3]), // Death Mountain East
    (0x07, 16, 14, [1, 0]), // Turtle Rock
    (0x10, 25, 24, [1, 1]), // Lost Woods Entrance
    (0x2f, 23, 25, [1, 1]), // East Warp Point
    (0x30, 10, 57, [0, 3]), // Desert of Mystery
    (0x33, 25, 11, [1, 0]), // Great Swamp Lake
    (0x35, 44, 33, [2, 1]), // Lake Hylia
    // Light World whirlpools
    (0x0f, 10, 19, [0, 1]), // Waterfall of Wishing
    (0x12, 16, 17, [0, 1]), // Sanctuary Pond
    (0x15, 18, 12, [1, 0]), // Fairy's River Bend
    (0x33, 22, 21, [1, 1]), // Great Swamp Lake
    (0x35, 42, 45, [2, 2]), // Lake Hylia
    (0x3f, 10, 14, [0, 0]), // Lake Hylia Corner
    // Dark World whirlpools
    (0x55, 19, 12, [1, 0]), // Dark River Bend
    (0x7f, 10, 14, [0, 0]), // Ice Lake Corner
];

// Area, X, Y of each flute destination's marker, in menu order. The center is in map pixels
// from the room's top-left corner.
const FLUTE_MARKERS: [(u8, i16, i16); 8] = [
    (0x03, 8, 53),  // 1: Death Mountain
    (0x16, 12, 25), // 2: Witch's Hut
    (0x18, 33, 28), // 3: Kakariko
    (0x2c, 11, 18), // 4: Link's House
    (0x2f, 18, 21), // 5: East Warp Point
    (0x30, 4, 59),  // 6: Desert of Mystery
    (0x3b, 23, 19), // 7: Great Swamp
    (0x3f, 15, 24), // 8: Lake Hylia
];

pub(crate) fn apply_topology(
    patcher: &mut Patcher,
    rom: &[u8],
    layout: &WorldLayout,
    entrances: &BTreeMap<usize, Vec<Entrance>>,
    patches: &PatchCatalog,
) -> Result<()> {
    let read_word = |address: SnesAddr| {
        let pc = address.to_pc();
        u16::from_le_bytes(rom[pc.as_usize()..pc.as_usize() + 2].try_into().unwrap())
    };
    let owner_pc = SnesAddr(0x82a4e3).to_pc();
    let vanilla_owners: [u8; 64] = rom[owner_pc.as_usize()..owner_pc.as_usize() + 64]
        .try_into()
        .unwrap();
    let mut owners = vanilla_owners;
    let mut anchors = std::array::from_fn::<_, 64, _>(|index| index as u8);
    let mut source_cells = std::array::from_fn::<_, 64, _>(|index| index as u8);
    for room in &layout.rooms {
        anchors[usize::from(room.vanilla_map_id)] = room.position;
        for dy in 0..room.size[1] {
            for dx in 0..room.size[0] {
                let cell = usize::from(room.position + dx + dy * 8);
                owners[cell] = room.vanilla_map_id;
                source_cells[cell] = room.vanilla_map_id + dx + dy * 8;
            }
        }
    }
    let mut context = patcher.context("overworld topology");
    context.write(patches.symbols.slot_to_area.to_pc(), owners.to_vec())?;
    context.write(patches.symbols.area_to_anchor.to_pc(), anchors.to_vec())?;
    let entrance_records =
        crate::entrances::write_entrance_exits(&mut context, rom, layout, entrances)?;
    for (area, slot, x, y, door_screen) in PRIZE_MARKERS {
        let anchor = anchors[usize::from(area & 0x3f)];
        // DrawWorldMapPrizes reads entry 3 or 7 in each slot, in gameplay pixels.
        let entry = if area < 0x40 { 3 } else { 7 };
        let offset = slot * 0x24 + entry * 2;
        let x = (i16::from(anchor % 8) * 32 + x) * 16;
        let y = (i16::from(anchor / 8) * 32 + y) * 16;
        context.write(
            (SnesAddr(0x8abdf6) + offset).to_pc(),
            x.to_le_bytes().to_vec(),
        )?;
        context.write(
            (SnesAddr(0x8abe08) + offset).to_pc(),
            y.to_le_bytes().to_vec(),
        )?;

        // The door's screen, laid out in overworld_world_map.asm. Rows are words after a
        // border row, and the Dark World's 18 rows follow the Light World's.
        let column = anchor % 8 * 2 + door_screen[0];
        let mut row = anchor / 8 * 2 + door_screen[1] + 1;
        let mut index = slot;
        if area >= 0x40 {
            row += 18;
            index += 4;
        }
        let mut screen = (u16::from(row) * 2).to_le_bytes().to_vec();
        screen.extend_from_slice(&(1u16 << column).to_le_bytes());
        context.write(
            (patches.symbols.prize_door_screens + index * 4).to_pc(),
            screen,
        )?;
    }
    let mut map_markers = Vec::new();
    for (area, x, y, screen) in MAP_MARKERS {
        let anchor = anchors[usize::from(area & 0x3f)];
        let x = (i16::from(anchor % 8) * 32 + x) * 16;
        let y = (i16::from(anchor / 8) * 32 + y) * 16;
        let column = anchor % 8 * 2 + screen[0];
        let mut row = anchor / 8 * 2 + screen[1] + 1;
        if area >= 0x40 {
            row += 18;
        }
        map_markers.extend_from_slice(&x.to_le_bytes());
        map_markers.extend_from_slice(&y.to_le_bytes());
        map_markers.extend_from_slice(&(u16::from(row) * 2).to_le_bytes());
        map_markers.extend_from_slice(&(1u16 << column).to_le_bytes());
    }
    context.write(patches.symbols.map_markers.to_pc(), map_markers)?;
    // The flute menu stores its marker coordinates as separate byte arrays: X low, X high,
    // Y low, Y high.
    let mut flute_markers = vec![0; 32];
    for (index, (area, x, y)) in FLUTE_MARKERS.into_iter().enumerate() {
        let anchor = anchors[usize::from(area)];
        let x = (i16::from(anchor % 8) * 32 + x) * 16;
        let y = (i16::from(anchor / 8) * 32 + y) * 16;
        [flute_markers[index], flute_markers[index + 8]] = x.to_le_bytes();
        [flute_markers[index + 16], flute_markers[index + 24]] = y.to_le_bytes();
    }
    context.write(SnesAddr(0x8ab783).to_pc(), flute_markers)?;
    if layout.vanilla {
        return Ok(());
    }
    for (address, axis, bias) in [
        (SnesAddr(0x82a7bb), 1, 0u16),
        (SnesAddr(0x82a83b), 0, 0),
        (SnesAddr(0x82be1a), 1, 0xff20),
        (SnesAddr(0x82be9a), 0, 0xff00),
    ] {
        let mut bytes = Vec::new();
        for &owner in &owners {
            let anchor = anchors[usize::from(owner)];
            let coordinate = if axis == 0 { anchor % 8 } else { anchor / 8 };
            bytes.extend_from_slice(
                &(u16::from(coordinate) * 512)
                    .wrapping_add(bias)
                    .to_le_bytes(),
            );
        }
        context.write(address.to_pc(), bytes)?;
    }
    let mut tilemap_changes = Vec::new();
    for direction in 0..4 {
        for &cell in &source_cells {
            tilemap_changes.extend_from_slice(
                &read_word(SnesAddr(0x82a52b) + direction * 128 + u32::from(cell) * 2)
                    .to_le_bytes(),
            );
        }
    }
    context.write(SnesAddr(0x82a52b).to_pc(), tilemap_changes)?;

    // Other exits retain area IDs and area-local door offsets. The unused record is left for
    // the start location.
    for index in 0..79u32 {
        let pc = (SnesAddr(0x82db8c) + index).to_pc();
        let area = rom[pc.as_usize()];
        if area >= 0x80
            || index == crate::start_location::START_EXIT_RECORD
            || entrance_records.contains(&index)
        {
            continue;
        }
        let source = area & 0x3f;
        let anchor = anchors[usize::from(source)];
        let dx = (i16::from(anchor % 8) - i16::from(source % 8)) * 512;
        let dy = (i16::from(anchor / 8) - i16::from(source / 8)) * 512;
        for (address, delta) in [
            (SnesAddr(0x82dc79), dy),
            (SnesAddr(0x82dd17), dx),
            (SnesAddr(0x82ddb5), dy),
            (SnesAddr(0x82de53), dx),
            (SnesAddr(0x82def1), dy),
            (SnesAddr(0x82df8f), dx),
        ] {
            let address = address + index * 2;
            context.write(
                address.to_pc(),
                read_word(address)
                    .wrapping_add_signed(delta)
                    .to_le_bytes()
                    .to_vec(),
            )?;
        }
    }
    // Credits overworld scenes start from the exits above and scroll until the camera
    // exactly reaches these targets, so the targets and sprites must follow the area.
    for (scene, area) in CREDITS_SCENE_AREAS.into_iter().enumerate() {
        if let Some(area) = area
            && area < 0x80
        {
            let anchor = anchors[usize::from(area)];
            let dx = (i16::from(anchor % 8) - i16::from(area % 8)) * 512;
            let dy = (i16::from(anchor / 8) - i16::from(area / 8)) * 512;
            for (address, delta) in [(SnesAddr(0x8ec308), dy), (SnesAddr(0x8ec328), dx)] {
                let address = address + scene as u32 * 2;
                context.write(
                    address.to_pc(),
                    read_word(address)
                        .wrapping_add_signed(delta)
                        .to_le_bytes()
                        .to_vec(),
                )?;
            }

            // Sprite positions are relative to the area's vanilla origin. Each scene has X
            // and Y tables, and a shared list holds each scene's last sprite index.
            let last_sprite = rom[(SnesAddr(0x8ec63a) + scene as u32).to_pc().as_usize()];
            for (pointers, delta) in [(SnesAddr(0x8ec5fa), dx), (SnesAddr(0x8ec61a), dy)] {
                let table = read_word(pointers + scene as u32 * 2);
                for index in 0..=u32::from(last_sprite) {
                    let address = SnesAddr(0x8e0000 | u32::from(table)) + index * 2;
                    context.write(
                        address.to_pc(),
                        read_word(address)
                            .wrapping_add_signed(delta)
                            .to_le_bytes()
                            .to_vec(),
                    )?;
                }
            }
        }
    }
    // Flute, Agahnim's warp, and whirlpool destination coordinates.
    for index in 0..17u32 {
        let source = read_word(SnesAddr(0x82e849) + index * 2) as u8 & 0x3f;
        let anchor = anchors[usize::from(source)];
        let dx = (i16::from(anchor % 8) - i16::from(source % 8)) * 512;
        let dy = (i16::from(anchor / 8) - i16::from(source / 8)) * 512;
        for (address, delta) in [
            (SnesAddr(0x82e88d), dy),
            (SnesAddr(0x82e8af), dx),
            (SnesAddr(0x82e8d1), dy),
            (SnesAddr(0x82e8f3), dx),
            (SnesAddr(0x82e915), dy),
            (SnesAddr(0x82e937), dx),
        ] {
            let address = address + index * 2;
            context.write(
                address.to_pc(),
                read_word(address)
                    .wrapping_add_signed(delta)
                    .to_le_bytes()
                    .to_vec(),
            )?;
        }
    }

    // Gravestone activation and animation positions follow the cemetery.
    let anchor = anchors[0x14];
    let dx = (i16::from(anchor % 8) - 4) * 512;
    let dy = (i16::from(anchor / 8) - 2) * 512;
    for (address, count, delta) in [
        (SnesAddr(0x899926), 8, dy),
        (SnesAddr(0x899936), 15, dx),
        (SnesAddr(0x899954), 15, dy),
        (SnesAddr(0x899972), 15, dx),
    ] {
        for index in 0..count {
            let address = address + index * 2;
            context.write(
                address.to_pc(),
                read_word(address)
                    .wrapping_add_signed(delta)
                    .to_le_bytes()
                    .to_vec(),
            )?;
        }
    }

    // Outdoor trigger positions. The first waterfall trigger is indoors and the
    // last follower trigger is inside the special Master Sword grove; their
    // coordinate spaces stay fixed.
    let position_tables = [
        (SnesAddr(0x88f840), SnesAddr(0x88f838), 3, 2),
        (SnesAddr(0x89a542), SnesAddr(0x89a540), 4, 10),
        (SnesAddr(0x898c92), SnesAddr(0x898c8d), 1, 2),
        (SnesAddr(0x898db3), SnesAddr(0x898dae), 1, 2),
        (SnesAddr(0x9ee30a), SnesAddr(0x9ee316), 1, 2),
        (SnesAddr(0x9ee576), SnesAddr(0x9ee570), 3, 2),
    ];
    for (x_address, y_address, count, stride) in position_tables {
        for index in 0..count {
            let x_address = x_address + index * stride;
            let y_address = y_address + index * stride;
            let x = read_word(x_address);
            let y = read_word(y_address);
            if x >= 0x1000 || y >= 0x1000 {
                continue;
            }
            let source = vanilla_owners[usize::from(y / 512 * 8 + x / 512)];
            let anchor = anchors[usize::from(source)];
            let dx = (i16::from(anchor % 8) - i16::from(source % 8)) * 512;
            let dy = (i16::from(anchor / 8) - i16::from(source / 8)) * 512;
            context.write(
                x_address.to_pc(),
                x.wrapping_add_signed(dx).to_le_bytes().to_vec(),
            )?;
            context.write(
                y_address.to_pc(),
                y.wrapping_add_signed(dy).to_le_bytes().to_vec(),
            )?;
        }
    }
    // Kakariko's flute-activation bounds and exploding-vane fragment origins.
    let anchor = anchors[0x18];
    let dx = i16::from(anchor % 8) * 512;
    let dy = (i16::from(anchor / 8) - 3) * 512;
    for (address, delta) in [
        (SnesAddr(0x87a41c), dy),
        (SnesAddr(0x87a421), dy),
        (SnesAddr(0x87a428), dx),
        (SnesAddr(0x87a42d), dx),
    ] {
        context.write(
            address.to_pc(),
            read_word(address)
                .wrapping_add_signed(delta)
                .to_le_bytes()
                .to_vec(),
        )?;
    }
    // Skull Woods fire-opening flame and blast coordinates.
    let anchor = anchors[0x00];
    let dx = i16::from(anchor % 8) * 512;
    let dy = i16::from(anchor / 8) * 512;
    for (address, delta) in [
        (SnesAddr(0x899c9b), dy),
        (SnesAddr(0x899ca6), dx),
        (SnesAddr(0x88f006), dy),
        (SnesAddr(0x88f00b), dx),
        (SnesAddr(0x88f033), dy),
        (SnesAddr(0x88f134), dy),
        (SnesAddr(0x88f140), dx),
    ] {
        context.write(
            address.to_pc(),
            read_word(address)
                .wrapping_add_signed(delta)
                .to_le_bytes()
                .to_vec(),
        )?;
    }
    // All bat waypoints follow the Pyramid, including those outside its bounds.
    let anchor = anchors[0x1b];
    let dx = (i16::from(anchor % 8) - 3) * 512;
    let dy = (i16::from(anchor / 8) - 3) * 512;
    for (address, delta) in [(SnesAddr(0x9af590), dx), (SnesAddr(0x9af598), dy)] {
        for index in 0..4 {
            let address = address + index * 2;
            context.write(
                address.to_pc(),
                read_word(address)
                    .wrapping_add_signed(delta)
                    .to_le_bytes()
                    .to_vec(),
            )?;
        }
    }
    // Separate high-byte immediates for the medallion tablets, vane, credits music notes, Kiki,
    // and Pyramid bat cutscene.
    for (address, source, vertical) in [
        (SnesAddr(0x8785bf), 0x03u8, true),
        (SnesAddr(0x8785c7), 0x03, false),
        (SnesAddr(0x878647), 0x30, true),
        (SnesAddr(0x87864f), 0x30, false),
        (SnesAddr(0x898d51), 0x18, true),
        (SnesAddr(0x898d5e), 0x18, false),
        (SnesAddr(0x8ed4da), 0x2a, false),
        (SnesAddr(0x8ed4e4), 0x2a, true),
        (SnesAddr(0x9ee34e), 0x1e, false),
        (SnesAddr(0x9ee356), 0x1e, true),
        (SnesAddr(0x9ee435), 0x1e, false),
        (SnesAddr(0x9ee43d), 0x1e, true),
        (SnesAddr(0x9af69b), 0x1b, false),
        (SnesAddr(0x9af6a5), 0x1b, true),
        (SnesAddr(0x9af71c), 0x1b, false),
        (SnesAddr(0x9af726), 0x1b, true),
    ] {
        let anchor = anchors[usize::from(source)];
        let delta = if vertical {
            (i16::from(anchor / 8) - i16::from(source / 8)) * 2
        } else {
            (i16::from(anchor % 8) - i16::from(source % 8)) * 2
        };
        let pc = address.to_pc();
        context.write(
            pc,
            vec![rom[pc.as_usize()].wrapping_add_signed(delta as i8)],
        )?;
    }
    // Castle/Pyramid's legacy camera clamp and the digging-game field boundary.
    for (address, source) in [
        (SnesAddr(0x82bb87), 0x1b),
        (SnesAddr(0x82bb90), 0x1b),
        (SnesAddr(0x9dfd61), 0x28),
    ] {
        let dy = (i16::from(anchors[source] / 8) - source as i16 / 8) * 512;
        context.write(
            address.to_pc(),
            read_word(address)
                .wrapping_add_signed(dy)
                .to_le_bytes()
                .to_vec(),
        )?;
    }
    Ok(())
}
