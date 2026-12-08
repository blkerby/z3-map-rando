//! Fortune-teller hints from the seed's progression analysis; see fortune_teller.asm.

use crate::import::Importer;
use crate::map_points::{find_item_tile, locate_entrance};
use crate::{Patcher, SeedData};
use anyhow::{Context, Result, ensure};
use common_types::ItemLocationId;
use patch_catalog::{CollectedFlag, HintSpot, PatchCatalog, encode_message, wrap_message};
use seed_data::HintLocation;
use std::collections::BTreeMap;

/// First generated message ID, matching `!FirstFortuneMessage` in symbols.inc.
const FIRST_FORTUNE_MESSAGE: usize = 0x300;
/// Unheadered ROM range of the vanilla chest table: entries of a room word, with bit 15 marking
/// a big chest, then the item.
const CHEST_TABLE: std::ops::Range<usize> = 0xe96c..0xeb64;

/// Write the fortune tellers' prices, hint entries, and generated messages.
pub(crate) fn write_fortune_teller(
    patcher: &mut Patcher,
    rom: &[u8],
    seed: &SeedData,
    catalog: &PatchCatalog,
) -> Result<()> {
    patcher.use_ips(&catalog.patches.fortune_teller)?;
    let settings = &seed.settings.fortune_teller;
    let symbols = &catalog.symbols;
    let disabled = !settings.hint_item_name && settings.hint_location == HintLocation::None
        || seed.progression.is_empty();
    let base = settings.base_price;
    let mut prices = [base, base * 3 / 2, base * 2, base * 3];
    if disabled {
        // No rupee count reaches this price, so the tellers always refuse.
        prices = [0xffff; 4];
    }
    let mut price_bytes = Vec::new();
    for price in prices {
        price_bytes.extend_from_slice(&price.to_le_bytes());
    }
    patcher
        .context("fortune-teller prices")
        .write(symbols.fortune_prices.to_pc(), price_bytes)?;
    if disabled {
        return Ok(());
    }

    let mark_map = settings.mark_map && settings.hint_location != HintLocation::None;
    let doors = Importer::new(rom.to_vec())?.load_overworld_entrances()?.0;
    let mut placed_items = BTreeMap::new();
    let mut room_cells = BTreeMap::new();
    for room in &seed.rooms {
        if let Some(position) = room.position {
            room_cells.insert(room.room_id, position);
        }
        for placement in &room.items {
            let id = ItemLocationId {
                room_id: room.room_id,
                item_id: placement.item_id,
            };
            placed_items.insert(id, placement.item);
        }
    }
    // Payment messages by price index, plain after the last hint, then the same saying that
    // there is no other hint for now, and announcing an alternate hint.
    let mut messages = Vec::new();
    for addition in [
        "",
        "That's all for now.",
        "Come back soon! There is more to\n be revealed.",
    ] {
        for price in prices {
            let mut text = String::new();
            if price != 0 {
                text = format!("That will be\n{price} rupees.");
                if !addition.is_empty() {
                    text.push('\n');
                }
            }
            text.push_str(addition);
            let text = wrap_message(&text);
            messages.push(encode_message(&format!("{{POS:01}}{text}"))?);
        }
    }
    let mut entries = Vec::new();
    for step in &seed.progression {
        for (index, id) in step.iter().enumerate() {
            let location = catalog
                .item_locations
                .get(id)
                .with_context(|| format!("no catalog item location {id:?}"))?;
            let item = placed_items
                .get(id)
                .with_context(|| format!("no item placed at {id:?}"))?;
            let (address, mask) = match location.collected_flag {
                CollectedFlag::Saved { address, mask } => (address, mask),
                CollectedFlag::Chest => {
                    // The chest's index in its room is its order among the room's entries.
                    let entry = location.rom_addresses[0].as_usize() - 2;
                    let room = u16::from_le_bytes([rom[entry], rom[entry + 1]]) & 0x7fff;
                    let mut chest_index = 0;
                    for other in CHEST_TABLE.step_by(3) {
                        if other == entry {
                            break;
                        }
                        if u16::from_le_bytes([rom[other], rom[other + 1]]) & 0x7fff == room {
                            chest_index += 1;
                        }
                    }
                    (0xf000 + 2 * room, 0x10 << chest_index)
                }
                CollectedFlag::Prize => {
                    // The prize's mask is its ownership bit among the pendants or crystals.
                    let bytes = catalog.items[&item.get_kind()]
                        .prize_patch_bytes
                        .with_context(|| format!("no prize at {id:?}"))?;
                    let address = if bytes[2] == 0x60 { 0xf374 } else { 0xf37a };
                    (address, u16::from(bytes[0]))
                }
            };
            let name = catalog
                .item_names
                .get(item)
                .with_context(|| format!("no hint name for {item:?}"))?;
            let place = match settings.hint_location {
                HintLocation::None => None,
                HintLocation::Region => Some(&location.region_name),
                HintLocation::Location => Some(&location.place_name),
            };
            let mut hint = match place {
                Some(place) if settings.hint_item_name => format!("Seek the {name} at {place}."),
                Some(place) => format!("I sense something at {place}."),
                None => format!("I see a {name} in your future."),
            };
            // The marker's position on the world map in world pixels, with $4000 added to X in
            // the Dark World, or $FFFF for X without a marker.
            let mut marker = [0xffff, 0];
            if mark_map {
                hint.push_str(" I've marked it on your map.");
                let hint_marker = &location.hint_marker;
                let area = &catalog.room_areas[&hint_marker.room_id];
                let tile = if settings.hint_location == HintLocation::Region {
                    // The center of the area, whose map cells are 32 tiles wide.
                    Some([
                        f32::from(area.size[0]) * 16.0,
                        f32::from(area.size[1]) * 16.0,
                    ])
                } else {
                    let mut area_id = usize::from(area.area_id);
                    if hint_marker.dark_world {
                        area_id += 0x40;
                    }
                    match hint_marker.spot {
                        HintSpot::Item => find_item_tile(*id),
                        HintSpot::Entrance(entrance_id) => {
                            locate_entrance(&doors, area_id, Some(entrance_id))
                        }
                        HintSpot::SpecialArea => locate_entrance(&doors, area_id, None),
                    }
                };
                let [tile_x, tile_y] =
                    tile.with_context(|| format!("no marker position for {id:?}"))?;
                let [cell_x, cell_y] = room_cells[&hint_marker.room_id];
                marker = [
                    u16::from(cell_x) * 512 + (tile_x * 16.0) as u16,
                    u16::from(cell_y) * 512 + (tile_y * 16.0) as u16,
                ];
                if hint_marker.dark_world {
                    marker[0] |= 0x4000;
                }
            }
            let mut message_id = (FIRST_FORTUNE_MESSAGE + messages.len()) as u16;
            if index == 0 {
                message_id |= 0x8000;
            }
            messages.push(
                encode_message(&format!("{{POS:01}}{}", wrap_message(&hint)))
                    .with_context(|| format!("hint {hint:?}"))?,
            );
            entries.extend_from_slice(&address.to_le_bytes());
            entries.extend_from_slice(&mask.to_le_bytes());
            entries.extend_from_slice(&message_id.to_le_bytes());
            entries.extend_from_slice(&marker[0].to_le_bytes());
            entries.extend_from_slice(&marker[1].to_le_bytes());
        }
    }
    entries.extend_from_slice(&[0, 0]);

    let pointer_capacity = (symbols.fortune_hints.0 - symbols.fortune_message_pointers.0) / 2;
    let entry_capacity = symbols.fortune_message_data.0 - symbols.fortune_hints.0;
    ensure!(
        messages.len() <= pointer_capacity as usize && entries.len() <= entry_capacity as usize,
        "{} fortune-teller hints exceed the table capacity",
        messages.len() - 12
    );
    let mut pointers = Vec::new();
    let mut data = Vec::new();
    for message in messages {
        let address = symbols.fortune_message_data.0 + data.len() as u32;
        pointers.extend_from_slice(&(address as u16).to_le_bytes());
        data.extend_from_slice(&message);
    }
    let data_capacity = 0x10000 - (symbols.fortune_message_data.0 & 0xffff);
    ensure!(
        data.len() <= data_capacity as usize,
        "fortune-teller messages exceed their bank by {} bytes",
        data.len() - data_capacity as usize
    );
    let mut context = patcher.context("fortune-teller hints");
    context.write(symbols.fortune_message_pointers.to_pc(), pointers)?;
    context.write(symbols.fortune_hints.to_pc(), entries)?;
    context.write(symbols.fortune_message_data.to_pc(), data)
}
