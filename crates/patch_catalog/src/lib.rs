//! Patch catalog containing seed-independent patching data, including
//! - IPS patches pre-built from ASM
//! - item data extracted from z3-json-data.

pub use common_types::{Item, ItemKind, ItemLocationId, ItemTier, SourceRoomId};

use anyhow::{Context, Result, bail};
use common_types::{PcAddr, SnesAddr};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{BufReader, BufWriter, Read, Write},
};

const CATALOG_MAGIC: [u8; 8] = *b"Z3PATCH\0";
const CATALOG_CONFIG: bincode_next::config::Configuration = bincode_next::config::standard();

/// Write the uncompressed envelope followed by a Zstd-compressed bincode payload.
pub fn encode_catalog(
    catalog: &PatchCatalog,
    mut writer: impl Write,
    compression_level: i32,
) -> anyhow::Result<()> {
    writer.write_all(&CATALOG_MAGIC)?;
    let mut encoder = zstd::stream::write::Encoder::new(writer, compression_level)?;
    {
        let mut buffered = BufWriter::new(&mut encoder);
        bincode_next::serde::encode_into_std_write(catalog, &mut buffered, CATALOG_CONFIG)?;
        buffered.flush()?;
    }
    encoder.finish()?;
    Ok(())
}

/// Read the envelope, then stream the compressed payload into the catalog.
pub fn decode_catalog(mut reader: impl Read) -> anyhow::Result<PatchCatalog> {
    let mut envelope = [0; 8];
    reader.read_exact(&mut envelope)?;
    let decoder = zstd::stream::read::Decoder::new(reader)?;
    let mut buffered = BufReader::new(decoder);
    let catalog = bincode_next::serde::decode_from_std_read(&mut buffered, CATALOG_CONFIG)?;
    Ok(catalog)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PatchCatalog {
    /// Vanilla message slots after the initial empty message, in game-ID order.
    pub messages: Vec<Message>,
    pub patches: PatchIps,
    pub symbols: PatchSymbols,
    pub item_locations: BTreeMap<ItemLocationId, ItemLocation>,
    pub dungeon_items: DungeonItems,
    /// Encodings of the randomizer's item kinds, except dungeon items, whose receipts are in
    /// `dungeon_items`.
    pub items: BTreeMap<ItemKind, ItemEncoding>,
    /// Placement tier of each item kind that has one, except dungeon items.
    pub item_tiers: BTreeMap<ItemKind, ItemTier>,
    /// Map area of each room drawn as an overworld area.
    pub room_areas: BTreeMap<SourceRoomId, RoomArea>,
    /// Light World, then Dark World dungeons on the dungeon progress screen, in display order.
    pub dungeon_progress: [Vec<ProgressDungeon>; 2],
    /// Light World, then Dark World areas on the overworld progress screen, in display order.
    pub overworld_progress: [Vec<ProgressArea>; 2],
    /// Name of each item in fortune-teller hints.
    pub item_names: BTreeMap<Item, String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Message {
    English(Vec<u8>),
    /// Headerless ROM byte range, including the terminator.
    Original(std::ops::Range<usize>),
}

/// Order of the 8×16 tiles in english_font.2bpp, with the single-byte code of each glyph.
/// The first 30 glyphs occupy six hiragana rows of the name-entry grid. The question mark
/// and hyphen use their original codes with artwork narrowed to eight pixels.
#[rustfmt::skip]
pub const ENGLISH_GLYPHS: &[(char, u8)] = &[
    ('a', 0x00), ('b', 0x01), ('c', 0x02), ('d', 0x03), ('e', 0x04),
    ('f', 0x08), ('g', 0x09), ('h', 0x0a), ('i', 0x0b), ('j', 0x0c),
    ('k', 0x10), ('l', 0x11), ('m', 0x12), ('n', 0x13), ('o', 0x14),
    ('p', 0x18), ('q', 0x19), ('r', 0x1a), ('s', 0x1b), ('t', 0x1c),
    ('u', 0x20), ('v', 0x21), ('w', 0x22), ('x', 0x23), ('y', 0x24),
    ('z', 0x28), ('+', 0x29), (':', 0x2a), (';', 0x2b), ('.', 0x2c),
    ('?', 0xc6), ('-', 0xc9),
];

/// BG3 palette of each HUD key slot's tile, and whether it is tile $15, which draws the key's
/// body in color 2 rather than color 1, as in KeySlotTiles in paired_keys.asm.
pub const KEY_SLOT_COLORS: [(u8, bool); 8] = [
    (2, false), // yellow
    (0, false), // orange
    (0, true),  // light gray
    (5, true),  // tan
    (5, false), // red
    (3, false), // blue
    (4, true),  // dark gray
    (7, false), // green
];

/// Characters drawn in a Small Key's HUD color. Glyphs $100 onward hold two sets of them in
/// this order, unused by the English text: the first with the body in color 1, as on the HUD
/// key tile $71, and the second in color 2, as on tile $15, both outlined in color 3. A message
/// draws glyph $1xx with `{GLYPH:xx}`.
pub const KEY_GLYPH_CHARACTERS: [char; 11] =
    ['k', 'e', 'y', '1', '2', '3', '4', '5', '6', '7', '8'];

/// Wrap plain English text for a message box, honoring explicit newlines and pausing every three rows.
pub fn wrap_message(text: &str) -> String {
    const ROW_WIDTH: usize = 19;

    let mut rows = Vec::new();
    for line in text.split('\n') {
        let mut row = String::new();
        let mut width = 0;
        for word in line.split_ascii_whitespace() {
            let word_width = word.chars().count();
            if width != 0 {
                if width + 1 + word_width <= ROW_WIDTH {
                    row.push(' ');
                    width += 1;
                } else {
                    rows.push(std::mem::take(&mut row));
                    width = 0;
                }
            }
            row.push_str(word);
            width += word_width;
        }
        rows.push(row);
    }

    let mut wrapped = String::new();
    for (index, row) in rows.iter().enumerate() {
        wrapped.push_str(match index {
            0 => "",
            1 => "{L2}",
            2 => "{L3}",
            n if n % 3 == 0 => "{WAIT}{SCROLL}",
            _ => "{SCROLL}",
        });
        wrapped.push_str(row);
    }
    wrapped
}

/// Encode message text, with `{...}` codes as in `data/english_messages.json`, and terminate it.
pub fn encode_message(mut text: &str) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    while let Some(ch) = text.chars().next() {
        text = &text[ch.len_utf8()..];
        if ch == '{' {
            let (code, rest) = text.split_once('}').context("unterminated message code")?;
            text = rest;
            if let Some((name, value)) = code.split_once(':') {
                let arg = u8::from_str_radix(value, 16)
                    .with_context(|| format!("invalid parameter in {{{code}}}"))?;
                let prefix: &[u8] = match name {
                    "SPEED" => &[0xfc],
                    "WINDOW" => &[0xfe, 0x6b],
                    "VAR" => &[0xfe, 0x6c],
                    "POS" => &[0xfe, 0x6d],
                    "NOTEXT" => &[0xfe, 0x6e],
                    "COLOR" => &[0xfe, 0x77],
                    "PAUSE" => &[0xfe, 0x78],
                    "SOUND" => &[0xfe, 0x79],
                    "GLYPH" => &[0xfd],
                    _ => bail!("unknown code {{{code}}}"),
                };
                bytes.extend_from_slice(prefix);
                bytes.push(arg);
                continue;
            }
            let command: &[u8] = match code {
                "L1" => &[0xf7],
                "L2" => &[0xf8],
                "L3" => &[0xf9],
                "SCROLL" => &[0xf6],
                "WAIT" => &[0xfa],
                "CMD67" => &[0xfe, 0x67],
                "CHOICE" => &[0xfe, 0x68],
                "ITEMSELECT" => &[0xfe, 0x69],
                "LINK" => &[0xfe, 0x6a],
                "CHOICE3" => &[0xfe, 0x71],
                "CHOICE2" => &[0xfe, 0x72],
                "HEART_1/4" => &[0xe5, 0xe7],
                "HEART_2/4" => &[0xe6, 0xe7],
                "HEART_3/4" => &[0xe8, 0xe9],
                "HEART_4/4" => &[0xea, 0xeb],
                "GD2" => &[0xd2],
                "GD3" => &[0xd3],
                "GDD" => &[0xdd],
                "GDE" => &[0xde],
                "GDF" => &[0xdf],
                _ => bail!("unknown code {{{code}}}"),
            };
            bytes.extend_from_slice(command);
            continue;
        }
        bytes.push(get_glyph(ch)?);
    }
    bytes.push(0xfb);
    Ok(bytes)
}

/// Return the single-byte glyph code of a message character.
pub fn get_glyph(ch: char) -> Result<u8> {
    Ok(match ch {
        'A'..='Z' => 0xaa + (ch as u8 - b'A'),
        '0'..='9' => 0xa0 + (ch as u8 - b'0'),
        ' ' | '　' => 0xff,
        '↑' => 0xe0,
        '↓' => 0xe1,
        '→' => 0xe2,
        '←' => 0xe3,
        '▶' => 0xe4,
        '!' => 0xc7,
        ',' => 0xc8,
        '\'' => 0xd8,
        _ => {
            ENGLISH_GLYPHS
                .iter()
                .find(|(letter, _)| *letter == ch)
                .with_context(|| format!("unknown character {ch:?}"))?
                .1
        }
    })
}

/// Small Keys, Big Keys, and dungeon and overworld Maps, each with its own receipt ID that identifies its
/// door, dungeon, or world.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DungeonItems {
    /// Receipt ID of each Small Key, Big Key, and Map.
    pub receipts: BTreeMap<Item, u8>,
    /// Door index of four native door slots per dungeon supertile. $FF selects the Big Key check.
    pub locks: Vec<u8>,
    /// Top-left of each lock symbol in pixels from its cell's origin, indexed by door index.
    pub lock_positions: Vec<[i8; 2]>,
    /// Encoded messages numbered from the first wrong-key message ID: one per HUD key slot for
    /// a lock touched without its key, then one per receipt ID from the first Small Key receipt,
    /// empty for an unused receipt ID.
    pub messages: Vec<Vec<u8>>,
    /// Eight HUD slot door indices per vanilla dungeon ($040C / 2). $FF is unused.
    pub hud_slots: Vec<u8>,
    /// The `shortName` of each HUD slot's door, parallel to `hud_slots`, and empty where unused.
    pub hud_slot_names: Vec<String>,
}

/// A name on the overworld progress screen and the item locations whose symbols it labels.
/// Positions are the tile column and row of the top-left of the name's or symbol's 8×8 cell.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProgressArea {
    /// Drawn as written, in the small font.
    pub name: String,
    pub position: [u8; 2],
    /// Each item location and the position of its symbol.
    pub locations: Vec<(ItemLocationId, [u8; 2])>,
}

/// A dungeon on the dungeon progress screen.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProgressDungeon {
    pub room_id: SourceRoomId,
    /// Dungeon name, drawn in uppercase except for "of".
    pub name: String,
    /// Row of its HUD key slots and saved dungeon item bits ($040C / 2).
    pub row: u8,
    /// Vanilla dungeon map rows ($040C / 2) whose floors make up its map's floor list, from the
    /// bottom.
    pub map_rows: Vec<u8>,
    /// Floor of its main entrance, as Link's floor number $A4 in its last map row: 0 for 1F and
    /// -1 for B1.
    pub entrance_floor: i8,
    /// Item locations in display order, excluding the boss prize.
    pub locations: Vec<ItemLocationId>,
    /// Each location's symbol position on the dungeon map: the top-left of its 8×8 OBJ, in pixels
    /// from the top-left of its supertile's 32×32 cell.
    pub map_positions: Vec<[u8; 2]>,
    pub stairs: Vec<MapStair>,
}

/// A staircase arrow's top-left in pixels from the supertile's 32×32 cell.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MapStair {
    pub supertile: u8,
    pub direction: StairDirection,
    /// Door index whose spent bit reveals this arrow, if locked.
    pub key: Option<u8>,
    pub position: [i8; 2],
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StairDirection {
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct RoomArea {
    /// Vanilla map ID of the room's top-left Light World screen, or of its special area.
    /// An overworld room's Dark World area ID adds $40.
    pub area_id: u8,
    /// Width and height in map cells.
    pub size: [u8; 2],
}

/// A complete IPS payload with its diagnostic name.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ips {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// Complete IPS payloads, with fields named after their ASM filename stems.
/// Patches remain separate so the patcher can detect conflicting writes.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchIps {
    pub bg3_tilemap: Ips,
    pub capacity_upgrades: Ips,
    pub chest_game: Ips,
    pub digging_game: Ips,
    pub progress_screens: Ips,
    pub endgame: Ips,
    pub disable_quickwarp: Ips,
    pub fastrom_base: Ips,
    pub fairy_ponds: Ips,
    pub fortune_teller: Ips,
    pub fastrom_extra: Ips,
    pub fast_desert_statues: Ips,
    pub fast_text: Ips,
    pub heart_color: Ips,
    pub ui_graphics: Ips,
    pub item_inventory: Ips,
    pub item_menu_layout: Ips,
    pub item_menu_toggle: Ips,
    pub keep_speed: Ips,
    pub messages: Ips,
    pub paired_keys: Ips,
    pub item_placements: Ips,
    pub mirror_bg1_hdma: Ips,
    pub mothula_sword: Ips,
    pub nmi_optimize: Ips,
    pub new_game: Ips,
    pub overworld_animations: Ips,
    pub overworld_assets: Ips,
    pub overworld_bg_color: Ips,
    pub overworld_bg_tilemaps: Ips,
    pub overworld_bounds: Ips,
    pub overworld_camera_alignment: Ips,
    pub overworld_cutscenes: Ips,
    pub overworld_dynamic_tiles: Ips,
    pub overworld_entrances: Ips,
    pub overworld_lightning: Ips,
    pub overworld_music: Ips,
    pub overworld_map16_graphics: Ips,
    pub overworld_map16_properties: Ips,
    pub overworld_map_data: Ips,
    pub overworld_sprites: Ips,
    pub overworld_topology: Ips,
    pub overworld_vram: Ips,
    pub overworld_world_map: Ips,
    pub reduced_flashing: Ips,
    pub reduced_rain_noise: Ips,
    pub msu: Ips,
    pub disable_music: Ips,
    pub instant_pause_menu: Ips,
    pub instant_bottle_submenu: Ips,
    pub navigate_empty_slots: Ips,
    pub allow_diagonal_movement: Ips,
    pub cycle_through_bottles: Ips,
    pub quick_boot: Ips,
    pub quickswap: Ips,
    pub grid_quickswap: Ips,
    pub great_fairy_magic: Ips,
    pub rom_size: Ips,
    pub shared_link_palette: Ips,
    pub spike_damage: Ips,
    pub throne_room: Ips,
    pub world_state: Ips,
}

/// Exported ASM interface consumed by Rust. Addresses are SNES addresses,
/// not ROM file offsets. Field names match the explicit ASM export names.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchSymbols {
    pub catfish_item: SnesAddr,
    pub king_zora_item: SnesAddr,
    pub fairy_items: SnesAddr,
    pub loose_items: SnesAddr,
    pub paired_key_locks: SnesAddr,
    pub generated_message_pointers: SnesAddr,
    pub generated_message_data: SnesAddr,
    pub dungeon_key_slots: SnesAddr,
    pub glyph_offsets: SnesAddr,
    pub message_pointers: SnesAddr,
    pub fortune_prices: SnesAddr,
    pub fortune_message_pointers: SnesAddr,
    pub fortune_hints: SnesAddr,
    pub fortune_message_data: SnesAddr,
    pub item_receipt_tables: SnesAddr,
    pub item_graphics: SnesAddr,
    pub starting_state: SnesAddr,
    pub capacity_upgrade_sizes: SnesAddr,
    pub crystal_requirements: SnesAddr,
    pub fast_ganon: SnesAddr,
    pub start_outdoors: SnesAddr,
    pub start_special_entry: SnesAddr,
    pub chest_game_winning_chest: SnesAddr,
    pub digging_game_spot: SnesAddr,
    pub digging_game_quadrant: SnesAddr,
    pub theme_flat_map16_data: SnesAddr,
    pub flat_map16_screen_pointers: SnesAddr,
    pub bg1_flat_map16_screen_pointers: SnesAddr,
    pub area_80_bg1_flat_map16_pointers: SnesAddr,
    pub generated_bg1_enabled: SnesAddr,
    pub lost_woods_clear_bg1_flat_map16_pointers: SnesAddr,
    pub rain_contexts: SnesAddr,
    pub rain_flat_map16_pointers: SnesAddr,
    pub rain_tilemaps: SnesAddr,
    pub slot_to_area: SnesAddr,
    pub area_to_anchor: SnesAddr,
    pub world_map_graphics: SnesAddr,
    pub world_map_tilemaps: SnesAddr,
    pub world_cloud_tilemaps: SnesAddr,
    pub world_cloud_edges: SnesAddr,
    pub tower_sprites: SnesAddr,
    pub prize_door_screens: SnesAddr,
    pub map_markers: SnesAddr,
    pub map_marker_graphics: SnesAddr,
    pub intro_map_graphics: SnesAddr,
    pub intro_map_tilemap: SnesAddr,
    pub world_map_palettes: SnesAddr,
    pub progress_characters: SnesAddr,
    pub progress_tilemaps: SnesAddr,
    pub progress_palettes: SnesAddr,
    pub progress_table: SnesAddr,
    pub progress_cursor: SnesAddr,
    pub dungeon_map_table: SnesAddr,
    pub dungeon_map_pages: SnesAddr,
    pub dungeon_map_floors: SnesAddr,
    pub dungeon_map_rooms: SnesAddr,
    pub dungeon_map_room_graphics: SnesAddr,
    pub dungeon_map_symbols: SnesAddr,
    pub dungeon_map_legends: SnesAddr,
    pub map_fade_steps: SnesAddr,
    pub button_hints: SnesAddr,
    pub heart_color: SnesAddr,
    pub horizontal_slots: SnesAddr,
    pub grid_navigation: SnesAddr,
    pub ui_characters: SnesAddr,
    pub key_pickup_message: SnesAddr,
    pub other_item_messages: SnesAddr,
    pub crystal_cutscenes: SnesAddr,
    pub shared_exploration: SnesAddr,
    pub theme_background_colors: SnesAddr,
    pub overworld_area_record_variant_pointers: SnesAddr,
    pub overworld_asset_data: SnesAddr,
    pub map16_top_left: SnesAddr,
    pub map16_top_right: SnesAddr,
    pub map16_bottom_left: SnesAddr,
    pub map16_bottom_right: SnesAddr,
    pub map16_property_top_left: SnesAddr,
    pub map16_property_top_right: SnesAddr,
    pub map16_property_bottom_left: SnesAddr,
    pub map16_property_bottom_right: SnesAddr,
    pub dynamic_tile_group_pointers: SnesAddr,
    pub cutscene_pointers: SnesAddr,
    pub overworld_overlay_pointers: SnesAddr,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemLocation {
    /// Unheadered ROM file offsets read from `itemAddress` or derived for prizes.
    /// Ordinary pickups receive the item's receipt ID as a single address.
    /// Dungeon prizes have six offsets, in the same order as
    /// `ItemEncoding::prize_patch_bytes`. Loose-key carriers receive their
    /// receipt ID in a table indexed by supertile.
    /// Non-chest addresses may refer to data consumed by the item-placement ASM.
    pub rom_addresses: Vec<PcAddr>,
    /// Saved flag set when the location's item is collected.
    pub collected_flag: CollectedFlag,
    /// Whether the location's vanilla item is a key from a pot, block, or enemy.
    pub key_drop: bool,
    /// Whether the location is a big chest.
    pub big_chest: bool,
    /// Underworld room where Link receives the item, if any.
    pub supertile: Option<u16>,
    /// Place named by a fortune-teller hint at `Region` detail.
    pub region_name: String,
    /// Place named by a fortune-teller hint at `Location` detail.
    pub place_name: String,
    /// Where a fortune-teller hint marks the location on the world map.
    pub hint_marker: HintMarker,
}

/// Where a fortune-teller hint marks an item location on the world map.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct HintMarker {
    /// Overworld room containing the location or the entrance to its interior, whose area
    /// center marks a hint at `Region` detail.
    pub room_id: SourceRoomId,
    pub dark_world: bool,
    /// The spot in that room marking a hint at `Location` detail.
    pub spot: HintSpot,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum HintSpot {
    /// The item itself, sitting on the overworld.
    Item,
    /// A door or pit entrance, by ROM entrance ID.
    Entrance(u8),
    /// The transition into the room's special area.
    SpecialArea,
}

/// A saved flag that marks an item location as collected.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum CollectedFlag {
    /// A chest: the bit of its index in its room's saved flags, from the vanilla chest table
    /// entry before its item address.
    Chest,
    /// A dungeon prize: the ownership bit of the placed pendant or crystal.
    Prize,
    /// Any of the `mask` bits of the word at `$7E0000 + address`.
    Saved { address: u16, mask: u16 },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemEncoding {
    pub receipt_id: u8,
    /// Locally derived dungeon-prize bytes, paired with the location's six offsets.
    pub prize_patch_bytes: Option<[u8; 6]>,
}
