//! Fortune-teller hints from the seed's progression analysis; see fortune_teller.asm.

use crate::{Patcher, SeedData};
use anyhow::{Context, Result, ensure};
use common_types::ItemLocationId;
use patch_catalog::{CollectedFlag, PatchCatalog, encode_message};
use seed_data::HintLocation;
use std::collections::BTreeMap;

/// First generated message ID, matching `!FirstFortuneMessage` in symbols.inc.
const FIRST_FORTUNE_MESSAGE: usize = 0x300;
/// Unheadered ROM range of the vanilla chest table: entries of a room word, with bit 15 marking
/// a big chest, then the item.
const CHEST_TABLE: std::ops::Range<usize> = 0xe96c..0xeb64;
/// Characters per message row.
const ROW_WIDTH: usize = 19;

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

    let mut placed_items = BTreeMap::new();
    for room in &seed.rooms {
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
    for addition in ["", "{L3}That's all for now.", "{L3}Come back soon!"] {
        for price in prices {
            messages.push(encode_message(&format!(
                "That will be{{L2}}{price} rupees.{addition}"
            ))?);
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
            let hint = match place {
                Some(place) if settings.hint_item_name => format!("Seek the {name} at {place}."),
                Some(place) => format!("Something you need lies at {place}."),
                None => format!("You will need the {name} next."),
            };
            // Wrap words into rows, pausing after every third row.
            let mut rows = vec![String::new()];
            for word in hint.split(' ') {
                let row = rows.last_mut().unwrap();
                if row.is_empty() {
                    row.push_str(word);
                } else if row.len() + 1 + word.len() <= ROW_WIDTH {
                    row.push(' ');
                    row.push_str(word);
                } else {
                    rows.push(word.to_owned());
                }
            }
            let mut text = String::new();
            for (row_index, row) in rows.iter().enumerate() {
                text.push_str(match row_index {
                    0 => "",
                    1 => "{L2}",
                    2 => "{L3}",
                    n if n % 3 == 0 => "{WAIT}{SCROLL}",
                    _ => "{SCROLL}",
                });
                text.push_str(row);
            }
            let mut message_id = (FIRST_FORTUNE_MESSAGE + messages.len()) as u16;
            if index == 0 {
                message_id |= 0x8000;
            }
            messages.push(encode_message(&text).with_context(|| format!("hint {hint:?}"))?);
            entries.extend_from_slice(&address.to_le_bytes());
            entries.extend_from_slice(&mask.to_le_bytes());
            entries.extend_from_slice(&message_id.to_le_bytes());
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
