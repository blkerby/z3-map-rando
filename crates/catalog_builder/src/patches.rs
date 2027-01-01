use crate::z3_json_data::{self, collect_source_files, read_source};
use anyhow::{Context, Result, bail};
use common_types::{DoorId, FAIRY_UPGRADE_LOCATIONS, Item, ItemKind, PcAddr, World};
use logic_catalog::{PickupType, RoomKind};
use patch_catalog::{
    CollectedFlag, DungeonItems, HintMarker, HintSpot, Ips, ItemEncoding, ItemLocation,
    ItemLocationId, PatchCatalog, PatchIps, PatchSymbols, ProgressArea, ProgressDungeon, RoomArea,
    SourceRoomId,
};
use serde::{
    Deserialize,
    de::value::{Error, MapDeserializer},
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    process::Command,
};

const ASSEMBLY_ARGUMENTS: &[&str] = &["--fix-checksum=off", "--no-title-check", "--disable-read"];

// Dungeon item receipt IDs, matching symbols.inc. A Small Key's receipt follows its door index;
// a dungeon Compass, Big Key, or dungeon Map receipt follows its dungeon's row ($040C / 2). The
// overworld receipts are the Light and Dark World Maps, then Compasses.
const FIRST_SMALL_KEY_RECEIPT: u8 = 0x6b;
const SMALL_KEY_RECEIPT_COUNT: usize = 0x4d;
const DUNGEON_ROWS: u8 = 14;
const FIRST_COMPASS_RECEIPT: u8 = 0xba;
const FIRST_BIG_KEY_RECEIPT: u8 = FIRST_COMPASS_RECEIPT + DUNGEON_ROWS;
const FIRST_MAP_RECEIPT: u8 = FIRST_BIG_KEY_RECEIPT + DUNGEON_ROWS;
const FIRST_OVERWORLD_MAP_RECEIPT: u8 = FIRST_MAP_RECEIPT + DUNGEON_ROWS;
const FIRST_OVERWORLD_COMPASS_RECEIPT: u8 = FIRST_OVERWORLD_MAP_RECEIPT + 2;
const DUNGEON_ITEM_RECEIPT_END: u8 = FIRST_OVERWORLD_COMPASS_RECEIPT + 2;
// Generated messages start with one wrong-key message per HUD key slot, matching symbols.inc;
// the receipt messages follow.
const HUD_KEY_SLOTS: usize = patch_catalog::KEY_SLOT_COLORS.len();

// Saved flags of item locations whose carrier sets its own flag, as (room ID, item ID, word
// address in bank $7E, mask); see item_placements.asm. $7EF3D4 and $7EF3D5 are the NPC and event
// flags, and a room's flags at $7EF000 + 2 * room hold its $0403 bits in bits 4-11.
#[rustfmt::skip]
const CARRIER_FLAGS: [(u16, u32, u16, u16); 29] = [
    (1, 1, 0xf3d4, 0x40),     // Mushroom
    (3, 1, 0xf3d4, 0x04),     // Old Man
    (3, 3, 0xf3d5, 0x20),     // Ether Tablet
    (7, 1, 0xf3d4, 0x10),     // Catfish
    (16, 2, 0xf3c9, 0x02),    // Bottle Merchant
    (25, 2, 0xf3d4, 0x20),    // Stumpy
    (31, 2, 0xf3d5, 0x40),    // Bombos Tablet
    (37, 1, 0xf3c9, 0x10),    // Purple Chest
    (41, 1, 0xf1c2, 0x0200),  // Lost Woods Hideout heart piece, in the room's right half
    (42, 1, 0xf1c4, 0x0200),  // Lumberjack Tree heart piece, in the room's right half
    (45, 1, 0xf1d4, 0x0400),  // Spectacle Rock Cave heart piece
    (52, 1, 0xf3d5, 0x08),    // Waterfall of Wishing fairy upgrade
    (54, 1, 0xf236, 0x0200),  // Graveyard Cave heart piece, in the room's right half
    (58, 1, 0xf3d5, 0x01),    // Magic Bat
    (64, 1, 0xf24c, 0x0200),  // Checkerboard Cave heart piece, in the room's right half
    (65, 1, 0xf236, 0x0400),  // Cave 45 heart piece
    (69, 5, 0xf246, 0x0400),  // Mini Moldorm Cave generous guy
    (78, 1, 0xf3d5, 0x02),    // Mushroom Reward
    (87, 1, 0xf3d4, 0x01),    // Sick Kid
    (89, 1, 0xf3c6, 0x01),    // Uncle
    (90, 1, 0xf3d4, 0x02),    // Sahasrahla
    (91, 1, 0xf3d5, 0x04),    // Smith
    (93, 1, 0xf3d4, 0x80),    // Library
    (109, 1, 0xf3d5, 0x10),   // Pyramid fairy upgrade
    (110, 1, 0xf24e, 0x0400), // Dark Hammer Peg Cave heart piece
    (117, 1, 0xf23c, 0x0400), // Hype Cave generous guy
    (126, 1, 0xf20c, 0x0400), // Chest Game, outside the chest table
    (143, 1, 0xf3c9, 0x01),   // Camper
    (144, 1, 0xf3d4, 0x08),   // King Zora
];

pub struct BuiltPatches {
    pub patches: PatchIps,
    pub symbols: PatchSymbols,
    patch_count: usize,
}

/// Build the patched Asar and update independently cached IPS patches.
/// Also export and import the shared ASM interface into its typed manifest.
/// Dependency tracking supports only literal `incsrc "path"` directives.
pub fn build_patches(
    asm_directory: &Path,
    asar_source: &Path,
    build_directory: &Path,
    asar_executable: Option<&Path>,
) -> Result<BuiltPatches> {
    fs::create_dir_all(build_directory)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(build_directory.join("cache.lock"))?;
    lock.lock()?;
    assemble_patches(asm_directory, asar_source, build_directory, asar_executable)
}

pub(crate) fn assemble_patches(
    asm_directory: &Path,
    asar_source: &Path,
    build_directory: &Path,
    asar_executable: Option<&Path>,
) -> Result<BuiltPatches> {
    let asar = if let Some(asar) = asar_executable {
        asar.to_path_buf()
    } else {
        build_asar(asar_source, build_directory)?
    };

    let mut assembler_fingerprint = Sha256::new();
    assembler_fingerprint.update(include_bytes!("patches.rs"));
    assembler_fingerprint.update(fs::read(&asar)?);

    let output_directory = build_directory.join("patches");
    fs::create_dir_all(&output_directory)?;
    let temporary = tempfile::tempdir_in(&output_directory)?;
    let temporary_rom = temporary.path().join("dummy.smc");
    let mut roots = Vec::new();
    for entry in fs::read_dir(asm_directory)? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "asm") {
            roots.push(path);
        }
    }
    roots.sort();

    let mut outputs = BTreeMap::new();
    let mut rebuilt = 0;
    let mut reused = 0;
    for root in roots {
        let mut dependencies = BTreeMap::new();
        collect_dependencies(&root, &mut dependencies)?;
        let mut fingerprint = assembler_fingerprint.clone();
        for (path, content) in dependencies {
            let path_bytes = path.as_os_str().as_encoded_bytes();
            fingerprint.update(path_bytes.len().to_le_bytes());
            fingerprint.update(path_bytes);
            fingerprint.update(content.len().to_le_bytes());
            fingerprint.update(content);
        }
        let fingerprint = fingerprint.finalize();
        let filename = root.file_name().unwrap();
        let is_symbols = filename == "symbols.asm";
        let extension = if is_symbols { "sym" } else { "ips" };
        let output = output_directory.join(filename).with_extension(extension);
        let metadata = output.with_extension(format!("{extension}.sha256"));
        if output.exists() && fs::read(&metadata).unwrap_or_default() == fingerprint.as_slice() {
            reused += 1;
        } else {
            eprintln!("Assembling {}", root.display());
            let temporary_output = temporary.path().join(filename).with_extension(extension);
            File::create(&temporary_rom)?;
            let mut command = Command::new(&asar);
            command.args(ASSEMBLY_ARGUMENTS);
            if is_symbols {
                command
                    .arg("--symbols=nocash")
                    .arg(format!("--symbols-path={}", temporary_output.display()));
            } else {
                command.arg("--ips").arg(&temporary_output);
            }
            command.arg(&root).arg(&temporary_rom);
            run_command(&mut command)?;
            let temporary_metadata = temporary_output.with_extension(format!("{extension}.sha256"));
            fs::write(&temporary_metadata, fingerprint)?;
            // Invalidate the old fingerprint before replacing its output. An interruption
            // between publishing the two files must leave a cache miss.
            fs::write(&metadata, [])?;
            fs::rename(&temporary_output, &output)?;
            fs::rename(&temporary_metadata, &metadata)?;
            rebuilt += 1;
        }
        if !is_symbols {
            outputs.insert(
                root.file_stem().unwrap().to_string_lossy().into_owned(),
                Ips {
                    name: output.file_name().unwrap().to_string_lossy().into_owned(),
                    bytes: fs::read(&output)?,
                },
            );
        }
    }

    #[cfg(feature = "check-rom-map")]
    for (name, ips) in &outputs {
        if name != "fastrom_base" {
            // Optional patches may be mutually exclusive. Check each independently.
            let mut patcher = patcher::Patcher::default();
            patcher.use_ips(ips)?;
            patcher.check_rom_map()?;
        }
    }

    let mut symbols = BTreeMap::new();
    let symbol_file = fs::read_to_string(output_directory.join("symbols.sym"))?;
    for line in symbol_file.lines() {
        let Some((value, name)) = line.split_once(' ') else {
            continue;
        };
        if let Some(name) = name.trim().strip_prefix("export_") {
            symbols.insert(name.to_owned(), u32::from_str_radix(value, 16)?);
        }
    }
    let symbols = PatchSymbols::deserialize(MapDeserializer::<_, Error>::new(symbols.into_iter()))?;
    let patch_count = outputs.len();
    let patches = PatchIps::deserialize(serde_json::to_value(outputs)?)?;
    eprintln!(
        "Updated ASM artifacts in {}\n  {rebuilt} assembled, {reused} reused",
        output_directory.display()
    );
    Ok(BuiltPatches {
        patches,
        symbols,
        patch_count,
    })
}

/// Assemble patches and package their matching symbols and z3-json-data encodings.
#[allow(clippy::too_many_arguments)]
pub fn build_catalog(
    asm_directory: &Path,
    asar_source: &Path,
    source_directory: &Path,
    item_records: &Path,
    paired_keys: &Path,
    dungeon_progress: &Path,
    dungeon_maps: &Path,
    overworld_progress: &Path,
    output_directory: &Path,
    asar_executable: Option<&Path>,
    compression_level: i32,
) -> Result<()> {
    let built = build_patches(
        asm_directory,
        asar_source,
        output_directory,
        asar_executable,
    )?;
    package_catalog(
        built,
        source_directory,
        item_records,
        paired_keys,
        dungeon_progress,
        dungeon_maps,
        overworld_progress,
        output_directory,
        compression_level,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn package_catalog(
    built: BuiltPatches,
    source_directory: &Path,
    item_records: &Path,
    paired_keys: &Path,
    dungeon_progress: &Path,
    dungeon_maps: &Path,
    overworld_progress: &Path,
    output_directory: &Path,
    compression_level: i32,
) -> Result<()> {
    let encodings = read_item_encodings(source_directory)?;
    let maps = crate::progress::read_dungeon_maps(dungeon_maps)?;
    let mut dungeon_items = build_dungeon_items(paired_keys, &maps)?;
    let mut item_names = BTreeMap::new();
    let (item_locations, room_areas) = read_room_records(
        source_directory,
        &built.symbols,
        &encodings,
        &mut dungeon_items,
        &mut item_names,
    )?;
    let dungeon_progress =
        build_dungeon_progress(dungeon_progress, &maps, &item_locations, &dungeon_items)?;
    let overworld_progress =
        build_overworld_progress(overworld_progress, &item_locations, &dungeon_progress)?;
    for (item, &receipt_id) in &dungeon_items.receipts {
        anyhow::ensure!(
            !dungeon_items.messages
                [HUD_KEY_SLOTS + usize::from(receipt_id - FIRST_SMALL_KEY_RECEIPT)]
            .is_empty(),
            "no upstream door or dungeon for {item:?}"
        );
    }
    let mut items = BTreeMap::new();
    let mut item_tiers = BTreeMap::new();
    for record in crate::items::read_item_records(item_records)? {
        if matches!(
            record.name,
            ItemKind::SmallKey
                | ItemKind::BigKey
                | ItemKind::DungeonMap
                | ItemKind::DungeonCompass
                | ItemKind::OverworldMap
                | ItemKind::OverworldCompass
                | ItemKind::Nothing
        ) {
            continue;
        }
        let upstream_name = record
            .upstream_name
            .with_context(|| format!("no upstream_name for {:?}", record.name))?;
        let encoding = encodings
            .get(&upstream_name)
            .with_context(|| format!("no z3-json-data item {upstream_name}"))?
            .clone();
        items.insert(record.name, encoding);
        if let Some(tier) = record.tier {
            item_tiers.insert(record.name, tier);
        }
        if let Some(item) = Item::from_kind(record.name) {
            item_names.insert(item, record.label);
        }
    }
    items.insert(
        ItemKind::Nothing,
        ItemEncoding {
            receipt_id: 0x5a,
            prize_patch_bytes: None,
        },
    );
    let catalog = PatchCatalog {
        messages: crate::messages::encode_script()?,
        patches: built.patches,
        symbols: built.symbols,
        item_locations,
        dungeon_items,
        items,
        item_tiers,
        room_areas,
        dungeon_progress,
        overworld_progress,
        item_names,
    };
    write_catalog(
        &catalog,
        built.patch_count,
        output_directory,
        compression_level,
    )
}

fn read_item_encodings(source_directory: &Path) -> Result<BTreeMap<String, ItemEncoding>> {
    let mut encodings = BTreeMap::new();
    let items: z3_json_data::Items = read_source(&source_directory.join("items.json"))?;
    for category in [
        items.inventory,
        items.refills,
        items.bottle_contents,
        items.currency,
        items.dungeon_items,
        items.dungeon_prizes,
        items.health_upgrades,
        items.non_vanilla,
    ] {
        for item in category.items {
            let receipt_id = u8::from_str_radix(item.item_receipt_id.trim_start_matches("0x"), 16)?;
            // Mask, map properties/tile, prize type, number tile, falling-prize ID.
            // See docs/reference/engine/patches.md for the vanilla encodings and custom table layout.
            let prize_patch_bytes = match item.name.as_str() {
                "PendantOfCourage" => Some([0x04, 0x38, 0x60, 0x00, 0x69, 0x01]),
                "PendantOfWisdom" => Some([0x01, 0x32, 0x60, 0x00, 0x69, 0x03]),
                "PendantOfPower" => Some([0x02, 0x34, 0x60, 0x00, 0x69, 0x02]),
                "Crystal1" => Some([0x02, 0x34, 0x64, 0x40, 0x7F, 0x06]),
                "Crystal2" => Some([0x10, 0x34, 0x64, 0x40, 0x79, 0x06]),
                "Crystal3" => Some([0x40, 0x34, 0x64, 0x40, 0x6C, 0x06]),
                "Crystal4" => Some([0x20, 0x34, 0x64, 0x40, 0x6D, 0x06]),
                "Crystal5" => Some([0x04, 0x34, 0x64, 0x40, 0x6E, 0x06]),
                "Crystal6" => Some([0x01, 0x34, 0x64, 0x40, 0x6F, 0x06]),
                "Crystal7" => Some([0x08, 0x34, 0x64, 0x40, 0x7C, 0x06]),
                _ => None,
            };
            encodings.insert(
                item.name,
                ItemEncoding {
                    receipt_id,
                    prize_patch_bytes,
                },
            );
        }
    }
    // These specific randomizer receipts are not individual shared-data records.
    for (name, receipt_id) in [
        ("ProgressiveBoomerang", 0x62),
        ("ProgressiveBow", 0x64),
        ("Triforce", 0x6A),
    ] {
        encodings.insert(
            name.to_owned(),
            ItemEncoding {
                receipt_id,
                prize_patch_bytes: None,
            },
        );
    }
    Ok(encodings)
}

/// Return message text naming the key of a HUD slot, such as "key 1", drawn in the color of the
/// HUD key. The text palette is 6 otherwise.
fn format_key_name(slot: usize) -> String {
    let (palette, body_color_2) = patch_catalog::KEY_SLOT_COLORS[slot];
    let first = if body_color_2 {
        patch_catalog::KEY_GLYPH_CHARACTERS.len()
    } else {
        0
    };
    // The key glyphs are "key" followed by the key numbers.
    format!(
        "{{COLOR:{palette:02X}}}{{GLYPH:{:02X}}}{{GLYPH:{:02X}}}{{GLYPH:{:02X}}} {{GLYPH:{:02X}}}{{COLOR:06}}",
        first,
        first + 1,
        first + 2,
        first + 3 + slot
    )
}

fn build_dungeon_items(
    path: &Path,
    maps: &[crate::progress::DungeonMapEntry],
) -> Result<DungeonItems> {
    let mut lock_positions = BTreeMap::new();
    for dungeon in maps {
        for lock in &dungeon.locks {
            let id = DoorId {
                room_id: dungeon.room_id,
                door_id: lock.door_id,
            };
            anyhow::ensure!(
                lock_positions.insert(id, lock.position).is_none(),
                "the dungeon maps list {id:?} twice"
            );
        }
    }
    let mut items = DungeonItems {
        receipts: BTreeMap::new(),
        locks: vec![0xff; 256 * 4],
        lock_positions: Vec::new(),
        messages: vec![
            Vec::new();
            HUD_KEY_SLOTS
                + usize::from(DUNGEON_ITEM_RECEIPT_END - FIRST_SMALL_KEY_RECEIPT)
        ],
        hud_slots: vec![0xff; usize::from(DUNGEON_ROWS) * 8],
        hud_slot_names: vec![String::new(); usize::from(DUNGEON_ROWS) * 8],
    };
    for (slot, message) in items.messages[..HUD_KEY_SLOTS].iter_mut().enumerate() {
        let text = format!("This door needs{{L2}}{}.", format_key_name(slot));
        *message = patch_catalog::encode_message(&text)?;
    }
    for dungeon in crate::items::read_paired_keys(path)? {
        let rows = get_dungeon_rows(dungeon.room_id)?;
        let row = rows[0] as u8;
        items
            .receipts
            .insert(Item::BigKey(dungeon.room_id), FIRST_BIG_KEY_RECEIPT + row);
        items
            .receipts
            .insert(Item::DungeonMap(dungeon.room_id), FIRST_MAP_RECEIPT + row);
        items.receipts.insert(
            Item::DungeonCompass(dungeon.room_id),
            FIRST_COMPASS_RECEIPT + row,
        );
        anyhow::ensure!(
            dungeon.keys.len() <= 8,
            "dungeon {:?} exceeds 8 HUD key slots",
            dungeon.room_id
        );
        for (slot, key) in dungeon.keys.into_iter().enumerate() {
            let id = DoorId {
                room_id: dungeon.room_id,
                door_id: key.door_id,
            };
            let index = items.lock_positions.len();
            let position = lock_positions
                .remove(&id)
                .with_context(|| format!("the dungeon maps do not list {id:?}"))?;
            items.lock_positions.push(position);
            anyhow::ensure!(
                index < SMALL_KEY_RECEIPT_COUNT,
                "paired doors exceed {SMALL_KEY_RECEIPT_COUNT} Small Key receipts"
            );
            anyhow::ensure!(
                items
                    .receipts
                    .insert(Item::SmallKey(id), FIRST_SMALL_KEY_RECEIPT + index as u8)
                    .is_none(),
                "duplicate paired door {id:?}"
            );
            for &row in rows {
                items.hud_slots[row * 8 + slot] = index as u8;
            }
        }
    }
    anyhow::ensure!(
        lock_positions.is_empty(),
        "the dungeon maps list locks without paired keys: {:?}",
        lock_positions.keys()
    );
    Ok(items)
}

/// Return the vanilla dungeon rows ($040C / 2) of a dungeon room.
fn get_dungeon_rows(room_id: SourceRoomId) -> Result<&'static [usize]> {
    Ok(match room_id.0 {
        97 => &[0, 1], // Sewers and Hyrule Castle share one grid and one item mask.
        98 => &[2],    // Eastern Palace
        99 => &[3],    // Desert Palace
        101 => &[4],   // Agahnim's Tower
        134 => &[5],   // Swamp Palace
        133 => &[6],   // Palace of Darkness
        138 => &[7],   // Misery Mire
        135 => &[8],   // Skull Woods
        137 => &[9],   // Ice Palace
        100 => &[10],  // Tower of Hera
        136 => &[11],  // Thieves' Town
        139 => &[12],  // Turtle Rock
        140 => &[13],  // Ganon's Tower
        id => bail!("unsupported dungeon room_id {id}"),
    })
}

/// Read the dungeon progress screen's pages, checking that each dungeon lists every item location
/// in its room except the boss prize exactly once.
fn build_dungeon_progress(
    path: &Path,
    maps: &[crate::progress::DungeonMapEntry],
    item_locations: &BTreeMap<ItemLocationId, ItemLocation>,
    dungeon_items: &DungeonItems,
) -> Result<[Vec<ProgressDungeon>; 2]> {
    let pages = crate::progress::read_dungeon_progress(path)?;
    let mut map_positions = BTreeMap::new();
    let mut stairs = BTreeMap::new();
    for dungeon in maps {
        let mut arrows = Vec::new();
        for stair in &dungeon.stairs {
            let key = if let Some(door_id) = stair.door_id {
                let id = DoorId {
                    room_id: dungeon.room_id,
                    door_id,
                };
                let receipt = dungeon_items
                    .receipts
                    .get(&Item::SmallKey(id))
                    .with_context(|| format!("missing paired key for staircase {id:?}"))?;
                Some(receipt - FIRST_SMALL_KEY_RECEIPT)
            } else {
                None
            };
            arrows.push(patch_catalog::MapStair {
                key,
                supertile: u8::from_str_radix(stair.supertile.trim_start_matches("0x"), 16)?,
                direction: stair.direction,
                position: stair.position,
            });
        }
        stairs.insert(dungeon.room_id, arrows);
        for location in &dungeon.items {
            let id = ItemLocationId {
                room_id: dungeon.room_id,
                item_id: location.item_id,
            };
            anyhow::ensure!(
                map_positions.insert(id, location.position).is_none(),
                "the dungeon maps list {id:?} twice"
            );
        }
    }
    let mut worlds = [Vec::new(), Vec::new()];
    for (dungeons, world) in [pages.light, pages.dark].into_iter().zip(&mut worlds) {
        for dungeon in dungeons {
            let mut expected = BTreeSet::new();
            for (id, location) in item_locations {
                if id.room_id == dungeon.room_id
                    && !matches!(location.collected_flag, CollectedFlag::Prize)
                {
                    expected.insert(id.item_id);
                }
            }
            let mut listed = BTreeSet::new();
            let mut locations = Vec::new();
            let mut location_positions = Vec::new();
            for item_id in dungeon.item_ids {
                anyhow::ensure!(
                    listed.insert(item_id),
                    "{} lists item {item_id} twice in the dungeon progress screen",
                    dungeon.name
                );
                let id = ItemLocationId {
                    room_id: dungeon.room_id,
                    item_id,
                };
                let position = map_positions
                    .remove(&id)
                    .with_context(|| format!("the dungeon maps do not list {id:?}"))?;
                locations.push(id);
                location_positions.push(position);
            }
            anyhow::ensure!(
                listed == expected,
                "the dungeon progress screen lists items {listed:?} for {}, expected {expected:?}",
                dungeon.name
            );
            let label = &dungeon.entrance_floor;
            let entrance_floor = match (label.strip_prefix('B'), label.strip_suffix('F')) {
                (Some(basement), None) => -basement.parse::<i8>()?,
                (None, Some(floor)) => floor.parse::<i8>()? - 1,
                _ => bail!("{} has invalid entrance floor {label:?}", dungeon.name),
            };
            // Hyrule Castle's floor list puts the Sewers' floors below the castle's.
            let rows = get_dungeon_rows(dungeon.room_id)?;
            let mut map_rows = Vec::new();
            for &row in rows {
                map_rows.push(row as u8);
            }
            world.push(ProgressDungeon {
                room_id: dungeon.room_id,
                name: dungeon.name,
                row: rows[0] as u8,
                map_rows,
                entrance_floor,
                locations,
                map_positions: location_positions,
                stairs: stairs.remove(&dungeon.room_id).unwrap(),
            });
        }
    }
    anyhow::ensure!(
        map_positions.is_empty(),
        "the dungeon maps list locations outside the dungeon progress screen: {:?}",
        map_positions.keys()
    );
    Ok(worlds)
}

/// Read the overworld progress screen's pages, checking that they list every item location outside
/// the dungeon progress screen's dungeons exactly once.
fn build_overworld_progress(
    path: &Path,
    item_locations: &BTreeMap<ItemLocationId, ItemLocation>,
    dungeon_progress: &[Vec<ProgressDungeon>; 2],
) -> Result<[Vec<ProgressArea>; 2]> {
    let pages = crate::progress::read_overworld_progress(path)?;
    let mut dungeon_rooms = BTreeSet::new();
    for dungeons in dungeon_progress {
        for dungeon in dungeons {
            dungeon_rooms.insert(dungeon.room_id);
        }
    }
    let mut expected = BTreeSet::new();
    for id in item_locations.keys() {
        if !dungeon_rooms.contains(&id.room_id) {
            expected.insert(*id);
        }
    }
    let mut listed = BTreeSet::new();
    let mut worlds = [Vec::new(), Vec::new()];
    for (areas, world) in [pages.light, pages.dark].into_iter().zip(&mut worlds) {
        for area in areas {
            let mut locations = Vec::new();
            for location in area.locations {
                let id = ItemLocationId {
                    room_id: location.room_id,
                    item_id: location.item_id,
                };
                anyhow::ensure!(
                    listed.insert(id),
                    "the overworld progress screen lists {id:?} twice"
                );
                locations.push((id, location.position));
            }
            world.push(ProgressArea {
                name: area.name,
                position: area.position,
                locations,
            });
        }
    }
    anyhow::ensure!(
        listed == expected,
        "the overworld progress screen omits {:?} and lists {:?}, which are not overworld item \
         locations",
        expected.difference(&listed).collect::<Vec<_>>(),
        listed.difference(&expected).collect::<Vec<_>>()
    );
    Ok(worlds)
}

/// Read item locations, dungeon item messages and names, native Small Key door faces, and rooms
/// drawn as overworld areas.
fn read_room_records(
    source_directory: &Path,
    symbols: &PatchSymbols,
    encodings: &BTreeMap<String, ItemEncoding>,
    dungeon_items: &mut DungeonItems,
    item_names: &mut BTreeMap<Item, String>,
) -> Result<(
    BTreeMap<ItemLocationId, ItemLocation>,
    BTreeMap<SourceRoomId, RoomArea>,
)> {
    let mut locations = BTreeMap::new();
    let mut room_areas = BTreeMap::new();
    for (room_id, area_id, _) in common_types::SPECIAL_ROOM_AREAS {
        room_areas.insert(
            room_id,
            RoomArea {
                area_id,
                size: [1, 1],
            },
        );
    }
    for (index, (world, world_name)) in [(World::Light, "Light World"), (World::Dark, "Dark World")]
        .into_iter()
        .enumerate()
    {
        for (item, first_receipt, name) in [
            (
                Item::OverworldMap(world),
                FIRST_OVERWORLD_MAP_RECEIPT,
                "Map",
            ),
            (
                Item::OverworldCompass(world),
                FIRST_OVERWORLD_COMPASS_RECEIPT,
                "Compass",
            ),
        ] {
            let receipt_id = first_receipt + index as u8;
            dungeon_items.receipts.insert(item, receipt_id);
            item_names.insert(item, format!("{world_name} {name}"));
            let message = patch_catalog::encode_message(&format!(
                "You got the{{L2}}{name} of the{{L3}}{world_name}!"
            ))?;
            let index = HUD_KEY_SLOTS + usize::from(receipt_id - FIRST_SMALL_KEY_RECEIPT);
            dungeon_items.messages[index] = message;
        }
    }
    let mut room_paths = Vec::new();
    collect_source_files(&source_directory.join("rooms"), &mut room_paths)?;
    room_paths.sort();
    let mut rooms = Vec::new();
    // Light and Dark World names of each room.
    let mut room_names = BTreeMap::new();
    for path in room_paths {
        let room: z3_json_data::Room = read_source(&path)?;
        let dark_name = room.dark_world_name.clone().unwrap_or(room.name.clone());
        room_names.insert(room.id, [room.name.clone(), dark_name]);
        rooms.push(room);
    }
    // The ROM entrance ID and world of each overworld entrance, by overworld room and entrance ID,
    // and the entrances to each interior as (interior node ID, overworld room, entrance ID), in
    // the order listed.
    let mut overworld_entrances = BTreeMap::new();
    for room in &rooms {
        for node in &room.nodes {
            for entrance in &node.entrances {
                overworld_entrances.insert(
                    (room.id, entrance.id),
                    (entrance.rom_entrance_id, entrance.world),
                );
            }
        }
    }
    let connections: z3_json_data::Connections =
        read_source(&source_directory.join("connections/entrances.json"))?;
    let mut interior_entrances: BTreeMap<SourceRoomId, Vec<(u32, SourceRoomId, u32)>> =
        BTreeMap::new();
    for entrance in connections.entrances {
        interior_entrances
            .entry(entrance.underworld.room_id)
            .or_default()
            .push((
                entrance.underworld.node_id,
                entrance.overworld.room_id,
                entrance.overworld.entrance_id,
            ));
    }
    for room in rooms {
        let room_id = room.id;
        if dungeon_items.receipts.contains_key(&Item::BigKey(room_id)) {
            let dungeon_line = format!("{}!", room.name);
            anyhow::ensure!(
                dungeon_line.len() <= 19,
                "dungeon message line exceeds 19 characters for {room_id:?}"
            );
            for (item, text, name) in [
                (
                    Item::BigKey(room_id),
                    "You got the{L2}Big Key of{L3}",
                    "Big Key of",
                ),
                (
                    Item::DungeonMap(room_id),
                    "You got the Map of{L2}",
                    "Map of",
                ),
                (
                    Item::DungeonCompass(room_id),
                    "You got the{L2}Compass of{L3}",
                    "Compass of",
                ),
            ] {
                item_names.insert(item, format!("{name} {}", room.name));
                let message = patch_catalog::encode_message(&format!("{text}{dungeon_line}"))
                    .with_context(|| format!("name of dungeon {room_id:?}"))?;
                let index = HUD_KEY_SLOTS
                    + usize::from(dungeon_items.receipts[&item] - FIRST_SMALL_KEY_RECEIPT);
                dungeon_items.messages[index] = message;
            }
        }
        for door in room.locked_doors {
            if !matches!(door.key_type, z3_json_data::KeyType::Small) {
                continue;
            }
            let id = DoorId {
                room_id,
                door_id: door.id,
            };
            let index = dungeon_items
                .receipts
                .get(&Item::SmallKey(id))
                .with_context(|| format!("missing paired key for {id:?}"))?
                - FIRST_SMALL_KEY_RECEIPT;
            let short_name = door
                .short_name
                .as_deref()
                .with_context(|| format!("missing shortName for {id:?}"))?;
            anyhow::ensure!(
                short_name.len() <= 19,
                "shortName exceeds 19 characters for {id:?}"
            );
            let punctuation = if short_name.len() < 19 { "!" } else { "" };
            let mut slot = 0;
            for (position, &door_index) in dungeon_items.hud_slots.iter().enumerate() {
                if door_index == index {
                    slot = position % HUD_KEY_SLOTS;
                    dungeon_items.hud_slot_names[position] = short_name.to_owned();
                }
            }
            // The dungeon name was checked with the dungeon's other messages.
            let message = patch_catalog::encode_message(&format!(
                "You got {} to{{L2}}{}{{L3}}{short_name}{punctuation}",
                format_key_name(slot),
                room.name
            ))
            .with_context(|| format!("shortName for {id:?}"))?;
            dungeon_items.messages[HUD_KEY_SLOTS + usize::from(index)] = message;
            item_names.insert(
                Item::SmallKey(id),
                format!("{} key {} to {short_name}", room.name, slot + 1),
            );
            let faces = door
                .faces
                .with_context(|| format!("missing faces for {id:?}"))?;
            for face in faces {
                let supertile = u8::from_str_radix(face.supertile.trim_start_matches("0x"), 16)?;
                anyhow::ensure!(
                    face.door_index < 4,
                    "Small Key door index exceeds native lock slots for {id:?}"
                );
                dungeon_items.locks[usize::from(supertile) * 4 + usize::from(face.door_index)] =
                    index;
            }
        }
        if let (Some([x, y]), Some([width, height])) = (room.position, room.size) {
            room_areas.insert(
                room_id,
                RoomArea {
                    area_id: y * 8 + x,
                    size: [(width / 2) as u8, (height / 2) as u8],
                },
            );
        }
        for item in room.items {
            // Flute activation is a fixed event, not an item placement location.
            if item.item == "OcarinaActive" {
                continue;
            }
            let id = ItemLocationId {
                room_id,
                item_id: item.id,
            };
            if crate::items::RETIRED_ITEM_LOCATIONS.contains(&id) {
                continue;
            }
            let mut rom_addresses = Vec::new();
            rom_addresses.extend(item.parse_item_address()?);
            if encodings[&item.item].prize_patch_bytes.is_some() {
                let dungeon_id = room.dungeon_id.context("prize dungeon has no dungeonId")?;
                let index = dungeon_id / 2;
                let (slot, phase, world) = match dungeon_id {
                    0x04 => (0, 3, 0), // Eastern Palace
                    0x06 => (2, 3, 0), // Desert Palace
                    0x14 => (1, 3, 0), // Tower of Hera
                    0x0C => (0, 7, 1), // Palace of Darkness
                    0x10 => (1, 7, 1), // Skull Woods
                    0x18 => (2, 7, 1), // Turtle Rock
                    0x16 => (3, 7, 1), // Thieves' Town
                    0x0E => (4, 7, 1), // Misery Mire
                    0x12 => (5, 7, 1), // Ice Palace
                    0x0A => (6, 7, 1), // Swamp Palace
                    _ => bail!("unsupported prize dungeonId: {dungeon_id:#04X}"),
                };
                let map_properties = PcAddr(0x53EF2) + 0x12 * slot + 2 * phase;
                rom_addresses = vec![
                    PcAddr(0x1209B) + index,
                    map_properties,
                    map_properties + 1,
                    PcAddr(0x180050) + index,
                    PcAddr(0x18007C - 2 * slot + world),
                    PcAddr(0xC6FC) + index,
                ];
            }
            // Loose keys read their assigned item by supertile.
            if item.is_loose_key() {
                let supertile = item
                    .supertile
                    .as_deref()
                    .with_context(|| format!("missing supertile for loose key {id:?}"))?;
                let supertile =
                    u32::from(u8::from_str_radix(supertile.trim_start_matches("0x"), 16)?);
                rom_addresses = vec![(symbols.loose_items + supertile).to_pc()];
            }
            // These gifts keep their vanilla sprite subtype as a placeholder.
            // Their item IDs are read from separate data instead of that subtype.
            let item_address = match (room_id, item.id) {
                (SourceRoomId(7), 1) => Some(symbols.catfish_item),
                (SourceRoomId(144), 1) => Some(symbols.king_zora_item),
                _ => FAIRY_UPGRADE_LOCATIONS
                    .iter()
                    .position(|&fairy| fairy == id)
                    .map(|index| symbols.fairy_items + index as u32),
            };
            if let Some(address) = item_address {
                rom_addresses = vec![address.to_pc()];
            }
            let supertile = match &item.supertile {
                Some(supertile) => {
                    Some(u16::from_str_radix(supertile.trim_start_matches("0x"), 16)?)
                }
                None => None,
            };
            let room_flags = 0xf000 + 2 * supertile.unwrap_or(0);
            let carrier_flag = CARRIER_FLAGS
                .iter()
                .find(|flag| flag.0 == room_id.0 as u16 && flag.1 == item.id);
            let collected_flag = if let Some(&(_, _, address, mask)) = carrier_flag {
                CollectedFlag::Saved { address, mask }
            } else if item.pickup_type.is_chest() {
                CollectedFlag::Chest
            } else if item.pickup_type == PickupType::DungeonPrize {
                CollectedFlag::Prize
            } else if item.pickup_type == PickupType::BossDrop {
                CollectedFlag::Saved {
                    address: room_flags,
                    mask: 0x0800,
                }
            } else if item.is_loose_key() {
                // The room's only key pickup uses key index zero, including a guard's
                // Big Key drop. It sets $40 in $0403, saved as $0400 in the room flags.
                CollectedFlag::Saved {
                    address: room_flags,
                    mask: 0x0400,
                }
            } else if let Some(area) = room_areas.get(&room_id) {
                // Other outdoor pickups set $40 in the area's overworld flags.
                let mut area_id = u16::from(area.area_id);
                if matches!(item.world, Some(z3_json_data::SourceWorld::Dark)) {
                    area_id += 0x40;
                }
                CollectedFlag::Saved {
                    address: 0xf280 + area_id,
                    mask: 0x40,
                }
            } else {
                bail!("no collected flag for {id:?}");
            };
            let hint_marker = if room.room_type == RoomKind::Overworld {
                let world = item.world.unwrap_or(z3_json_data::SourceWorld::Light);
                // An item given at an entrance, such as the Old Man's reward, is marked there.
                let mut spot = HintSpot::Item;
                for node in &room.nodes {
                    if node.id != item.item_location {
                        continue;
                    }
                    for entrance in &node.entrances {
                        if entrance.world == world
                            && let Some(rom_entrance_id) = entrance.rom_entrance_id
                        {
                            spot = HintSpot::Entrance(rom_entrance_id);
                        }
                    }
                }
                HintMarker {
                    room_id,
                    dark_world: world == z3_json_data::SourceWorld::Dark,
                    spot,
                }
            } else {
                let entrances = interior_entrances
                    .get(&room_id)
                    .with_context(|| format!("no entrance to {room_id:?}"))?;
                // A location in a sub-area is marked at the sub-area's entrance, any other at the
                // interior's first listed entrance.
                let (_, mut entrance_room, mut entrance_id) = entrances[0];
                if let Some(sub_area) = &item.sub_area {
                    let mut node_id = None;
                    for declared in &room.sub_areas {
                        if &declared.name == sub_area {
                            node_id = Some(declared.entrance_node_id);
                        }
                    }
                    let node_id =
                        node_id.with_context(|| format!("undeclared sub-area {sub_area:?}"))?;
                    for &(entrance_node_id, overworld_room, overworld_entrance_id) in entrances {
                        if entrance_node_id == node_id {
                            entrance_room = overworld_room;
                            entrance_id = overworld_entrance_id;
                        }
                    }
                }
                let (rom_entrance_id, world) = overworld_entrances[&(entrance_room, entrance_id)];
                let spot = match rom_entrance_id {
                    Some(rom_entrance_id) => HintSpot::Entrance(rom_entrance_id),
                    None => HintSpot::SpecialArea,
                };
                HintMarker {
                    room_id: entrance_room,
                    dark_world: world == z3_json_data::SourceWorld::Dark,
                    spot,
                }
            };
            let world = if hint_marker.dark_world { 1 } else { 0 };
            let area_name = room_names[&hint_marker.room_id][world].clone();
            let (region_name, place_name) = match room.room_type {
                RoomKind::Dungeon => {
                    let sub_area = item
                        .sub_area
                        .as_deref()
                        .with_context(|| format!("no sub-area for {id:?}"))?;
                    // Hyrule Castle's entrances are spread over several overworld areas, so its
                    // sub-areas have names of their own.
                    match (room.name.as_str(), sub_area) {
                        ("Hyrule Castle", "Castle Dungeon") => {
                            (room.name.clone(), "Hyrule Castle Dungeon".to_owned())
                        }
                        ("Hyrule Castle", "Dark Sewers" | "Light Sewers") => (
                            "Hyrule Castle Sewers".to_owned(),
                            format!("{} {sub_area}", room.name),
                        ),
                        ("Hyrule Castle", "Sanctuary") => {
                            (sub_area.to_owned(), sub_area.to_owned())
                        }
                        _ => (room.name.clone(), format!("{} {sub_area}", room.name)),
                    }
                }
                RoomKind::Overworld => (area_name.clone(), area_name),
                _ => (area_name, room.name.clone()),
            };
            // Hints are encoded when patching; check here that every name can be.
            for name in [&region_name, &place_name] {
                patch_catalog::encode_message(name)
                    .with_context(|| format!("hint place {name:?} for {id:?}"))?;
            }
            locations.insert(
                id,
                ItemLocation {
                    rom_addresses,
                    collected_flag,
                    key_drop: item.is_loose_key() && item.pickup_type.is_key_drop_source(),
                    big_chest: item.pickup_type == PickupType::BigChest,
                    supertile,
                    region_name,
                    place_name,
                    hint_marker,
                },
            );
        }
    }
    Ok((locations, room_areas))
}

fn write_catalog(
    catalog: &PatchCatalog,
    patch_count: usize,
    output_directory: &Path,
    compression_level: i32,
) -> Result<()> {
    let output_catalog = output_directory.join("patch_catalog.bin");
    let mut output = BufWriter::new(File::create(&output_catalog)?);
    patch_catalog::encode_catalog(catalog, &mut output, compression_level)?;
    output.flush()?;
    let bytes_len = output.get_ref().metadata()?.len();
    eprintln!(
        "Wrote patch catalog to {} ({} bytes)\n  {} IPS patches, {} item locations, {} item encodings",
        output_catalog.display(),
        bytes_len,
        patch_count,
        catalog.item_locations.len(),
        catalog.items.len(),
    );
    Ok(())
}

fn build_asar(asar_source: &Path, build_directory: &Path) -> Result<PathBuf> {
    let asar_build = build_directory.join("asar");
    run_command(
        Command::new("cmake")
            .arg("-S")
            .arg(asar_source.join("src"))
            .arg("-B")
            .arg(&asar_build)
            .args([
                "-DCMAKE_BUILD_TYPE=Release",
                "-DASAR_GEN_EXE=ON",
                "-DASAR_GEN_DLL=ON",
                "-DASAR_GEN_LIB=ON",
            ]),
    )?;
    run_command(Command::new("cmake").arg("--build").arg(&asar_build).args([
        "--config",
        "Release",
        "--target",
        "asar-standalone",
    ]))?;
    let executable = format!("asar{}", std::env::consts::EXE_SUFFIX);
    let bin_directory = asar_build.join("asar/bin");
    let release_executable = bin_directory.join("Release").join(&executable);
    if release_executable.exists() {
        Ok(release_executable)
    } else {
        Ok(bin_directory.join(executable))
    }
}

fn collect_dependencies(path: &Path, dependencies: &mut BTreeMap<PathBuf, Vec<u8>>) -> Result<()> {
    if dependencies.contains_key(path) {
        return Ok(());
    }
    let content = fs::read_to_string(path)?;
    dependencies.insert(path.to_path_buf(), content.as_bytes().to_vec());
    for line in content.lines() {
        let Some((directive, argument)) = line.trim_start().split_once(char::is_whitespace) else {
            continue;
        };
        if !directive.eq_ignore_ascii_case("incsrc") {
            continue;
        }
        if let Some(argument) = argument.trim_start().strip_prefix('"')
            && let Some((included_path, _)) = argument.split_once('"')
        {
            collect_dependencies(&path.parent().unwrap().join(included_path), dependencies)?;
        }
    }
    Ok(())
}

fn run_command(command: &mut Command) -> Result<()> {
    let status = command
        .status()
        .with_context(|| format!("Running {command:?}"))?;
    if !status.success() {
        bail!("Command failed ({status}): {command:?}");
    }
    Ok(())
}
