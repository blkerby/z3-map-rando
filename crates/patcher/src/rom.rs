//! ROM assembly shared by native and future browser callers.

use crate::{
    Patcher, PcAddr, SeedData, SnesAddr, asset_bundle,
    import::{FlatMap16, Importer},
    retiling as theme, verify_vanilla_rom,
};
use anyhow::{Context, Result, ensure};
use common_types::{Item, ItemKind};
use link_sprite::LinkSprite;
use patch_catalog::PatchCatalog;
use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{RngCore, SeedableRng};
use retiling_catalog::{RetilingCatalog, SecretKind};
use seed_data::{
    CustomizationSettings, FaceButton, GridActivation, HeartBeep, OverworldRoomPlacement,
    Quickswap, StartingBoomerang, StartingBottle, StartingBow, StartingOcarina, WorldLayout,
};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

// Temporary address space used only to split the importer's vanilla flat maps.
const VANILLA_FLAT_MAPS_START: SnesAddr = SnesAddr(0xb88000);
const BANK_SIZE: usize = 0x8000;
// The digging game's 16x8 field of Map16 cells, by its top-left cell in area $68.
const DIGGING_GAME_AREA: usize = 0x68;
const DIGGING_GAME_FIELD_COLUMN: usize = 9;
const DIGGING_GAME_FIELD_ROW: usize = 9;

/// Choices applied while patching, independently of saved generation settings.
#[derive(Clone, Debug)]
pub struct PatchSettings {
    pub customization: CustomizationSettings,
    /// Sprite replacing Link's vanilla one.
    pub link_sprite: Option<LinkSprite>,
    /// Where a new save first loads, instead of Link's House.
    pub start_location: Option<crate::StartLocation>,
    /// Skip the title, file select, and name entry, starting a new game in save slot 1.
    pub quick_boot: bool,
}

/// Random choices made while patching. Each choice requests its own RNG under a unique key and
/// draws from it only for that choice, so adding or changing one choice never affects another.
/// ChaCha8's output is stable across versions and platforms, so every build patches a seed alike.
struct PatchRandomness {
    generated_at: String,
}

impl PatchRandomness {
    /// Return an RNG seeded from the SHA-256 of `key` joined with the generation timestamp.
    fn create_rng(&self, key: &str) -> impl RngCore {
        ChaCha8Rng::from_seed(Sha256::digest(format!("{key}:{}", self.generated_at)).into())
    }
}

struct FlatMapTables {
    flat: FlatMap16,
    bg1_pointers: Vec<u8>,
    area_80_bg1_pointers: Vec<u8>,
    lost_woods_clear_bg1_pointers: Vec<u8>,
    rain_pointers: Vec<u8>,
}

/// Message ID of each sign that gives directions, and the vanilla map ID of the screen it is on.
const DIRECTION_SIGNS: [(usize, u8); 25] = [
    (57, 0x19),  // Kakariko Village, the middle screen of the three with signs
    (58, 0x0a),  // Mountain Entrance
    (59, 0x10),  // Lost Woods Entrance
    (60, 0x24),  // Hyrule Castle
    (61, 0x16),  // Magic Shop
    (62, 0x0b),  // Tower of Hera
    (63, 0x2d),  // Camper's Bridge
    (64, 0x12),  // Sanctuary Pond
    (65, 0x3b),  // Swamp Ruins
    (66, 0x1d),  // Eastern Bridge
    (67, 0x25),  // Badlands
    (68, 0x35),  // Lake Hylia
    (69, 0x3a),  // Lockpicker's Corridor
    (70, 0x02),  // Lumberjack's Home
    (71, 0x11),  // Fortune Teller's Hut
    (174, 0x17), // Pegasus Rock Path
    (166, 0x4a), // Bumper Cave
    (167, 0x4f), // Lake of Ill Omen
    (168, 0x51), // Dark Fortune Teller
    (169, 0x52), // Empty Pond
    (170, 0x65), // Dark Badlands
    (171, 0x6d), // Ice Lake Bridge
    (172, 0x7b), // Swamp Palace
    (175, 0x57), // Dark Bonk Rock Path
    (173, 0x59), // Village of Outcasts, between the two screens with signs
];

/// Return the text of a sign pointing from the center of its screen toward the destinations in
/// its world, one per row, omitting the area the sign is in.
fn format_direction_sign(layout: &WorldLayout, screen: u8) -> String {
    // Clockwise from east.
    const ARROWS: [&str; 8] = [
        "→",
        "{GLYPH:F1}",
        "↓",
        "{GLYPH:F2}",
        "←",
        "{GLYPH:F3}",
        "↑",
        "{GLYPH:F0}",
    ];
    // Name and Light World map ID of each destination.
    let destinations = if screen < 0x40 {
        [
            ("Kakariko Village", 0x18),
            ("Hyrule Castle", 0x1b),
            ("Sanctuary", 0x13),
        ]
    } else {
        [
            ("Skull Woods", 0x00),
            ("Turtle Rock", 0x07),
            ("Hype Cave", 0x34),
        ]
    };
    let (screen_x, screen_y) = (screen % 8, screen % 0x40 / 8);
    // Centers in half screens.
    let mut sign = [0; 2];
    let mut sign_area = 0;
    let mut targets = [[0; 2]; 3];
    for room in &layout.rooms {
        let [width, height] = room.size;
        let (x, y) = (room.position % 8, room.position / 8);
        let (vanilla_x, vanilla_y) = (room.vanilla_map_id % 8, room.vanilla_map_id / 8);
        if (vanilla_x..vanilla_x + width).contains(&screen_x)
            && (vanilla_y..vanilla_y + height).contains(&screen_y)
        {
            sign = [
                2 * (x + screen_x - vanilla_x) + 1,
                2 * (y + screen_y - vanilla_y) + 1,
            ];
            sign_area = room.vanilla_map_id;
        }
        for (target, (_, area)) in targets.iter_mut().zip(destinations) {
            if room.vanilla_map_id == area {
                *target = [2 * x + width, 2 * y + height];
            }
        }
    }
    let mut text = String::new();
    let mut row = 1;
    for (target, (name, area)) in targets.iter().zip(destinations) {
        if area == sign_area {
            continue;
        }
        let dx = f64::from(target[0]) - f64::from(sign[0]);
        let dy = f64::from(target[1]) - f64::from(sign[1]);
        let direction = (dy.atan2(dx) / std::f64::consts::FRAC_PI_4).round() as i32;
        let arrow = ARROWS[direction.rem_euclid(8) as usize];
        text += &format!("{{L{row}}}{arrow} {name}");
        row += 1;
    }
    text
}

fn write_messages(
    patcher: &mut Patcher,
    rom: &[u8],
    layout: &WorldLayout,
    catalog: &PatchCatalog,
    seed: &SeedData,
    fast_text: bool,
) -> Result<()> {
    let mut signs = BTreeMap::new();
    for (id, screen) in DIRECTION_SIGNS {
        let text = format_direction_sign(layout, screen);
        signs.insert(id, patch_catalog::encode_message(&text)?);
    }
    for room in &seed.rooms {
        for placement in &room.items {
            let Some((id, _)) = crate::items::get_inscription(room.room_id.0, placement.item_id)
            else {
                continue;
            };
            let action = if id == 0xb5 {
                "Gather the pendants"
            } else {
                "Raise the Master Sword"
            };
            let text = if placement.item == Item::Nothing {
                format!("{action} and receive nothing.")
            } else {
                let name = &catalog.item_names[&placement.item];
                format!("{action} and receive the {name}.")
            };
            signs.insert(
                id,
                patch_catalog::encode_message(&patch_catalog::wrap_message(&text))?,
            );
        }
    }
    let mut stream = Vec::new();
    let mut pointers = vec![0x00, 0x80]; // Message zero starts at $8000.
    for (id, message) in catalog.messages.iter().enumerate() {
        if let Some(bytes) = signs.get(&id) {
            stream.extend_from_slice(bytes);
        } else {
            match message {
                patch_catalog::Message::English(bytes) => stream.extend_from_slice(bytes),
                patch_catalog::Message::Original(range) => {
                    stream.extend_from_slice(&rom[range.clone()])
                }
            }
        }
        // Each end is the next message's start, including the final end-of-stream entry.
        pointers.extend_from_slice(&((0x8000 + stream.len()) as u16).to_le_bytes());
    }
    ensure!(
        stream.len() <= 0x7356,
        "message stream overlaps the command-length tables by {} bytes",
        stream.len() - 0x7356
    );
    let mut context = patcher.context("message stream");
    context.write(SnesAddr(0x9c8000).to_pc(), stream)?;
    context.write(catalog.symbols.message_pointers.to_pc(), pointers)?;
    // The opening plaques run on a fixed frame timer. Leave four seconds to read the last line.
    let intro_frames: u16 = if fast_text { 1659 } else { 2259 };
    context.write(
        SnesAddr(0x8cedc0).to_pc(),
        intro_frames.to_le_bytes().to_vec(),
    )
}

/// Create a ROM from saved choices using the current catalogs.
pub fn patch_rom(
    rom: &[u8],
    seed: &SeedData,
    retiling: &RetilingCatalog,
    patches: &PatchCatalog,
    settings: &PatchSettings,
) -> Result<Vec<u8>> {
    if let Some(resolved) = &retiling.resolved {
        ensure!(
            resolved.seed_name == seed.metadata.seed_name,
            "retiling catalog is for seed {}, expected {}",
            resolved.seed_name,
            seed.metadata.seed_name
        );
    }
    verify_vanilla_rom(rom)?;
    let mut output = rom.to_vec();
    // The theme's import reads vanilla data through the FastROM base.
    let mut fastrom_base = Patcher::default();
    fastrom_base.use_ips(&patches.patches.fastrom_base)?;
    fastrom_base.apply(&mut output)?;
    let layout = resolve_world_layout(seed, patches)?;
    let mut importer = Importer::new(output.clone())?;
    let compiled = compile_theme(
        &mut importer,
        &layout,
        retiling,
        seed.metadata.rng_seed.parse()?,
        settings.customization.message_boxes.fast_cutscenes,
    )?;
    let mut patcher = Patcher::default();
    write_theme(&mut patcher, &mut importer, &compiled, patches)?;
    apply_base_patches(&mut patcher, patches)?;
    crate::topology::apply_topology(&mut patcher, &output, &layout, &compiled.entrances, patches)?;
    if let Some(location) = &settings.start_location {
        crate::start_location::write_start_location(
            &mut patcher,
            &layout,
            location,
            &compiled.entrances,
            patches,
        )?;
    }
    if settings.quick_boot {
        patcher.use_ips(&patches.patches.quick_boot)?;
    }
    crate::items::apply_items(&mut patcher, rom, &seed.rooms, patches)?;
    crate::fortune_teller::write_fortune_teller(&mut patcher, rom, seed, patches)?;
    let randomness = PatchRandomness {
        generated_at: seed.metadata.generated_at.clone(),
    };
    write_chest_game(&mut patcher, &randomness, patches)?;
    write_digging_game(&mut patcher, &randomness, &compiled, patches)?;
    write_messages(
        &mut patcher,
        rom,
        &layout,
        patches,
        seed,
        settings.customization.menu_speed.fast_text,
    )?;
    crate::graphics::repack_font(&mut patcher, rom, patches.symbols.glyph_offsets)?;
    crate::progress_screens::write_progress_screens(&mut patcher, rom, &importer, seed, patches)?;
    if seed.settings.cross_room_dash {
        patcher.use_ips(&patches.patches.keep_speed)?;
    }
    write_starting_state(&mut patcher, seed, patches)?;
    write_capacity_upgrade_sizes(&mut patcher, seed, patches)?;
    write_endgame(&mut patcher, seed, patches)?;
    write_ui_characters(&mut patcher, &importer, &settings.customization, patches)?;
    write_customization(&mut patcher, &settings.customization, patches)?;
    if let Some(sprite) = &settings.link_sprite {
        let mut context = patcher.context("Link sprite");
        context.write(SnesAddr(0x908000).to_pc(), sprite.graphics.clone())?;
        context.write(SnesAddr(0x9bd308).to_pc(), sprite.mail_palettes.clone())?;
        context.write(SnesAddr(0x9bedf5).to_pc(), sprite.glove_colors.clone())?;
    }
    #[cfg(feature = "check-rom-map")]
    patcher.check_rom_map()?;
    output.resize(4 * 1024 * 1024, 0);
    patcher.apply(&mut output)?;
    finalize_rom(&mut output)?;
    Ok(output)
}

/// Apply the UI graphics patch and write the BG3 UI characters it uploads: vanilla
/// sheets $6A, $6B and $69, holding characters $000-$17F, with this ROM's additions.
fn write_ui_characters(
    patcher: &mut Patcher,
    importer: &Importer,
    customization: &CustomizationSettings,
    patches: &PatchCatalog,
) -> Result<()> {
    patcher.use_ips(&patches.patches.ui_graphics)?;
    let mut characters = Vec::new();
    for sheet in [0x6a, 0x6b, 0x69] {
        characters.extend(importer.read_sprite_sheet_data(sheet)?);
    }
    // paired_keys.asm: a color-2 key ($15), made by swapping the bitplanes of the
    // vanilla key ($71), and the uncollected dot and spent checkmark ($16-$17), outlined in
    // black (color 3).
    for row in 0..8 {
        characters[0x150 + row * 2] = characters[0x710 + row * 2 + 1];
        characters[0x150 + row * 2 + 1] = characters[0x710 + row * 2];
    }
    characters[0x160..0x180].copy_from_slice(include_bytes!("../../../data/hud_key_tiles.bin"));
    // heart_color.asm: swap the heart characters' ($A0-$A4) pixel indices 1 and 3.
    for row in (0xa00..0xa50).step_by(2) {
        characters[row + 1] ^= characters[row];
    }
    // item_menu_toggle.asm: the Y badge (from data/item_icons/y-badge.png) in an
    // unused Katakana slot ($150).
    characters[0x1500..0x1510].copy_from_slice(include_bytes!("../../../data/y_badge_tile.bin"));
    if let Quickswap::Grid = customization.item_selection.quickswap {
        // Grid's characters fill unused kana slots, packed in this order.
        let mut tiles = include_bytes!("../../../data/grid_tiles.bin").as_slice();
        for (first, count) in [(0x000, 21), (0x018, 17), (0x02d, 6), (0x151, 47)] {
            let (grid_characters, rest) = tiles.split_at(count * 16);
            characters[first * 16..(first + count) * 16].copy_from_slice(grid_characters);
            tiles = rest;
        }
    }
    patcher
        .context("UI characters")
        .write(patches.symbols.ui_characters.to_pc(), characters)
}

/// Apply the chest game patch and write its winning chest.
fn write_chest_game(
    patcher: &mut Patcher,
    randomness: &PatchRandomness,
    patches: &PatchCatalog,
) -> Result<()> {
    patcher.use_ips(&patches.patches.chest_game)?;
    let mut rng = randomness.create_rng("chest_game");
    let winning_chest = (rng.next_u32() % 16) as u8;
    patcher.context("chest game winning chest").write(
        patches.symbols.chest_game_winning_chest.to_pc(),
        vec![winning_chest],
    )
}

/// Apply the digging game patch and write its item's cell, chosen among the field's diggable
/// cells in the compiled theme, and that cell's quadrant.
fn write_digging_game(
    patcher: &mut Patcher,
    randomness: &PatchRandomness,
    compiled: &theme::CompiledTheme,
    patches: &PatchCatalog,
) -> Result<()> {
    patcher.use_ips(&patches.patches.digging_game)?;
    let cells = find_digging_game_cells(compiled)?;
    ensure!(
        !cells.is_empty(),
        "the digging game field has no diggable cell"
    );
    let mut rng = randomness.create_rng("digging_game");
    let (x, y) = cells[rng.next_u32() as usize % cells.len()];
    let offset = (DIGGING_GAME_FIELD_ROW + y) * 0x80 + (DIGGING_GAME_FIELD_COLUMN + x) * 2;
    let quadrant = x / 8 + y / 4 * 2;
    let mut context = patcher.context("digging game item cell");
    context.write(
        patches.symbols.digging_game_spot.to_pc(),
        (offset as u16).to_le_bytes().to_vec(),
    )?;
    context.write(
        patches.symbols.digging_game_quadrant.to_pc(),
        vec![quadrant as u8],
    )
}

/// Write the starting inventory and game state.
fn write_starting_state(
    patcher: &mut Patcher,
    seed: &SeedData,
    patches: &PatchCatalog,
) -> Result<()> {
    let starting = &seed.settings.starting_state;
    let equipment = &starting.equipment;
    let resources = &starting.resources;
    let counts = equipment.count_items();
    let mut inventory = vec![0_u8; 0x51];
    inventory[0x39] = 0xf8; // Native lift, read, talk, and pull ability flags.
    for (item, offset, value) in [
        (ItemKind::Hookshot, 0x02, 1),
        (ItemKind::FireRod, 0x05, 1),
        (ItemKind::IceRod, 0x06, 1),
        (ItemKind::Bombos, 0x07, 1),
        (ItemKind::Ether, 0x08, 1),
        (ItemKind::Quake, 0x09, 1),
        (ItemKind::Lamp, 0x0a, 1),
        (ItemKind::Hammer, 0x0b, 1),
        (ItemKind::BugCatchingNet, 0x0d, 1),
        (ItemKind::BookOfMudora, 0x0e, 1),
        (ItemKind::CaneOfSomaria, 0x10, 1),
        (ItemKind::CaneOfByrna, 0x11, 1),
        (ItemKind::Cape, 0x12, 1),
        (ItemKind::MagicMirror, 0x13, 2),
        (ItemKind::PegasusBoots, 0x15, 1),
        (ItemKind::Flippers, 0x16, 1),
        (ItemKind::MoonPearl, 0x17, 1),
        (ItemKind::HalfMagic, 0x3b, 1),
    ] {
        if counts[&item] > 0 {
            inventory[offset] = value;
        }
    }
    for (item, offset) in [
        (ItemKind::Sword, 0x19),
        (ItemKind::Shield, 0x1a),
        (ItemKind::Glove, 0x14),
        (ItemKind::Mail, 0x1b),
        (ItemKind::Boomerang, 0x01),
    ] {
        inventory[offset] = counts[&item] as u8;
    }
    inventory[0] = match equipment.bow {
        StartingBow::None => 0,
        StartingBow::Bow => {
            if resources.arrows > 0 {
                2
            } else {
                1
            }
        }
        StartingBow::Silver => {
            if resources.arrows > 0 {
                4
            } else {
                3
            }
        }
    };
    // Permanent ownership for ALTTPR-compatible autotrackers, independent of ammunition.
    inventory[0x4e] = match equipment.bow {
        StartingBow::None => 0,
        StartingBow::Bow => 0x80,
        StartingBow::Silver => 0xc0,
    };
    match equipment.boomerang {
        StartingBoomerang::None => {}
        StartingBoomerang::Blue => inventory[0x4c] |= 0x80,
        StartingBoomerang::Red => inventory[0x4c] |= 0xc0,
    }
    if equipment.mushroom {
        inventory[0x04] = 1;
        inventory[0x4c] |= 0x28;
    }
    if equipment.magic_powder {
        inventory[0x04] = 2;
        inventory[0x4c] |= 0x10;
    }
    if equipment.shovel {
        inventory[0x0c] = 1;
        inventory[0x4c] |= 0x04;
    }
    match equipment.ocarina {
        StartingOcarina::None => {}
        StartingOcarina::Inactive => {
            inventory[0x0c] = 2;
            inventory[0x4c] |= 0x02;
        }
        StartingOcarina::Active => {
            inventory[0x0c] = 3;
            inventory[0x4c] |= 0x01;
        }
    }
    let bottles = [
        resources.bottle_1,
        resources.bottle_2,
        resources.bottle_3,
        resources.bottle_4,
    ];
    // Pack owned bottles in pickup order, as the item receipt routine does.
    let mut bottle_count = 0;
    for bottle in bottles {
        inventory[0x1c + bottle_count] = match bottle {
            StartingBottle::None => continue,
            StartingBottle::Empty => 2,
            StartingBottle::RedPotion => 3,
            StartingBottle::GreenPotion => 4,
            StartingBottle::BluePotion => 5,
            StartingBottle::Fairy => 6,
            StartingBottle::Bee => 7,
            StartingBottle::GoldBee => 8,
        };
        bottle_count += 1;
    }
    if bottle_count > 0 {
        inventory[0x0f] = 1;
    }
    if equipment.pegasus_boots {
        inventory[0x39] |= 0x04;
    }
    if equipment.flippers {
        inventory[0x39] |= 0x02;
    }
    inventory[0x03] = resources.bombs;
    inventory[0x37] = resources.arrows;
    inventory[0x30] = resources.bomb_capacity;
    inventory[0x31] = resources.arrow_capacity;
    inventory[0x2c] = resources.heart_capacity * 8;
    inventory[0x2d] = inventory[0x2c];
    inventory[0x20..0x22].copy_from_slice(&resources.rupees.to_le_bytes());
    inventory[0x22..0x24].copy_from_slice(&resources.rupees.to_le_bytes());
    // The Compass and Map words hold a bit per dungeon row from bit 15, then the Light World's and
    // Dark World's.
    for (offset, dungeons, overworld) in [
        (
            0x24,
            starting.maps.dungeon_compasses,
            starting.maps.overworld_compasses,
        ),
        (
            0x28,
            starting.maps.dungeon_maps,
            starting.maps.overworld_maps,
        ),
    ] {
        let mut owned = 0u16;
        if dungeons {
            owned |= 0xfffc;
        }
        if overworld {
            owned |= 0x0003;
        }
        inventory[offset..offset + 2].copy_from_slice(&owned.to_le_bytes());
    }
    inventory[0x50] = 2; // Game state: Zelda rescued.
    patcher
        .context("starting state")
        .write(patches.symbols.starting_state.to_pc(), inventory)
}

/// Write the bomb and arrow capacity upgrade sizes.
fn write_capacity_upgrade_sizes(
    patcher: &mut Patcher,
    seed: &SeedData,
    patches: &PatchCatalog,
) -> Result<()> {
    patcher.context("capacity upgrade sizes").write(
        patches.symbols.capacity_upgrade_sizes.to_pc(),
        vec![
            seed.settings.item_pool.bomb_upgrade_size,
            seed.settings.item_pool.arrow_upgrade_size,
        ],
    )
}

/// Write the crystal requirements and the Fast Ganon flag.
fn write_endgame(patcher: &mut Patcher, seed: &SeedData, patches: &PatchCatalog) -> Result<()> {
    let endgame = &seed.settings.endgame;
    let mut ganon_crystals = endgame.ganon_crystals;
    if !endgame.fast_ganon {
        // Ganon is reached through Ganon's Tower, so its requirement applies to him too.
        ganon_crystals = ganon_crystals.max(endgame.ganons_tower_crystals);
    }
    patcher.context("crystal requirements").write(
        patches.symbols.crystal_requirements.to_pc(),
        vec![
            endgame.ganons_tower_crystals,
            ganon_crystals,
            endgame.super_bomb_crystals,
        ],
    )?;
    let fast_ganon = if endgame.fast_ganon { 1 } else { 0 };
    patcher
        .context("Fast Ganon")
        .write(patches.symbols.fast_ganon.to_pc(), vec![fast_ganon])
}

/// Apply the player's customizations when saving the ROM.
fn write_customization(
    patcher: &mut Patcher,
    customization: &CustomizationSettings,
    patches: &PatchCatalog,
) -> Result<()> {
    if customization.reduced_flashing {
        patcher.use_ips(&patches.patches.reduced_flashing)?;
    }
    if customization.reduced_rain_noise {
        patcher.use_ips(&patches.patches.reduced_rain_noise)?;
    }
    if customization.music {
        patcher.use_ips(&patches.patches.msu)?;
    } else {
        patcher.use_ips(&patches.patches.disable_music)?;
    }
    // Brightness steps of the map screens' fades and of gameplay's fades to and from them:
    // 8 and 15 frames, or 4 and 8 with the fast map screen.
    let fade_steps = if customization.menu_speed.fast_map_screen {
        vec![4, 2]
    } else {
        vec![2, 1]
    };
    patcher
        .context("map fade steps")
        .write(patches.symbols.map_fade_steps.to_pc(), fade_steps)?;
    if customization.menu_speed.instant_pause_menu {
        patcher.use_ips(&patches.patches.instant_pause_menu)?;
    }
    if customization.menu_speed.instant_bottle_submenu {
        patcher.use_ips(&patches.patches.instant_bottle_submenu)?;
    }
    ensure!(
        !customization.item_selection.straight_horizontal_wrap
            || customization.item_selection.navigate_empty_slots,
        "Straight horizontal wrap requires Navigate empty slots."
    );
    if customization.item_selection.navigate_empty_slots {
        patcher.use_ips(&patches.patches.navigate_empty_slots)?;
        // Both menus use the same one-based destinations for Left and Right.
        let width = if customization.item_selection.straight_horizontal_wrap {
            5
        } else {
            20
        };
        let mut slots: Vec<u8> = (1..=20).chain(1..=20).collect();
        for row in slots[..20].chunks_mut(width) {
            row.rotate_right(1);
        }
        for row in slots[20..].chunks_mut(width) {
            row.rotate_left(1);
        }
        patcher
            .context("horizontal menu slots")
            .write(patches.symbols.horizontal_slots.to_pc(), slots)?;
    }
    if customization.item_selection.allow_diagonal_movement {
        patcher.use_ips(&patches.patches.allow_diagonal_movement)?;
    }
    if customization.item_selection.cycle_through_bottles {
        patcher.use_ips(&patches.patches.cycle_through_bottles)?;
    }
    match customization.item_selection.quickswap {
        Quickswap::Off => {}
        Quickswap::Classic => patcher.use_ips(&patches.patches.quickswap)?,
        Quickswap::Grid => {
            patcher.use_ips(&patches.patches.grid_quickswap)?;
            let empty = if customization.item_selection.navigate_empty_slots {
                1
            } else {
                0
            };
            let diagonal = if customization.item_selection.allow_diagonal_movement {
                1
            } else {
                0
            };
            let cycle_bottles = if customization.item_selection.cycle_through_bottles {
                1
            } else {
                0
            };
            let mut navigation = vec![empty, diagonal, cycle_bottles];
            let bindings = &customization.button_bindings;
            let mut used = 0;
            for button in [
                bindings.grid_quickswap_up,
                bindings.grid_quickswap_down,
                bindings.grid_quickswap_left,
                bindings.grid_quickswap_right,
            ] {
                // Bits of the new presses that Grid's MoveCursor gathers into one byte.
                let mask: u8 = match button {
                    FaceButton::B => 0x80,
                    FaceButton::Y => 0x40,
                    FaceButton::A => 0x20,
                    FaceButton::X => 0x10,
                };
                ensure!(
                    used & mask == 0,
                    "Grid quickswap button bindings must use a different button for each direction"
                );
                used |= mask;
                navigation.push(mask);
            }
            // Shoulder bits of the held buttons in $F2.
            navigation.push(match bindings.grid_quickswap_activate {
                GridActivation::L => 0x20,
                GridActivation::R => 0x10,
                GridActivation::LOrR => 0x30,
            });
            patcher
                .context("grid navigation")
                .write(patches.symbols.grid_navigation.to_pc(), navigation)?;
        }
    }
    if customization.menu_speed.fast_text {
        patcher.use_ips(&patches.patches.fast_text)?;
    }
    // Set the timer reload in frames, or change BCS to BRA to skip the beep entirely.
    let (address, value) = match customization.heart_beep {
        HeartBeep::Normal => (0x8ddc9c, 0x20),
        HeartBeep::Half => (0x8ddc9c, 0x40),
        HeartBeep::Quarter => (0x8ddc9c, 0x80),
        HeartBeep::Off => (0x8ddc8f, 0x80),
    };
    patcher
        .context("heart beep")
        .write(SnesAddr(address).to_pc(), vec![value])?;
    let rgb = u32::from_str_radix(&customization.heart_color, 16).context("parsing heart color")?;
    let bgr555 = (rgb >> 19 & 0x1f) | (rgb >> 11 & 0x1f) << 5 | (rgb >> 3 & 0x1f) << 10;
    patcher.context("heart color").write(
        patches.symbols.heart_color.to_pc(),
        (bgr555 as u16).to_le_bytes().to_vec(),
    )?;
    if customization.message_boxes.fast_cutscenes {
        patcher.use_ips(&patches.patches.fast_desert_statues)?;
        patcher
            .context("Ganon's Tower crystal orbit timer")
            .write(SnesAddr(0x899be2).to_pc(), vec![64])?;
        // Double the movement per frame in MoveTheWallALittle from $2200 to $4400.
        patcher
            .context("dungeon sliding wall speed")
            .write(SnesAddr(0x81ca68).to_pc(), vec![0x44])?;
    }
    for (name, address, enabled) in [
        (
            "key pickup message",
            patches.symbols.key_pickup_message,
            customization.message_boxes.key_pickup_message,
        ),
        (
            "other item messages",
            patches.symbols.other_item_messages,
            customization.message_boxes.other_item_messages,
        ),
        (
            "crystal cutscenes",
            patches.symbols.crystal_cutscenes,
            customization.message_boxes.crystal_cutscenes,
        ),
        (
            "shared exploration",
            patches.symbols.shared_exploration,
            customization.shared_exploration,
        ),
    ] {
        patcher
            .context(name)
            .write(address.to_pc(), vec![if enabled { 1 } else { 0 }])?;
    }
    Ok(())
}

/// Return the digging game field's cells whose quadrants are all diggable ground, by field
/// column and row.
fn find_digging_game_cells(compiled: &theme::CompiledTheme) -> Result<Vec<(usize, usize)>> {
    let field_map = compiled
        .screen_maps
        .get(&DIGGING_GAME_AREA)
        .context("the digging game area has no theme map")?;
    let mut cells = Vec::new();
    for y in 0..8 {
        for x in 0..16 {
            let cell = (DIGGING_GAME_FIELD_ROW + y) * 32 + DIGGING_GAME_FIELD_COLUMN + x;
            let id = usize::from(u16::from_le_bytes([
                field_map[cell * 2],
                field_map[cell * 2 + 1],
            ]));
            let mut diggable = true;
            for properties in &compiled.map16_properties {
                if properties[id] != 0x48 {
                    diggable = false;
                }
            }
            if diggable {
                cells.push((x, y));
            }
        }
    }
    Ok(cells)
}

/// Express the seed's room choices as map cell indexes.
pub fn resolve_world_layout(seed: &SeedData, patches: &PatchCatalog) -> Result<WorldLayout> {
    let mut rooms = Vec::new();
    for room in &seed.rooms {
        if let (Some([x, y]), Some(theme)) = (room.position, &room.theme) {
            let area = &patches.room_areas[&room.room_id];
            rooms.push(OverworldRoomPlacement {
                room_id: room.room_id,
                vanilla_map_id: area.area_id,
                position: y * 8 + x,
                size: area.size,
                theme: theme.clone(),
            });
        }
    }
    Ok(WorldLayout {
        vanilla: seed.vanilla_map,
        rooms,
        borders: seed.borders.clone(),
    })
}

/// Compile the overworld theme from vanilla data imported through the FastROM base.
fn compile_theme(
    importer: &mut Importer,
    layout: &WorldLayout,
    catalog: &RetilingCatalog,
    palette_seed: u64,
    fast_cutscenes: bool,
) -> Result<theme::CompiledTheme> {
    let tile_types = importer.tile_types()?.to_owned();
    let vanilla_tiles = importer.tiles16()?.to_owned();
    let area_assets = importer.overworld_area_assets()?;
    theme::compile(
        catalog,
        importer,
        &vanilla_tiles,
        &tile_types,
        area_assets,
        layout,
        palette_seed,
        fast_cutscenes,
    )
}

/// Write the compiled theme's maps, tables, and overworld assets, combined with vanilla data
/// imported through the FastROM base.
fn write_theme(
    patcher: &mut Patcher,
    importer: &mut Importer,
    compiled: &theme::CompiledTheme,
    patches: &PatchCatalog,
) -> Result<()> {
    let vanilla_flat = importer.flat_map16(VANILLA_FLAT_MAPS_START.get_bank())?;
    let vanilla_maps = split_flat_maps(&vanilla_flat)?;
    let credits_cool_background = importer.credits_cool_background_assets()?;
    let sprite_seed = importer.overworld_sprite_seed()?;
    let credits_overworld = importer.credits_overworld_assets(&compiled.area_assets)?;
    let flat = assemble_flat_maps(
        vanilla_maps,
        &compiled.screen_maps,
        &compiled.bg1_variants,
        &compiled.rain_maps.maps,
        patches.symbols.theme_flat_map16_data.to_pc(),
    )?;
    let bundle = asset_bundle::build(
        &compiled.area_assets,
        &credits_overworld,
        &credits_cool_background,
        &sprite_seed,
        &compiled.dynamic_tile_groups,
        &compiled.cutscenes,
        &compiled.overworld_overlays,
        &compiled.crossings,
        &patches.symbols,
    )?;
    write_flat_maps(patcher, flat, patches)?;
    write_compiled_theme(patcher, compiled, patches)?;
    // Where the game redraws each area's bombed-open entrance when the area loads.
    let mut bombable_entrances = Vec::with_capacity(0x100);
    for assets in &compiled.area_assets[..0x80] {
        let mut offset = 0;
        for secret in &assets.secrets {
            if secret.kind == SecretKind::BombableEntrance {
                offset = secret.get_map16_offset();
            }
        }
        bombable_entrances.extend_from_slice(&offset.to_le_bytes());
    }
    patcher
        .context("bombable entrance locations")
        .write(SnesAddr(0x82eb29).to_pc(), bombable_entrances)?;
    patcher
        .context("overworld asset pointer table")
        .write(bundle.pointer_table_start, bundle.pointer_table)?;
    patcher
        .context("overworld asset data")
        .write(bundle.data_start, bundle.data)
}

/// Write the flat Map16 screen maps and their main, BG1, and rain pointer tables.
fn write_flat_maps(
    patcher: &mut Patcher,
    flat: FlatMapTables,
    patches: &PatchCatalog,
) -> Result<()> {
    patcher.context("flat Map16 data").write(
        patches.symbols.theme_flat_map16_data.to_pc(),
        flat.flat.maps,
    )?;
    patcher.context("flat Map16 pointers").write(
        patches.symbols.flat_map16_screen_pointers.to_pc(),
        flat.flat.screen_pointers,
    )?;
    patcher.context("BG1 flat Map16 pointers").write(
        patches.symbols.bg1_flat_map16_screen_pointers.to_pc(),
        flat.bg1_pointers,
    )?;
    patcher.context("area $80 BG1 variant pointers").write(
        patches.symbols.area_80_bg1_flat_map16_pointers.to_pc(),
        flat.area_80_bg1_pointers,
    )?;
    patcher
        .context("generated BG1 enable marker")
        .write(patches.symbols.generated_bg1_enabled.to_pc(), vec![1])?;
    patcher
        .context("Lost Woods clear BG1 variant pointers")
        .write(
            patches
                .symbols
                .lost_woods_clear_bg1_flat_map16_pointers
                .to_pc(),
            flat.lost_woods_clear_bg1_pointers,
        )?;
    patcher.context("rain map pointers").write(
        patches.symbols.rain_flat_map16_pointers.to_pc(),
        flat.rain_pointers,
    )
}

/// Write the compiled theme's rain contexts, world maps, Map16 definitions and properties, and
/// background colors.
fn write_compiled_theme(
    patcher: &mut Patcher,
    compiled: &theme::CompiledTheme,
    patches: &PatchCatalog,
) -> Result<()> {
    patcher.context("rain contexts").write(
        patches.symbols.rain_contexts.to_pc(),
        compiled.rain_contexts.to_vec(),
    )?;
    patcher.context("rain tilemaps").write(
        patches.symbols.rain_tilemaps.to_pc(),
        compiled.rain_maps.tilemaps.concat(),
    )?;
    let mut context = patcher.context("authored world maps");
    let symbols = &patches.symbols;
    context.write(
        symbols.world_map_graphics.to_pc(),
        compiled.world_map.graphics.clone(),
    )?;
    for (index, map) in compiled.world_map.maps.iter().enumerate() {
        let world = index as u32;
        context.write(
            symbols.world_map_tilemaps.to_pc() + world * 0x2000,
            map.tilemap.clone(),
        )?;
        context.write(
            symbols.world_cloud_tilemaps.to_pc() + world * 0x2000,
            map.cloud_tilemap.clone(),
        )?;
        context.write(
            symbols.world_cloud_edges.to_pc() + world * 0x1000,
            map.cloud_edges.clone(),
        )?;
        context.write(
            symbols.world_map_palettes.to_pc() + world * 0x100,
            map.palette.clone(),
        )?;
    }
    let towers = &compiled.world_map.towers;
    let mut tower_sprites = towers.characters.clone();
    tower_sprites.extend_from_slice(&towers.palette);
    for coordinate in towers.position {
        tower_sprites.extend_from_slice(&coordinate.to_le_bytes());
    }
    tower_sprites.extend_from_slice(&towers.row.to_le_bytes());
    tower_sprites.extend_from_slice(&towers.screens.to_le_bytes());
    tower_sprites.extend_from_slice(&towers.base.to_le_bytes());
    context.write(symbols.tower_sprites.to_pc(), tower_sprites)?;
    let intro = &compiled.intro_map;
    context.write(symbols.intro_map_graphics.to_pc(), intro.graphics.clone())?;
    context.write(symbols.intro_map_tilemap.to_pc(), intro.tilemap.clone())?;
    context.write(
        symbols.world_map_palettes.to_pc() + 0x200,
        intro.palette.clone(),
    )?;

    let mut context = patcher.context("expanded Map16 definitions");
    for (start, definitions) in [
        patches.symbols.map16_top_left,
        patches.symbols.map16_top_right,
        patches.symbols.map16_bottom_left,
        patches.symbols.map16_bottom_right,
    ]
    .into_iter()
    .zip(&compiled.map16_definitions)
    {
        context.write(start.to_pc(), definitions.clone())?;
    }
    let mut context = patcher.context("Map16 quadrant properties");
    for (start, properties) in [
        patches.symbols.map16_property_top_left,
        patches.symbols.map16_property_top_right,
        patches.symbols.map16_property_bottom_left,
        patches.symbols.map16_property_bottom_right,
    ]
    .into_iter()
    .zip(&compiled.map16_properties)
    {
        context.write(start.to_pc(), properties.clone())?;
    }
    let mut background_colors = Vec::with_capacity(compiled.background_colors.len() * 2);
    for color in &compiled.background_colors {
        background_colors.extend_from_slice(&color.to_le_bytes());
    }
    patcher.context("theme background colors").write(
        patches.symbols.theme_background_colors.to_pc(),
        background_colors,
    )
}

/// Apply the patches that need no seed data or settings.
fn apply_base_patches(patcher: &mut Patcher, patches: &PatchCatalog) -> Result<()> {
    for patch in [
        &patches.patches.fastrom_extra,
        &patches.patches.rom_size,
        &patches.patches.new_game,
        &patches.patches.messages,
        &patches.patches.endgame,
        &patches.patches.world_state,
        &patches.patches.mothula_sword,
        &patches.patches.shared_link_palette,
        &patches.patches.spike_damage,
        &patches.patches.great_fairy_magic,
        &patches.patches.throne_room,
        &patches.patches.overworld_map_data,
        &patches.patches.overworld_map16_graphics,
        &patches.patches.overworld_map16_properties,
        &patches.patches.bg3_tilemap,
        &patches.patches.heart_color,
        &patches.patches.item_menu_layout,
        &patches.patches.overworld_bg_tilemaps,
        &patches.patches.overworld_camera_alignment,
        &patches.patches.nmi_optimize,
        &patches.patches.mirror_bg1_hdma,
        &patches.patches.overworld_vram,
        &patches.patches.overworld_assets,
        &patches.patches.overworld_animations,
        &patches.patches.overworld_entrances,
        &patches.patches.overworld_bg_color,
        &patches.patches.overworld_dynamic_tiles,
        &patches.patches.overworld_cutscenes,
        &patches.patches.overworld_lightning,
        &patches.patches.overworld_music,
        &patches.patches.overworld_topology,
        &patches.patches.overworld_sprites,
        &patches.patches.overworld_bounds,
        &patches.patches.overworld_world_map,
        &patches.patches.progress_screens,
    ] {
        patcher.use_ips(patch)?;
    }
    Ok(())
}

/// Update the checksum and complement after assembling the complete 4 MiB ROM.
fn finalize_rom(rom: &mut [u8]) -> Result<()> {
    let address = PcAddr(0x7fdc);
    #[cfg(feature = "check-rom-map")]
    crate::rom_map::check_write("ROM checksum", address, 4)?;
    let start = address.as_usize();
    rom[start..start + 4].copy_from_slice(&[0xff, 0xff, 0, 0]);
    let mut checksum = 0u16;
    for &byte in rom.iter() {
        checksum = checksum.wrapping_add(u16::from(byte));
    }
    rom[start..start + 2].copy_from_slice(&(!checksum).to_le_bytes());
    rom[start + 2..start + 4].copy_from_slice(&checksum.to_le_bytes());
    Ok(())
}

fn get_flat_map(flat: &FlatMap16, screen: usize) -> Result<Vec<u8>> {
    let pointer = &flat.screen_pointers[screen * 3..screen * 3 + 3];
    let map_start = SnesAddr::from_le_bytes(pointer.try_into()?).to_pc();
    let offset = usize::try_from(map_start - VANILLA_FLAT_MAPS_START.to_pc())?;
    Ok(flat.maps[offset..offset + 0x800].to_vec())
}

fn split_flat_maps(flat: &FlatMap16) -> Result<Vec<Vec<u8>>> {
    let mut maps = Vec::with_capacity(0xa0);
    for screen in 0..0xa0 {
        maps.push(get_flat_map(flat, screen)?);
    }
    Ok(maps)
}

fn assemble_flat_maps(
    mut maps: Vec<Vec<u8>>,
    replacements: &BTreeMap<usize, Vec<u8>>,
    bg1_variants: &BTreeMap<usize, Vec<theme::CompiledBg1Variant>>,
    rain_maps: &[Vec<u8>; 2],
    map_data_start: PcAddr,
) -> Result<FlatMapTables> {
    for (screen, map) in replacements {
        ensure!(
            *screen < maps.len(),
            "theme screen {screen:02X} is out of range"
        );
        maps[*screen] = map.clone();
    }

    let mut indices = BTreeMap::new();
    let mut data = Vec::new();
    let mut pointers = Vec::with_capacity(0xa0 * 3);
    for map in &maps {
        let address = intern_flat_map(map, &mut indices, &mut data, map_data_start)?;
        pointers.extend_from_slice(&address.to_le_bytes());
    }

    let mut bg1_pointers = vec![0; 0xa0 * 3];
    let mut area_80_pointers = [[0; 3]; 2];
    let mut lost_woods_clear_pointers = [[0; 3]; 10];
    for (&area, variants) in bg1_variants {
        for variant in variants {
            let lost_woods_clear = area == 0x00 && variant.name == "Woods Clear";
            let area_80_index = if area == 0x80 {
                Some(match variant.name.as_str() {
                    "Grove Fog" => 0,
                    "Bridge Shadow" => 1,
                    name => anyhow::bail!("unknown area $80 BG1 variant {name}"),
                })
            } else {
                None
            };
            for (&screen, map) in &variant.maps {
                ensure!(screen < 0xa0, "BG1 screen {screen:02X} is out of range");
                ensure!(
                    replacements.contains_key(&screen),
                    "BG1 screen {screen:02X} has no generated BG2 map"
                );
                let address = intern_flat_map(map, &mut indices, &mut data, map_data_start)?;
                if (area != 0x80 || area_80_index == Some(0)) && !lost_woods_clear {
                    let offset = screen * 3;
                    ensure!(
                        bg1_pointers[offset..offset + 3] == [0; 3],
                        "multiple BG1 maps target screen {screen:02X}"
                    );
                    bg1_pointers[offset..offset + 3].copy_from_slice(&address.to_le_bytes());
                }
                if lost_woods_clear {
                    lost_woods_clear_pointers[screen] = address.to_le_bytes();
                }
                if let Some(index) = area_80_index {
                    ensure!(
                        screen == 0x80,
                        "area $80 BG1 has unexpected map {screen:02X}"
                    );
                    area_80_pointers[index] = address.to_le_bytes();
                }
            }
        }
    }
    let mut rain_pointers = Vec::with_capacity(6);
    for map in rain_maps {
        let address = intern_flat_map(map, &mut indices, &mut data, map_data_start)?;
        rain_pointers.extend_from_slice(&address.to_le_bytes());
    }
    ensure!(
        data.len() <= 10 * BANK_SIZE,
        "flat maps exceed reserved banks C0-C9"
    );
    Ok(FlatMapTables {
        flat: FlatMap16 {
            maps: data,
            screen_pointers: pointers,
        },
        bg1_pointers,
        area_80_bg1_pointers: area_80_pointers.as_flattened().to_vec(),
        lost_woods_clear_bg1_pointers: lost_woods_clear_pointers.as_flattened().to_vec(),
        rain_pointers,
    })
}

fn intern_flat_map(
    map: &[u8],
    indices: &mut BTreeMap<Vec<u8>, usize>,
    data: &mut Vec<u8>,
    map_data_start: PcAddr,
) -> Result<SnesAddr> {
    ensure!(map.len() == 0x800);
    let index = if let Some(&index) = indices.get(map) {
        index
    } else {
        let index = indices.len();
        indices.insert(map.to_vec(), index);
        data.extend_from_slice(map);
        index
    };
    Ok((map_data_start + u32::try_from(index * 0x0800)?).to_snes())
}
