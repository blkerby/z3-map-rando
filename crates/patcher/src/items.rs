use crate::{Patcher, SnesAddr, import::Importer};
use anyhow::{Context, Result, anyhow};
use common_types::{Item, ItemLocationId};
use patch_catalog::{CollectedFlag, ItemLocation, PatchCatalog};
use seed_data::RoomData;

/// Book message ID and saved reveal bit, matching PrepareGameplayMessage.
pub(crate) fn get_inscription(room_id: u32, item_id: u32) -> Option<(usize, u16)> {
    match (room_id, item_id) {
        (142, 1) => Some((0xb5, 0x04)), // Grove pedestal
        (3, 3) => Some((0x10c, 0x08)),  // Ether Tablet
        (31, 2) => Some((0x10d, 0x10)), // Bombos Tablet
        _ => None,
    }
}

/// Unheadered ROM range of the vanilla chest table: entries of a room word, with bit 15 marking
/// a big chest, then the item.
const CHEST_TABLE: std::ops::Range<usize> = 0xe96c..0xeb64;

/// Return the address in bank $7E of the saved word that marks a location as collected, and the
/// mask of its bits. A prize location's bit depends on the prize placed there.
pub(crate) fn get_collected_flag(
    rom: &[u8],
    catalog: &PatchCatalog,
    location: &ItemLocation,
    item: Item,
) -> Result<(u16, u16)> {
    Ok(match location.collected_flag {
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
                .context("no prize placed")?;
            let address = if bytes[2] == 0x60 { 0xf374 } else { 0xf37a };
            (address, u16::from(bytes[0]))
        }
    })
}

/// Add saved item writes using the current catalog's encodings and carrier hooks.
pub(crate) fn apply_items(
    patcher: &mut Patcher,
    rom: &[u8],
    rooms: &[RoomData],
    catalog: &PatchCatalog,
) -> Result<()> {
    patcher.use_ips(&catalog.patches.capacity_upgrades)?;
    patcher.use_ips(&catalog.patches.fairy_ponds)?;
    patcher.use_ips(&catalog.patches.item_inventory)?;
    patcher.use_ips(&catalog.patches.item_menu_toggle)?;
    patcher.use_ips(&catalog.patches.item_placements)?;
    patcher.use_ips(&catalog.patches.paired_keys)?;
    let tables = catalog.symbols.item_receipt_tables;
    let mut context = patcher.context("vanilla item receipt tables");
    for (source, destination, length) in [
        (SnesAddr(0x898366), tables, 0x4C),
        (SnesAddr(0x8983B2), tables + 0x100, 0x4C),
        (SnesAddr(0x8983FE), tables + 0x200, 0x4C),
        (SnesAddr(0x89844A), tables + 0x300, 0x4C),
        (SnesAddr(0x898496), tables + 0x400, 0x4C),
        (SnesAddr(0x8984E2), tables + 0x500, 0x98),
        (SnesAddr(0x89857A), tables + 0x700, 0x4C),
        (SnesAddr(0x88C301), tables + 0x800, 0x98),
        (
            SnesAddr(0x8985C6),
            SnesAddr::from_bank_offset(tables.get_bank(), 0x85C6),
            0x1C,
        ),
        (
            SnesAddr(0x89891E),
            SnesAddr::from_bank_offset(tables.get_bank(), 0x891E),
            0x07,
        ),
    ] {
        let start = source.to_pc().as_usize();
        let mut bytes = rom[start..start + length].to_vec();
        if destination == tables + 0x400 {
            bytes[1] = 0x05; // Use normal sword OAM properties for the Master Sword.
        } else if destination == tables + 0x800 {
            // Vanilla gives the sword-only Fighter Sword no message and the Golden
            // Sword the boomerang's. Use messages added to the English script.
            bytes[0x49 * 2..0x4A * 2].copy_from_slice(&395u16.to_le_bytes());
            bytes[0x03 * 2..0x04 * 2].copy_from_slice(&396u16.to_le_bytes());
            // Both shields share a message, but vanilla shops and fairies skip it.
            // A Fire Shield in a chest would display the Mirror Shield text.
            bytes[0x05 * 2..0x06 * 2].copy_from_slice(&408u16.to_le_bytes());
        }
        context.write(destination.to_pc(), bytes)?;
    }
    let graphics = Importer::new(rom.to_vec())?.read_item_graphics()?;
    patcher
        .context("vanilla item graphics")
        .write(catalog.symbols.item_graphics.to_pc(), graphics)?;
    let dungeon_items = &catalog.dungeon_items;
    let mut context = patcher.context("dungeon items");
    context.write(
        catalog.symbols.paired_key_locks.to_pc(),
        dungeon_items.locks.clone(),
    )?;
    // The fortune-teller messages follow, so the patcher's overlap check bounds the data.
    let mut pointers = Vec::new();
    let mut data = Vec::new();
    for message in &dungeon_items.messages {
        let address = catalog.symbols.generated_message_data.0 + data.len() as u32;
        pointers.extend_from_slice(&(address as u16).to_le_bytes());
        data.extend_from_slice(message);
    }
    context.write(catalog.symbols.generated_message_pointers.to_pc(), pointers)?;
    context.write(catalog.symbols.generated_message_data.to_pc(), data)?;
    context.write(
        catalog.symbols.dungeon_key_slots.to_pc(),
        dungeon_items.hud_slots.clone(),
    )?;
    let mut context = patcher.context("item placements");
    for room in rooms {
        for placement in &room.items {
            let id = ItemLocationId {
                room_id: room.room_id,
                item_id: placement.item_id,
            };
            let location = &catalog.item_locations[&id];
            if location.rom_addresses.is_empty() {
                continue;
            }
            let mut write_item = |address, value| {
                context
                    .write(address, vec![value])
                    .with_context(|| format!("item {id:?}"))
            };
            if let Item::SmallKey(_)
            | Item::BigKey(_)
            | Item::DungeonMap(_)
            | Item::DungeonCompass(_)
            | Item::OverworldMap(_)
            | Item::OverworldCompass(_) = placement.item
            {
                let receipt_id = dungeon_items
                    .receipts
                    .get(&placement.item)
                    .ok_or_else(|| anyhow!("no receipt for {:?}", placement.item))?;
                write_item(location.rom_addresses[0], *receipt_id)?;
                continue;
            }
            let kind = placement.item.get_kind();
            let item = catalog
                .items
                .get(&kind)
                .ok_or_else(|| anyhow!("no encoding for item {kind:?}"))?;
            if let Some(bytes) = &item.prize_patch_bytes {
                for (&address, &value) in location.rom_addresses.iter().zip(bytes) {
                    write_item(address, value)?;
                }
            } else {
                write_item(location.rom_addresses[0], item.receipt_id)?;
            }
        }
    }
    Ok(())
}
