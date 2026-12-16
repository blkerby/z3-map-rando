//! Exits and door words of the resolved overworld entrances. The vanilla tables keep their
//! layout; only the values for doors change.

use crate::{PatchContext, SnesAddr, start_location::write_exit_record};
use anyhow::{Result, bail};
use retiling_catalog::{DoorKind, Entrance, EntranceKind};
use seed_data::WorldLayout;
use std::collections::{BTreeMap, BTreeSet};

/// The Houlihan room, where unmatched pits lead. It exits at Link's house's door.
const HOULIHAN_ROOM: u16 = 0x0003;
const LINKS_HOUSE_ROOM: u16 = 0x0104;

/// Write the exit records of doors with an exit offset, and the `EntranceData` door words of
/// doors into rooms that return to where Link entered. Returns the exit records written.
pub(crate) fn write_entrance_exits(
    context: &mut PatchContext,
    rom: &[u8],
    layout: &WorldLayout,
    entrances: &BTreeMap<usize, Vec<Entrance>>,
) -> Result<BTreeSet<u32>> {
    let read_word = |address: SnesAddr| {
        let pc = address.to_pc().as_usize();
        u16::from_le_bytes([rom[pc], rom[pc + 1]])
    };
    let mut records = BTreeSet::new();
    let mut door_words: BTreeMap<u16, (usize, u16)> = BTreeMap::new();
    for (&area, area_entrances) in entrances {
        for entrance in area_entrances {
            if entrance.kind != Some(EntranceKind::Door) {
                continue;
            }
            let destination = entrance.destination;
            let mut corner = [u8::MAX; 2];
            for tile in entrance.tiles.as_ref().unwrap() {
                corner[0] = corner[0].min(tile[0]);
                corner[1] = corner[1].min(tile[1]);
            }
            let trigger = u16::from(corner[1]) * 0x80 + u16::from(corner[0]) * 2;
            let room = read_word(SnesAddr(0x82c577) + u32::from(destination) * 2);
            let Some(offset) = entrance.exit_offset else {
                if room < 0x100 || room == LINKS_HOUSE_ROOM {
                    continue;
                }
                // `$FFFF` makes Link exit facing up, a property of the destination.
                let address = SnesAddr(0x82d488) + u32::from(destination) * 2;
                if read_word(address) == 0xffff {
                    continue;
                }
                let word = match entrance.door {
                    Some(DoorKind::Wooden) => trigger + 0x80,
                    Some(DoorKind::Bombable) => (trigger + 0x80) | 0x8000,
                    _ => 0,
                };
                // The game keys this word by entrance ID, so a door needs an ID of its own.
                if let Some((other_area, other_word)) = door_words.insert(destination, (area, word))
                    && (word != 0 || other_word != 0)
                {
                    bail!(
                        "entrance ${destination:02X} has a door and is used in areas \
                         ${other_area:02X} and ${area:02X}"
                    );
                }
                continue;
            };
            let link = [
                i32::from(corner[0]) * 16 + i32::from(offset[0]),
                i32::from(corner[1]) * 16 + i32::from(offset[1]),
            ];
            let (graphic, location) = match entrance.door {
                Some(DoorKind::Wooden) => (trigger + 0x80, 0),
                Some(DoorKind::Bombable) => ((trigger + 0x80) | 0x8000, 0),
                Some(DoorKind::Sanctuary) => (0, trigger),
                Some(DoorKind::Castle) => (0, trigger | 0x8000),
                None => (0, 0),
            };
            for index in 0..79 {
                let record_room = read_word(SnesAddr(0x82daee) + index * 2);
                let record_area = rom[(SnesAddr(0x82db8c) + index).to_pc().as_usize()];
                if usize::from(record_area) != area
                    || (record_room != room
                        && (room != LINKS_HOUSE_ROOM || record_room != HOULIHAN_ROOM))
                {
                    continue;
                }
                write_exit_record(context, layout, record_area, link, index)?;
                context.write(
                    (SnesAddr(0x82e0cb) + index * 2).to_pc(),
                    graphic.to_le_bytes().to_vec(),
                )?;
                context.write(
                    (SnesAddr(0x82e169) + index * 2).to_pc(),
                    location.to_le_bytes().to_vec(),
                )?;
                records.insert(index);
            }
        }
    }
    for (destination, (_, word)) in door_words {
        context.write(
            (SnesAddr(0x82d488) + u32::from(destination) * 2).to_pc(),
            word.to_le_bytes().to_vec(),
        )?;
    }
    Ok(records)
}
