//! Pages of the dungeon and overworld progress screens (`progress_screens.asm`), one per screen
//! and world. Each page is a 256×224 BG2 image in palette 2: the background artwork, the title in
//! the vanilla dialogue font, and the dungeon or area names in `data/small_font.png`. The patcher
//! also writes the table from which the screens draw each dungeon's Small Key slots, Big Key, and
//! item location symbols, and each overworld area's item location symbols.
//!
//! The backgrounds in `data/dungeon_progress/` and `data/overworld_progress/` hold the frame and
//! the empty panel, with gaps in the frame for the screen's title and button hints. Titles use the
//! dialogue font's capitals as decoded from the input ROM, since `data/english_font.2bpp` holds
//! only lowercase and punctuation. Pages share their characters, deduplicated including flips, and
//! palette 2. Palette 3 is palette 2 with each bright symbol color replaced by its faded variant
//! and gold replaced by gray, so that adding `FADED` to a tilemap word fades a symbol or grays the
//! Big Key.
//!
//! The dungeon progress screen's cursor, `data/dungeon_progress/cursor.png`, is two OBJ characters
//! with their own palette. Each dungeon's map page is a BG2 page in the panel's color, sharing the
//! pages' characters and palette: the dungeon's name in a box built from the progress
//! background's frame tiles, and below it a box per floor, from the bottom. The floor boxes, their
//! labels, and the highlighted box are composed from the vanilla dungeon map's graphics and colors
//! in the input ROM. Each floor's record holds the vanilla stripes that redraw its box plain or
//! highlighted. Each dungeon's key legend, below the rooms, is BG3 instead: its own characters and
//! tilemap rows, which the screens upload as its page opens.
//!
//! The button hints of these screens and the overworld map, `data/button_hints.png`, are OBJ
//! characters with their own palette: L and R in 32×16 cells, then Y, B, and the
//! pressed Y in 16×16 cells. The map's portal and whirlpool markers, `data/map_portals.png` and
//! `data/whirlpools.png`, are OBJ characters, one per animation frame. The "?" of the map's
//! unrevealed prizes, `data/unknown_prize.png`, is an OBJ character in the flute numbers' colors.

use crate::{
    Patcher, SeedData,
    graphics::{decode_3bpp_tiles, decode_glyphs},
    import::Importer,
    items::get_collected_flag,
};
use anyhow::{Context, Result, bail, ensure};
use common_types::{Item, ItemLocationId, ItemTier, SnesAddr};
use patch_catalog::{PatchCatalog, ProgressDungeon, StairDirection};
use seed_data::KeyDropSetting;
use std::collections::{BTreeMap, BTreeSet, HashMap, hash_map::Entry};

const HEIGHT: usize = 224;
/// A pixel of the backgrounds' empty panel.
const PANEL_SAMPLE: (usize, usize) = (128, 112);
type Color = [u8; 3];
const BLACK: Color = [0, 0, 0];
const WHITE: Color = [255, 255, 255];
/// Outline color in the small font, drawn black. Black is transparent there.
const FONT_OUTLINE: Color = [82, 82, 82];

/// The titles of the dungeon and overworld progress screens, and the left edge of their 8×16 glyph
/// cells, which the background's title gap surrounds.
const DUNGEON_TITLE: (&str, usize) = ("DUNGEONS", 96);
const OVERWORLD_TITLE: (&str, usize) = ("OVERWORLD", 92);
const TITLE_Y: usize = 3;
/// Vanilla dialogue glyph of "A"; the other capitals follow.
const GLYPH_A: usize = 0xaa;

/// Left edges of the two columns of dungeon boxes, and the top of the first row.
const COLUMN_X: [usize; 2] = [32, 136];
const FIRST_ROW_Y: usize = 32;
/// Advance of a space in a dungeon name.
const NAME_SPACE: usize = 2;
/// Offsets within a box of its 16×16 Big Key cell and its first location symbol, on the first
/// line below the name. The Small Key slots start at the box's left edge.
const BIG_KEY_X: usize = 24;
const SYMBOLS_X: usize = 48;

/// Cells of `data/dungeon_progress/symbols.png`: 8×8 symbols, bright in the first row and faded
/// in the second, then the gold and gray Big Keys in 16×16 cells.
const SYMBOL_MAJOR: usize = 0;
const SYMBOL_HIGH: usize = 1;
const SYMBOL_KEY: usize = 2;
const SYMBOL_MAP: usize = 3;
const SYMBOL_DOT: usize = 4;
const SYMBOL_UNREVEALED: usize = 5;
/// Symbols with a faded variant.
const FADED_SYMBOLS: usize = 5;
const GOLD_BIG_KEY_X: usize = 48;
const GRAY_BIG_KEY_X: usize = 64;

/// BG2 tilemap word bits selecting palette 2, and those added for palette 3, in which bright
/// symbols appear faded and the gold Big Key gray (`!FadedPalette`).
const PALETTE_2: u16 = 0x0800;
const FADED: u16 = 0x0400;
/// VRAM word addresses of each world's tilemaps, as selected in `progress_screens.asm`.
const DUNGEON_BG2_TILEMAPS: [usize; 2] = [0x6000, 0x6400];
const DUNGEON_BG3_TILEMAPS: [usize; 2] = [0x6800, 0x6c00];
const OVERWORLD_BG2_TILEMAPS: [usize; 2] = [0x3800, 0x3c00];

/// Bytes of the button hints' 28 characters and palette (`ButtonHints`).
const BUTTON_HINTS_SIZE: usize = 28 * 32 + 32;
/// The Dark World's replacements for the whirlpool markers' 2 colors, in the order in which
/// `whirlpools.png` first uses them: the water's color, and the swirl's.
const DARK_WHIRLPOOL_COLORS: [Color; 2] = [[0, 82, 57], [49, 156, 115]];
/// The colors of `unknown_prize.png`: the circle's and the question mark's.
const UNKNOWN_PRIZE_COLORS: [Color; 2] = [[255, 255, 255], [41, 41, 41]];
/// Distance from the cursor's left edge to its dungeon's name.
const CURSOR_OFFSET: usize = 13;
/// The dungeon map table's layout (`DungeonMapTable` in `progress_screens.asm`): each world's
/// entries, one per dungeon, then each world's number of dungeons, then the dungeon of each vanilla
/// dungeon map row.
const DUNGEON_MAP_ENTRY_SIZE: usize = 16;
const DUNGEON_MAP_WORLD_SIZE: usize = 0x80;
/// Bytes of each dungeon map page's 32×32 tilemap.
const DUNGEON_MAP_PAGE_SIZE: usize = 0x800;
/// Bytes of each floor's record, and the floor records reserved at `DungeonMapFloors`.
const FLOOR_RECORD_SIZE: usize = 128;
const FLOOR_RECORDS: usize = 64;
/// VRAM word address of the dungeon map page, which both worlds share.
const DUNGEON_MAP_TILEMAP: usize = 0x3400;
/// Vanilla dungeon map data: each map row's floor counts (floors above ground in the high nibble,
/// basements in the low), the sprite sheet holding its floor box, highlight, and label
/// characters, and their colors: the box's in BG palette 3, and from color 1 the labels' and
/// highlight's in OBJ palette 6.
const FLOOR_COUNTS: SnesAddr = SnesAddr(0x0af5e9);
const FLOOR_SHEET: u8 = 0x61;
const FLOOR_BOX_COLORS: SnesAddr = SnesAddr(0x1be564);
const FLOOR_LABEL_COLORS: SnesAddr = SnesAddr(0x1bd726);
/// Characters of the floor sheet: the box's and highlight's left edge and middle, and the labels'
/// "B", "F", and "1".
const FLOOR_BOX_CHARACTERS: [usize; 2] = [0x26, 0x27];
const FLOOR_HIGHLIGHT_CHARACTERS: [usize; 2] = [0x37, 0x38];
const GLYPH_BASEMENT: usize = 0x1c;
const GLYPH_FLOOR: usize = 0x1d;
const GLYPH_ONE: usize = 0x1e;
/// Floor boxes, 32×16: the left edge, the bottom box's top, the step to the box above, the extra
/// gap between the Sewers' floors and Hyrule Castle's above them, and the first label character's
/// offset in a box.
const FLOOR_BOX_X: usize = 32;
const FLOOR_BOX_BOTTOM: usize = 160;
const FLOOR_BOX_STEP: usize = 16;
const FLOOR_GROUP_GAP: usize = 8;
const FLOOR_LABEL_OFFSET: (usize, usize) = (8, 5);
/// Native door lists indexed by supertile.
const DOOR_POINTERS: SnesAddr = SnesAddr(0x1f83c0);
/// Vanilla dungeon map rooms: each map row's floors of 5×5 room IDs, each map row's template of
/// each room in grid order across its floors, the templates' 8×8 cells, the blank cell, the empty
/// cell's room ID, and each map row's sprite graphics set (`$80` plus the row) of four sheets
/// holding the cells' characters from `$300`. The cells' colors start at BG palette 2.
const ROOM_POINTERS: SnesAddr = SnesAddr(0x0af615);
const ROOM_ORDER_POINTERS: SnesAddr = SnesAddr(0x0afbf4);
const ROOM_TEMPLATES: SnesAddr = SnesAddr(0x0af019);
const BLANK_ROOM_CELL: u16 = 0x0b00;
const EMPTY_ROOM: u8 = 0x0f;
const ROOM_SHEET_SETS: SnesAddr = SnesAddr(0x00db97);
const ROOM_COLORS: SnesAddr = SnesAddr(0x1be544);
/// The rooms' small chests, in the yellow of palette 4's color 2, and big chests, in the orange of
/// palette 5's color 3. The entrance arrows share the yellow but are larger: a yellow shape of at
/// most this many pixels is a chest.
const SMALL_CHEST_COLOR: (u32, u32) = (4, 2);
const BIG_CHEST_COLOR: (u32, u32) = (5, 3);
const SMALL_CHEST_PIXELS: usize = 2;
/// The dungeon map's rooms: the top-left of the 5×5 cells of 32×32 pixels, each a vanilla room
/// doubled, and the top-left of the grid, whose lines start a pixel before each cell, so that a
/// cell holds the second pixel of its top and left lines and the first of its bottom and right
/// lines, under its room. The page holds the remaining pixels of the outer lines and frames the
/// grid with a border, outermost color first.
const ROOM_AREA: (usize, usize) = (72, 8);
const GRID_AREA: (usize, usize) = (71, 7);
const ROOM_CELL: usize = 32;
const GRID_WIDTH: usize = 2;
const GRID_COLOR: Color = [57, 56, 57];
const FRAME_COLORS: [Color; 3] = [[173, 174, 255], [0, 56, 107], BLACK];
/// The room characters' first index, the number reserved for them up to the dungeon map page's
/// tilemap, and their palette, bright, in BG2. Palette 5 holds the dim colors, and palette 6 hides
/// the rooms. The pages' shared characters fill the indexes below them.
const ROOM_CHARACTER_BASE: u16 = 0x2a8;
const ROOM_CHARACTERS: usize = 0x98;
const ROOM_PALETTE: u16 = 0x1000;
/// The dungeon map's item symbols, as OBJ characters from the start of name table 2 in the cursor's
/// OBJ palette: the dungeon progress screen's first symbols without their outline, white and then
/// dark blue in colors 14 and 15, then the unrevealed small and big chest markers, in the rooms'
/// chest colors as colors 12 and 13. Each marker is a rectangle of the given size, centered.
const MAP_SYMBOLS: usize = 5;
/// Marks an item location in the quadrant byte of a symbol record (`!item_symbol`).
const ITEM_SYMBOL: u8 = 0x80;
const MAP_SYMBOL_COLORS: [Color; 2] = [WHITE, [0, 56, 107]];
const MAP_SYMBOL_COLOR_INDEX: usize = 14;
const MAP_CHEST_SIZES: [(usize, usize); 2] = [(4, 2), (8, 4)];
const MAP_CHEST_COLOR_INDEX: usize = 12;
/// North, west, and staircase locks per HUD key slot, after the item and chest characters, outlined
/// in the cursor's black, color 1 as the first color of `cursor.png`.
const MAP_LOCK_BASE: usize = 2 * MAP_SYMBOLS + MAP_CHEST_SIZES.len();
const MAP_LOCK_COLOR_INDEX: usize = 4;
const MAP_OUTLINE_INDEX: u8 = 1;
const MAP_STAIRS_UP: u8 = (MAP_LOCK_BASE + 3 * 8) as u8;
const MAP_STAIRS_DOWN: u8 = MAP_STAIRS_UP + 1;
/// The top-left corner of Link's position marker, after the staircase arrows (`!LinkMarkerTile`):
/// a white L in the symbols' white with its corner at pixel (1, 1) and arms 3 pixels long,
/// outlined above and left in the locks' black.
const MAP_MARKER_ARM: usize = 3;
/// The top-left corner of the marker of Link's cell on his other floors, next
/// (`!LinkCellMarkerTile`): a red L on the inner pixel of the grid lines, the cell's own, from the
/// cell's corner at (1, 1) to 6 pixels from the lines' outer edge, in the cursor's free color 3.
const MAP_CELL_MARKER_ARM: usize = 6;
const MAP_CELL_MARKER_COLOR: Color = [198, 0, 0];
const MAP_CELL_MARKER_COLOR_INDEX: usize = 3;
/// Sources of the name box's 8×8 tiles in the progress background, by column (left edge, middle,
/// right edge) and row (top edge, middle, bottom edge).
const BOX_COLUMNS: [usize; 3] = [8, 224, 240];
const BOX_ROWS: [usize; 3] = [8, 16, 208];
/// The name box's top-left pixel, and the black pixels inside the frame of each edge tile, which
/// the longest line may use.
const BOX_POSITION: (usize, usize) = (8, 4);
const BOX_EDGE_INTERIOR: usize = 2;
/// The dungeon map's key legend, in `LEGEND_LINES` BG3 tile rows (`!LegendVRAM`): an entry per HUD
/// key slot, in the HUD's rows of 3, each in a column `LEGEND_COLUMN` pixels wide. An entry is the
/// slot's HUD tile one tile into its column, then its door's name, wrapped at spaces into lines at
/// most `LEGEND_TEXT_WIDTH` wide. Each row of entries is as tall as its entry with the most lines.
const LEGEND_LINES: usize = 4;
const LEGEND_COLUMN: usize = 80;
const LEGEND_TEXT_WIDTH: usize = 72;
/// The legend's characters from BG3 `$100` (`!LegendCharactersVRAM`), with priority and the
/// HUD key's BG3 palette, and the HUD's blank tile.
const LEGEND_CHARACTER_BASE: u16 = 0x100;
const LEGEND_CHARACTERS: usize = 0x80;
const LEGEND_PRIORITY: u16 = 0x2000;
const TILE_BLANK: u16 = 0x207f;

struct Image {
    width: usize,
    /// RGBA, with alpha 255 for images without an alpha channel.
    pixels: Vec<[u8; 4]>,
}

impl Image {
    fn get_pixel(&self, x: usize, y: usize) -> Color {
        let [red, green, blue, _] = self.pixels[y * self.width + x];
        [red, green, blue]
    }

    fn is_opaque(&self, x: usize, y: usize) -> bool {
        self.pixels[y * self.width + x][3] != 0
    }

    fn set_pixel(&mut self, x: usize, y: usize, color: Color) {
        let [red, green, blue] = color;
        self.pixels[y * self.width + x] = [red, green, blue, 255];
    }
}

/// Render each screen's pages and write their characters, tilemaps, palettes, and the table of the
/// seed's key slots, Big Keys, and item locations.
pub(crate) fn write_progress_screens(
    patcher: &mut Patcher,
    rom: &[u8],
    importer: &Importer,
    seed: &SeedData,
    patches: &PatchCatalog,
) -> Result<()> {
    let glyphs = decode_glyphs(rom);
    let font = read_png(include_bytes!("../../../data/small_font.png"))?;
    let sheet = read_png(include_bytes!("../../../data/dungeon_progress/symbols.png"))?;
    let dungeon_background = include_bytes!("../../../data/dungeon_progress/background.png");
    let overworld_background = include_bytes!("../../../data/overworld_progress/background.png");
    let mut placed_items = BTreeMap::new();
    let mut big_keys = BTreeSet::new();
    for room in &seed.rooms {
        for placement in &room.items {
            let id = ItemLocationId {
                room_id: room.room_id,
                item_id: placement.item_id,
            };
            placed_items.insert(id, placement.item);
            if let Item::BigKey(dungeon) = placement.item {
                big_keys.insert(dungeon);
            }
        }
    }

    let mut palette = Vec::new();
    let mut characters = Vec::new();
    let mut character_indexes = HashMap::new();

    // Symbols are drawn over the panel, which is uniform below the titles.
    let panel = read_png(dungeon_background)?.get_pixel(PANEL_SAMPLE.0, PANEL_SAMPLE.1);
    let mut add_symbol = |sheet_x: usize, sheet_y: usize| {
        let mut cell = Image {
            width: 8,
            pixels: Vec::new(),
        };
        for y in 0..8 {
            for x in 0..8 {
                let mut color = panel;
                if sheet.is_opaque(sheet_x + x, sheet_y + y) {
                    color = sheet.get_pixel(sheet_x + x, sheet_y + y);
                }
                cell.pixels.push([color[0], color[1], color[2], 255]);
            }
        }
        let tile = get_tile(&cell, &mut palette, 0, 0);
        add_character(&mut characters, &mut character_indexes, &tile) | PALETTE_2
    };
    let mut symbol_words = Vec::new();
    for symbol in 0..=SYMBOL_UNREVEALED {
        symbol_words.push(add_symbol(8 * symbol, 0));
    }
    let mut table = Vec::new();
    for (x, y) in [(0, 0), (8, 0), (0, 8), (8, 8)] {
        table.extend_from_slice(&add_symbol(GOLD_BIG_KEY_X + x, y).to_le_bytes());
    }

    // Return a location's symbol, whether it holds Nothing, whether it is revealed without
    // collection or the Compass, and the address and mask of its collected flag.
    let describe_location = |id: &ItemLocationId| {
        let item = *placed_items
            .get(id)
            .with_context(|| format!("no item placed at {id:?}"))?;
        let location = &patches.item_locations[id];
        let (flag_address, flag_mask) = get_collected_flag(rom, patches, location, item)
            .with_context(|| format!("collected flag of {id:?}"))?;
        let symbol = match item {
            Item::SmallKey(_) | Item::BigKey(_) => SYMBOL_KEY,
            Item::DungeonMap(_)
            | Item::DungeonCompass(_)
            | Item::OverworldMap(_)
            | Item::OverworldCompass(_) => SYMBOL_MAP,
            _ => match patches.item_tiers.get(&item.get_kind()) {
                Some(ItemTier::Major) => SYMBOL_MAJOR,
                Some(ItemTier::High) => SYMBOL_HIGH,
                _ => SYMBOL_DOT,
            },
        };
        let always_revealed =
            location.key_drop && seed.settings.dungeon_items.key_drops == KeyDropSetting::Fixed;
        anyhow::Ok((
            symbol,
            item == Item::Nothing,
            always_revealed,
            flag_address,
            flag_mask,
        ))
    };

    // Return a location's record at a VRAM address, revealed by its Compass or a read inscription.
    let get_location_record = |id: &ItemLocationId, address: u16, reveal_mask: u16| {
        let (symbol, nothing, always_revealed, flag_address, flag_mask) = describe_location(id)?;
        let mut revealed = symbol_words[symbol];
        if nothing {
            revealed |= FADED;
        }
        let mut unrevealed = symbol_words[SYMBOL_UNREVEALED];
        if always_revealed {
            unrevealed = revealed;
        }
        let mut record = Vec::new();
        for value in [
            address,
            unrevealed,
            revealed,
            flag_address,
            flag_mask,
            reveal_mask,
        ] {
            record.extend_from_slice(&value.to_le_bytes());
        }
        anyhow::Ok(record)
    };

    // Dungeon progress pages, then overworld progress pages.
    let mut pages = Vec::new();
    for world in 0..2 {
        let mut page = read_png(dungeon_background)?;
        draw_title(&mut page, &glyphs, DUNGEON_TITLE);
        let dungeons = &patches.dungeon_progress[world];
        let positions = place_dungeons(dungeons, &patches.dungeon_items.hud_slots);
        for (dungeon, &(x, y)) in dungeons.iter().zip(&positions) {
            draw_name(Some(&mut page), &font, &dungeon.name, x, y)
                .with_context(|| format!("name of {}", dungeon.name))?;
            let y = y + 8;
            let bit = 0x8000u16 >> dungeon.row;
            let mut big_key_address = 0;
            if big_keys.contains(&dungeon.room_id) {
                big_key_address = get_vram_address(DUNGEON_BG2_TILEMAPS[world], x + BIG_KEY_X, y);
            }
            for value in [
                u16::from(dungeon.row) * 8,
                get_vram_address(DUNGEON_BG3_TILEMAPS[world], x, y),
                bit,
                big_key_address,
            ] {
                table.extend_from_slice(&value.to_le_bytes());
            }
            let columns = get_symbol_columns(dungeon);
            for (index, id) in dungeon.locations.iter().enumerate() {
                let symbol_x = x + SYMBOLS_X + 8 * (index % columns);
                let symbol_y = y + 8 * (index / columns);
                let address = get_vram_address(DUNGEON_BG2_TILEMAPS[world], symbol_x, symbol_y);
                table.extend(get_location_record(id, address, bit)?);
            }
            table.extend_from_slice(&0u16.to_le_bytes());
        }
        pages.push(page);
    }
    table.extend_from_slice(&0xffffu16.to_le_bytes());

    // Each dungeon's map page: its name on two lines, all words but the last and then the last,
    // centered in a box as wide as the longest line of any dungeon.
    let mut box_width = 0;
    for dungeons in &patches.dungeon_progress {
        for dungeon in dungeons {
            let (first, last) = dungeon
                .name
                .rsplit_once(' ')
                .context("one-word dungeon name")?;
            for line in [first, last] {
                box_width = box_width.max(draw_name(None, &font, line, 0, 0)?);
            }
        }
    }
    let inner_tiles = (box_width - 2 * BOX_EDGE_INTERIOR).div_ceil(8);
    let floor_sheet = decode_3bpp_tiles(&importer.read_sprite_sheet_data(FLOOR_SHEET)?);
    let read_word = |address: SnesAddr| {
        let pc = address.to_pc().as_usize();
        u16::from_le_bytes([rom[pc], rom[pc + 1]])
    };
    let read_color = |address: SnesAddr| {
        let color = read_word(address);
        [
            (color << 3) as u8,
            (color >> 5 << 3) as u8,
            (color >> 10 << 3) as u8,
        ]
    };
    let get_room_color =
        |palette: u32, index: u32| read_color(ROOM_COLORS + 32 * (palette - 2) + 2 * index);
    let small_chest_color = get_room_color(SMALL_CHEST_COLOR.0, SMALL_CHEST_COLOR.1);
    let big_chest_color = get_room_color(BIG_CHEST_COLOR.0, BIG_CHEST_COLOR.1);
    let mut box_colors = Vec::new();
    for index in 0..8 {
        box_colors.push(read_color(FLOOR_BOX_COLORS + 2 * index));
    }
    let mut label_colors = vec![BLACK];
    for index in 0..7 {
        label_colors.push(read_color(FLOOR_LABEL_COLORS + 2 * index));
    }
    let floor_graphics = FloorGraphics {
        sheet: &floor_sheet,
        box_colors: &box_colors,
        label_colors: &label_colors,
    };
    let records_address = patches.symbols.dungeon_map_floors.0 as usize;
    // Room characters use color indexes from 1, each a triple of bright, dim, and hidden colors.
    let mut room_sheets = HashMap::new();
    let mut room_colors = Vec::new();
    let mut room_characters = Vec::new();
    let mut room_character_indexes = HashMap::new();
    let mut drawings = Vec::new();
    let mut drawing_indexes = HashMap::new();
    let mut map_symbols = Vec::new();
    let mut map_pages = Vec::new();
    let mut floor_records = Vec::new();
    let mut map_table = Vec::new();
    let mut legends = Vec::new();
    let mut world_counts = Vec::new();
    let mut dungeon_rows = [[0u8; 2]; 14];
    let background = read_png(dungeon_background)?;
    for (world, dungeons) in patches.dungeon_progress.iter().enumerate() {
        let positions = place_dungeons(dungeons, &patches.dungeon_items.hud_slots);
        let tilemap = DUNGEON_MAP_TILEMAP;
        for (index, (dungeon, &(x, y))) in dungeons.iter().zip(&positions).enumerate() {
            let entry_offset = DUNGEON_MAP_WORLD_SIZE * world + DUNGEON_MAP_ENTRY_SIZE * index;
            let page_address = patches.symbols.dungeon_map_pages.0 as usize
                + DUNGEON_MAP_PAGE_SIZE * map_pages.len();
            let record_address = records_address + FLOOR_RECORD_SIZE * floor_records.len();

            let mut page = Image {
                width: 256,
                pixels: vec![[panel[0], panel[1], panel[2], 255]; 256 * HEIGHT],
            };
            for tile_y in 0..4 {
                for tile_x in 0..inner_tiles + 2 {
                    let column = if tile_x == 0 {
                        0
                    } else if tile_x == inner_tiles + 1 {
                        2
                    } else {
                        1
                    };
                    let row = if tile_y == 0 {
                        0
                    } else if tile_y == 3 {
                        2
                    } else {
                        1
                    };
                    for pixel_y in 0..8 {
                        for pixel_x in 0..8 {
                            // The box is black inside its frame.
                            let mut color = background
                                .get_pixel(BOX_COLUMNS[column] + pixel_x, BOX_ROWS[row] + pixel_y);
                            if color == panel {
                                color = BLACK;
                            }
                            page.set_pixel(
                                BOX_POSITION.0 + 8 * tile_x + pixel_x,
                                BOX_POSITION.1 + 8 * tile_y + pixel_y,
                                color,
                            );
                        }
                    }
                }
            }
            let (first, last) = dungeon
                .name
                .rsplit_once(' ')
                .context("one-word dungeon name")?;
            for (line, text) in [first, last].into_iter().enumerate() {
                let width = draw_name(None, &font, text, 0, 0)?;
                let line_x = BOX_POSITION.0 + 4 * (inner_tiles + 2) - width / 2;
                let line_y = BOX_POSITION.1 + 8 * (1 + line);
                draw_name(Some(&mut page), &font, text, line_x, line_y)?;
            }
            let grid_right = GRID_AREA.0 + 5 * ROOM_CELL + GRID_WIDTH;
            let grid_bottom = GRID_AREA.1 + 5 * ROOM_CELL + GRID_WIDTH;
            for (depth, &color) in FRAME_COLORS.iter().enumerate() {
                let inset = FRAME_COLORS.len() - depth;
                for y in GRID_AREA.1 - inset..grid_bottom + inset {
                    for x in GRID_AREA.0 - inset..grid_right + inset {
                        page.set_pixel(x, y, color);
                    }
                }
            }
            for y in GRID_AREA.1..grid_bottom {
                for x in GRID_AREA.0..grid_right {
                    let in_cell = (x - GRID_AREA.0) % ROOM_CELL >= GRID_WIDTH
                        && (y - GRID_AREA.1) % ROOM_CELL >= GRID_WIDTH;
                    page.set_pixel(x, y, if in_cell { BLACK } else { GRID_COLOR });
                }
            }

            // Each map row's floors, from its lowest basement, above the previous row's.
            let mut floor_count = 0;
            let mut box_y = FLOOR_BOX_BOTTOM + FLOOR_BOX_STEP;
            for (group, &row) in dungeon.map_rows.iter().enumerate() {
                let counts = rom[FLOOR_COUNTS.to_pc().as_usize() + 2 * usize::from(row)];
                let basements = usize::from(counts & 0x0f);
                let floors = basements + usize::from(counts >> 4);
                dungeon_rows[usize::from(row)] =
                    [entry_offset as u8, (floor_count + basements) as u8];
                if group > 0 {
                    box_y -= FLOOR_GROUP_GAP;
                }
                let rooms_pc =
                    SnesAddr(0x0a0000 | u32::from(read_word(ROOM_POINTERS + 2 * u32::from(row))))
                        .to_pc()
                        .as_usize();
                let mut order_pc = SnesAddr(
                    0x0a0000 | u32::from(read_word(ROOM_ORDER_POINTERS + 2 * u32::from(row))),
                )
                .to_pc()
                .as_usize();
                let mut sheets = Vec::new();
                for slot in 0..4 {
                    let sheet = rom[(ROOM_SHEET_SETS + 4 * (0x80 | u32::from(row)) + slot)
                        .to_pc()
                        .as_usize()];
                    if let Entry::Vacant(entry) = room_sheets.entry(sheet) {
                        entry.insert(decode_3bpp_tiles(&importer.read_sprite_sheet_data(sheet)?));
                    }
                    sheets.push(sheet);
                }
                for floor in 0..floors {
                    box_y -= FLOOR_BOX_STEP;
                    let glyphs = if floor < basements {
                        [GLYPH_BASEMENT, GLYPH_ONE + basements - floor - 1]
                    } else {
                        [GLYPH_ONE + floor - basements, GLYPH_FLOOR]
                    };
                    draw_floor_box(
                        &mut page,
                        &floor_graphics,
                        FLOOR_BOX_X,
                        box_y,
                        glyphs,
                        false,
                    );
                    let mut highlighted = Image {
                        width: 32,
                        pixels: vec![[0, 0, 0, 255]; 32 * 16],
                    };
                    draw_floor_box(&mut highlighted, &floor_graphics, 0, 0, glyphs, true);
                    let mut record = Vec::new();
                    for (image, x, y) in [(&page, FLOOR_BOX_X, box_y), (&highlighted, 0, 0)] {
                        for tile_y in 0..2 {
                            let address = tilemap + (box_y / 8 + tile_y) * 32 + FLOOR_BOX_X / 8;
                            // Big-endian VRAM address, then the length less one.
                            record.extend_from_slice(&[(address >> 8) as u8, address as u8, 0, 7]);
                            for tile_x in 0..4 {
                                let tile =
                                    get_tile(image, &mut palette, x + 8 * tile_x, y + 8 * tile_y);
                                let word =
                                    add_character(&mut characters, &mut character_indexes, &tile)
                                        | PALETTE_2;
                                record.extend_from_slice(&word.to_le_bytes());
                            }
                        }
                    }
                    record.push(box_y as u8);
                    let room_area = tilemap + ROOM_AREA.1 / 8 * 32 + ROOM_AREA.0 / 8;
                    record.extend_from_slice(&(room_area as u16).to_le_bytes());

                    // Each cell's room, then its drawing: the room's template cells doubled over
                    // the grid lines, as triples of bright, dim, and hidden colors, where hidden
                    // leaves what the room covers.
                    let mut cell_drawings = Vec::new();
                    for cell in 0..25 {
                        let room = rom[rooms_pc + 25 * floor + cell];
                        record.push(room);
                        let mut pixels = [[(BLACK, BLACK, BLACK); 32]; 32];
                        for (y, line) in pixels.iter_mut().enumerate() {
                            for (x, pixel) in line.iter_mut().enumerate() {
                                if (x + ROOM_AREA.0 - GRID_AREA.0) % ROOM_CELL < GRID_WIDTH
                                    || (y + ROOM_AREA.1 - GRID_AREA.1) % ROOM_CELL < GRID_WIDTH
                                {
                                    *pixel = (GRID_COLOR, GRID_COLOR, GRID_COLOR);
                                }
                            }
                        }
                        if room != EMPTY_ROOM {
                            // The room's vanilla pixels: palette, dim palette, and color index.
                            let template = ROOM_TEMPLATES + 8 * u32::from(rom[order_pc]);
                            order_pc += 1;
                            let mut source = [[None; 16]; 16];
                            for quadrant in 0..4 {
                                let word = read_word(template + 2 * quadrant as u32);
                                if word == BLANK_ROOM_CELL {
                                    continue;
                                }
                                let character = usize::from(word & 0x3ff);
                                let palette = u32::from(word >> 10 & 7);
                                // Vanilla dims palettes 4-7 to 3 and others one higher.
                                let dim_palette = if word & 0x1000 != 0 { 3 } else { palette + 1 };
                                let tile =
                                    &room_sheets[&sheets[character >> 6 & 3]][character & 0x3f];
                                for y in 0..8 {
                                    for x in 0..8 {
                                        let source_x = if word & 0x4000 != 0 { 7 - x } else { x };
                                        let source_y = if word & 0x8000 != 0 { 7 - y } else { y };
                                        let index = u32::from(tile[source_y][source_x]);
                                        if index != 0 {
                                            source[8 * (quadrant / 2) + y]
                                                [8 * (quadrant % 2) + x] =
                                                Some((palette, dim_palette, index));
                                        }
                                    }
                                }
                            }
                            // Paint the chests over with the floor, color 1, and keep the entrance
                            // arrow's pixels.
                            let mut arrow = Vec::new();
                            let mut seen = [[false; 16]; 16];
                            for y in 0..16 {
                                for x in 0..16 {
                                    let Some(pixel) = source[y][x] else {
                                        continue;
                                    };
                                    let color = get_room_color(pixel.0, pixel.2);
                                    if seen[y][x]
                                        || color != small_chest_color && color != big_chest_color
                                    {
                                        continue;
                                    }
                                    seen[y][x] = true;
                                    let mut shape = vec![(x, y)];
                                    let mut next = 0;
                                    while next < shape.len() {
                                        let (shape_x, shape_y) = shape[next];
                                        next += 1;
                                        for (neighbor_x, neighbor_y) in [
                                            (shape_x.wrapping_sub(1), shape_y),
                                            (shape_x + 1, shape_y),
                                            (shape_x, shape_y.wrapping_sub(1)),
                                            (shape_x, shape_y + 1),
                                        ] {
                                            if neighbor_x >= 16
                                                || neighbor_y >= 16
                                                || seen[neighbor_y][neighbor_x]
                                            {
                                                continue;
                                            }
                                            if let Some(neighbor) = source[neighbor_y][neighbor_x]
                                                && get_room_color(neighbor.0, neighbor.2) == color
                                            {
                                                seen[neighbor_y][neighbor_x] = true;
                                                shape.push((neighbor_x, neighbor_y));
                                            }
                                        }
                                    }
                                    if color == big_chest_color || shape.len() <= SMALL_CHEST_PIXELS
                                    {
                                        for (shape_x, shape_y) in shape {
                                            if let Some(pixel) = &mut source[shape_y][shape_x] {
                                                pixel.2 = 1;
                                            }
                                        }
                                    } else {
                                        arrow = shape;
                                    }
                                }
                            }
                            for (y, line) in pixels.iter_mut().enumerate() {
                                for (x, pixel) in line.iter_mut().enumerate() {
                                    if let Some((palette, dim_palette, index)) =
                                        source[y / 2][x / 2]
                                    {
                                        *pixel = (
                                            get_room_color(palette, index),
                                            get_room_color(dim_palette, index),
                                            pixel.2,
                                        );
                                    }
                                }
                            }
                            // Step the arrow's head by one pixel per line: a doubled pixel's top
                            // corner open above and to its side takes the floor above it.
                            for &(x, y) in &arrow {
                                if arrow.contains(&(x, y - 1)) {
                                    continue;
                                }
                                for (side_x, corner_x) in
                                    [(x.wrapping_sub(1), 2 * x), (x + 1, 2 * x + 1)]
                                {
                                    if !arrow.contains(&(side_x, y)) {
                                        pixels[2 * y][corner_x] = pixels[2 * y - 1][corner_x];
                                    }
                                }
                            }
                        }
                        let mut drawing = [0u8; 32];
                        for tile_y in 0..4 {
                            for tile_x in 0..4 {
                                let mut tile = [0u8; 64];
                                for y in 0..8 {
                                    for x in 0..8 {
                                        let colors = pixels[8 * tile_y + y][8 * tile_x + x];
                                        let index = match room_colors
                                            .iter()
                                            .position(|&entry| entry == colors)
                                        {
                                            Some(index) => index,
                                            None => {
                                                room_colors.push(colors);
                                                room_colors.len() - 1
                                            }
                                        };
                                        tile[8 * y + x] = index as u8 + 1;
                                    }
                                }
                                let word = (add_character(
                                    &mut room_characters,
                                    &mut room_character_indexes,
                                    &tile,
                                ) + ROOM_CHARACTER_BASE)
                                    | ROOM_PALETTE;
                                let offset = 2 * (4 * tile_y + tile_x);
                                drawing[offset..offset + 2].copy_from_slice(&word.to_le_bytes());
                            }
                        }
                        let drawing_index = match drawing_indexes.get(&drawing) {
                            Some(&index) => index,
                            None => {
                                drawings.push(drawing);
                                drawing_indexes.insert(drawing, drawings.len() - 1);
                                drawings.len() - 1
                            }
                        };
                        cell_drawings.push(drawing_index as u8);
                    }
                    record.extend(cell_drawings);

                    // The floor's symbol records, and the dungeon's Map and Compass bit.
                    let symbols_address =
                        patches.symbols.dungeon_map_symbols.0 as usize + map_symbols.len();
                    record.extend_from_slice(&(symbols_address as u16).to_le_bytes());
                    record.extend_from_slice(&(0x8000u16 >> dungeon.row).to_le_bytes());
                    for cell in 0..25 {
                        let room = rom[rooms_pc + 25 * floor + cell];
                        if room == EMPTY_ROOM {
                            continue;
                        }
                        let cell_x = ROOM_AREA.0 + ROOM_CELL * (cell % 5);
                        // OBJ appear a line below their Y.
                        let cell_y = ROOM_AREA.1 + ROOM_CELL * (cell / 5) - 1;
                        let visited = 0xf000 + 2 * u16::from(room);

                        // Signed positions let locks and arrows straddle cell edges.
                        // The center selects the quadrant, including at the cell edges.
                        let mut place_marker =
                            |[x, y]: [i8; 2], unspent: u8, spent: u8, key: Option<u8>| {
                                let mut quadrant = 8u8;
                                if x >= 12 {
                                    quadrant >>= 1;
                                }
                                if y >= 12 {
                                    quadrant >>= 2;
                                }
                                map_symbols.extend_from_slice(&[
                                    (cell_x as i16 + i16::from(x)) as u8,
                                    (cell_y as i16 + i16::from(y)) as u8,
                                    unspent,
                                    unspent,
                                    spent,
                                    quadrant,
                                ]);
                                map_symbols.extend_from_slice(&visited.to_le_bytes());
                                if let Some(key) = key {
                                    map_symbols.extend_from_slice(
                                        &(0xf398 + u16::from(key / 8)).to_le_bytes(),
                                    );
                                    map_symbols
                                        .extend_from_slice(&(1u16 << (key % 8)).to_le_bytes());
                                } else {
                                    map_symbols.extend_from_slice(&[0; 4]);
                                }
                            };

                        // A lock and its staircase arrow use opposite states of the same spent bit.
                        let locks = 4 * usize::from(room);
                        let slots = 8 * usize::from(dungeon.row);
                        for face in 0..4 {
                            let key = patches.dungeon_items.locks[locks + face];
                            if key == 0xff {
                                continue;
                            }
                            let pointer = DOOR_POINTERS + 3 * u32::from(room);
                            let doors = importer.rom.read_snes_addr(pointer.to_pc())?;
                            let door = read_word(doors + 2 * face as u32);
                            // Every shared door has a north or west face. Skip the other
                            // face so the lock appears just once on the cell boundary.
                            if door & 1 != 0 {
                                continue;
                            }
                            let slot = patches.dungeon_items.hud_slots[slots..slots + 8]
                                .iter()
                                .position(|&index| index == key)
                                .unwrap();
                            // Staircase locks have only the lower half of a north lock.
                            let shape = match door >> 8 {
                                0x20 | 0x22 | 0x26 => 2,
                                _ if door & 2 != 0 => 1,
                                _ => 0,
                            };
                            let tile = (MAP_LOCK_BASE + 3 * slot + shape) as u8;
                            let position = patches.dungeon_items.lock_positions[usize::from(key)];
                            place_marker(position, tile, 0xff, Some(key));
                        }

                        for stair in &dungeon.stairs {
                            if stair.supertile != room {
                                continue;
                            }
                            let tile = match stair.direction {
                                StairDirection::Up => MAP_STAIRS_UP,
                                StairDirection::Down => MAP_STAIRS_DOWN,
                            };
                            let unspent = if stair.key.is_some() { 0xff } else { tile };
                            place_marker(stair.position, unspent, tile, stair.key);
                        }

                        for (id, position) in dungeon.locations.iter().zip(&dungeon.map_positions) {
                            if patches.item_locations[id].supertile != Some(u16::from(room)) {
                                continue;
                            }
                            let (symbol, nothing, always_revealed, flag_address, flag_mask) =
                                describe_location(id)?;
                            let x = usize::from(position[0]);
                            let y = usize::from(position[1]);
                            // The visited bit of the quadrant holding the symbol's center: $08
                            // northwest, $04 northeast, $02 southwest, $01 southeast.
                            let quadrant = 8u8 >> ((x + 4) / 16 + 2 * ((y + 4) / 16));
                            // Nothing looks collected once revealed.
                            let mut revealed = symbol;
                            if nothing {
                                revealed += MAP_SYMBOLS;
                            }
                            let mut unrevealed = 2 * MAP_SYMBOLS;
                            if patches.item_locations[id].big_chest {
                                unrevealed += 1;
                            }
                            if always_revealed {
                                unrevealed = revealed;
                            }
                            map_symbols.push((cell_x + x) as u8);
                            map_symbols.push((cell_y + y) as u8);
                            map_symbols.push(unrevealed as u8);
                            map_symbols.push(revealed as u8);
                            map_symbols.push((symbol + MAP_SYMBOLS) as u8);
                            map_symbols.push(quadrant | ITEM_SYMBOL);
                            map_symbols.extend_from_slice(&visited.to_le_bytes());
                            map_symbols.extend_from_slice(&flag_address.to_le_bytes());
                            map_symbols.extend_from_slice(&flag_mask.to_le_bytes());
                        }
                    }
                    map_symbols.extend_from_slice(&0xffffu16.to_le_bytes());
                    record.resize(FLOOR_RECORD_SIZE, 0);
                    floor_records.push(record);
                    floor_count += 1;
                }
            }
            ensure!(
                box_y >= BOX_POSITION.1 + 32,
                "{}'s floor boxes overlap its name box",
                dungeon.name
            );
            let last_row = usize::from(dungeon.map_rows[dungeon.map_rows.len() - 1]);
            let entrance_floor =
                i16::from(dungeon_rows[last_row][1]) + i16::from(dungeon.entrance_floor);

            // The key legend: each entry's key slot, column, first line, and lines.
            let row = usize::from(dungeon.row);
            let names = &patches.dungeon_items.hud_slot_names[8 * row..8 * row + 8];
            let mut entries = Vec::new();
            let mut line = 0;
            for (hud_row, row_names) in names.chunks(3).enumerate() {
                let mut row_lines = 0;
                for (column, name) in row_names.iter().enumerate() {
                    if name.is_empty() {
                        continue;
                    }
                    let mut lines: Vec<String> = Vec::new();
                    for word in name.split(' ') {
                        if let Some(last) = lines.last_mut() {
                            let joined = format!("{last} {word}");
                            if draw_text(None, &font, &joined, 0, 0)? <= LEGEND_TEXT_WIDTH {
                                *last = joined;
                                continue;
                            }
                        }
                        lines.push(word.to_owned());
                    }
                    row_lines = row_lines.max(lines.len());
                    entries.push((3 * hud_row + column, column, line, lines));
                }
                line += row_lines;
            }
            ensure!(
                line <= LEGEND_LINES,
                "{}'s key legend needs {line} lines, more than {LEGEND_LINES}",
                dungeon.name
            );
            let mut legend = Image {
                width: 256,
                pixels: vec![[0; 4]; 256 * 8 * LEGEND_LINES],
            };
            let mut text_slots = [[0; 32]; LEGEND_LINES];
            let mut icons = [0xffu8; 8];
            for (slot, column, first_line, lines) in entries {
                let x = 8 + LEGEND_COLUMN * column;
                icons[slot] = (2 * (32 * first_line + x / 8)) as u8;
                for (index, text) in lines.iter().enumerate() {
                    let line = first_line + index;
                    let width = draw_text(Some(&mut legend), &font, text, x + 8, 8 * line)?;
                    let start = x / 8 + 1;
                    text_slots[line][start..start + width.div_ceil(8)].fill(slot);
                }
            }
            let mut legend_characters = Vec::new();
            let mut legend_indexes = HashMap::new();
            let mut legend_words = Vec::new();
            for (tile_y, slots) in text_slots.iter().enumerate() {
                for (tile_x, &slot) in slots.iter().enumerate() {
                    // The key body uses color 1 or 2. Its black outline uses both bitplanes.
                    let (palette, body_color_2) = patch_catalog::KEY_SLOT_COLORS[slot];
                    let body_plane = if body_color_2 { 1 } else { 0 };
                    let mut character = [0u8; 16];
                    for y in 0..8 {
                        for x in 0..8 {
                            let (pixel_x, pixel_y) = (8 * tile_x + x, 8 * tile_y + y);
                            if !legend.is_opaque(pixel_x, pixel_y) {
                                continue;
                            }
                            character[2 * y + body_plane] |= 0x80 >> x;
                            if legend.get_pixel(pixel_x, pixel_y) != WHITE {
                                character[2 * y + 1 - body_plane] |= 0x80 >> x;
                            }
                        }
                    }
                    let mut word = TILE_BLANK;
                    if character != [0; 16] {
                        let index = match legend_indexes.get(&character) {
                            Some(&index) => index,
                            None => {
                                legend_characters.push(character);
                                legend_indexes.insert(character, legend_characters.len() - 1);
                                legend_characters.len() - 1
                            }
                        };
                        word = LEGEND_PRIORITY
                            | (u16::from(palette) << 10)
                            | (LEGEND_CHARACTER_BASE + index as u16);
                    }
                    legend_words.extend_from_slice(&word.to_le_bytes());
                }
            }
            ensure!(
                legend_characters.len() <= LEGEND_CHARACTERS,
                "{}'s key legend uses {} characters, more than {LEGEND_CHARACTERS}",
                dungeon.name,
                legend_characters.len()
            );
            let legend_address = patches.symbols.dungeon_map_legends.0 as usize + legends.len();
            legends.push(8 * dungeon.row);
            legends.extend(icons);
            legends.extend_from_slice(&(16 * legend_characters.len() as u16).to_le_bytes());
            legends.extend(legend_words);
            legends.extend(legend_characters.concat());

            let mut entry = vec![(x - CURSOR_OFFSET) as u8, y as u8];
            entry.extend_from_slice(&(page_address as u16).to_le_bytes());
            entry.extend_from_slice(&(record_address as u16).to_le_bytes());
            entry.push(floor_count as u8);
            entry.push(entrance_floor as u8);
            entry.extend_from_slice(&(legend_address as u16).to_le_bytes());
            entry.resize(DUNGEON_MAP_ENTRY_SIZE, 0);
            map_table.extend(entry);
            map_pages.push(page);
        }
        map_table.resize(DUNGEON_MAP_WORLD_SIZE * (world + 1), 0);
        world_counts.push(dungeons.len() as u8);
    }
    map_table.extend(world_counts);
    map_table.extend(dungeon_rows.concat());
    ensure!(
        floor_records.len() <= FLOOR_RECORDS,
        "dungeon maps have {} floors, more than {FLOOR_RECORDS}",
        floor_records.len()
    );
    // The screens upload this many room characters, followed by palettes 4 to 6, and then the
    // map's symbol characters.
    ensure!(
        room_characters.len() <= ROOM_CHARACTERS,
        "dungeon map rooms use {} characters, more than {ROOM_CHARACTERS}",
        room_characters.len()
    );
    let mut room_graphics = room_characters.concat();
    room_graphics.resize(32 * ROOM_CHARACTERS, 0);
    for palette in 0..3 {
        room_graphics.extend_from_slice(&[0, 0]);
        for &(bright, dim, hidden) in &room_colors {
            let color = [bright, dim, hidden][palette];
            room_graphics.extend_from_slice(&encode_color(color).to_le_bytes());
        }
        room_graphics.resize(32 * ROOM_CHARACTERS + 32 * (palette + 1), 0);
    }
    for color in 0..2 {
        for symbol in 0..MAP_SYMBOLS {
            let mut tile = [0u8; 64];
            for y in 0..8 {
                for x in 0..8 {
                    if sheet.is_opaque(8 * symbol + x, y)
                        && sheet.get_pixel(8 * symbol + x, y) != BLACK
                    {
                        tile[8 * y + x] = (MAP_SYMBOL_COLOR_INDEX + color) as u8;
                    }
                }
            }
            room_graphics.extend_from_slice(&encode_character(&tile));
        }
    }
    for (chest, (width, height)) in MAP_CHEST_SIZES.into_iter().enumerate() {
        let mut tile = [0u8; 64];
        for y in (8 - height) / 2..(8 + height) / 2 {
            for x in (8 - width) / 2..(8 + width) / 2 {
                tile[8 * y + x] = (MAP_CHEST_COLOR_INDEX + chest) as u8;
            }
        }
        room_graphics.extend_from_slice(&encode_character(&tile));
    }

    for slot in 0..8 {
        let mut north = [0u8; 64];
        let mut west = [0u8; 64];
        for y in 2..6 {
            for x in 2..6 {
                if x == 2 || x == 5 || y == 3 || y == 4 {
                    north[8 * y + x] = (MAP_LOCK_COLOR_INDEX + slot) as u8;
                    west[8 * x + y] = (MAP_LOCK_COLOR_INDEX + slot) as u8;
                }
            }
        }
        let mut stairs = north;
        stairs[..32].fill(0);
        for mut tile in [north, west, stairs] {
            // Outline each transparent pixel beside the lock, not diagonally.
            let shape = tile;
            for y in 1..7 {
                for x in 1..7 {
                    let index = 8 * y + x;
                    if shape[index] == 0
                        && (shape[index - 1] != 0
                            || shape[index + 1] != 0
                            || shape[index - 8] != 0
                            || shape[index + 8] != 0)
                    {
                        tile[index] = MAP_OUTLINE_INDEX;
                    }
                }
            }
            room_graphics.extend_from_slice(&encode_character(&tile));
        }
    }

    // The staircase arrows share the small chest's yellow.
    let mut up = [0u8; 64];
    let mut down = [0u8; 64];
    for row in 0..3 {
        for x in 3 - row..5 + row {
            up[8 * (3 + row) + x] = MAP_CHEST_COLOR_INDEX as u8;
            down[8 * (5 - row) + x] = MAP_CHEST_COLOR_INDEX as u8;
        }
    }
    room_graphics.extend_from_slice(&encode_character(&up));
    room_graphics.extend_from_slice(&encode_character(&down));

    let mut corner = [0u8; 64];
    for i in 0..=MAP_MARKER_ARM {
        corner[i] = MAP_OUTLINE_INDEX;
        corner[8 * i] = MAP_OUTLINE_INDEX;
    }
    for i in 1..=MAP_MARKER_ARM {
        corner[8 + i] = MAP_SYMBOL_COLOR_INDEX as u8;
        corner[8 * i + 1] = MAP_SYMBOL_COLOR_INDEX as u8;
    }
    room_graphics.extend_from_slice(&encode_character(&corner));

    let mut cell_corner = [0u8; 64];
    for i in 1..MAP_CELL_MARKER_ARM {
        cell_corner[8 + i] = MAP_CELL_MARKER_COLOR_INDEX as u8;
        cell_corner[8 * i + 1] = MAP_CELL_MARKER_COLOR_INDEX as u8;
    }
    room_graphics.extend_from_slice(&encode_character(&cell_corner));

    // The cursor's two characters, with transparency as color 0, and its palette.
    let cursor = read_png(include_bytes!("../../../data/dungeon_progress/cursor.png"))?;
    let mut cursor_colors = Vec::new();
    let mut cursor_bytes = Vec::new();
    for cell_x in [0, 8] {
        let tile = get_object_tile(&cursor, &mut cursor_colors, cell_x, 0);
        cursor_bytes.extend_from_slice(&encode_character(&tile));
    }
    cursor_bytes.extend_from_slice(&[0, 0]);
    for color in &cursor_colors {
        cursor_bytes.extend_from_slice(&encode_color(*color).to_le_bytes());
    }
    // The dungeon map's symbols share the palette.
    cursor_bytes.resize(0x40 + 2 * MAP_CELL_MARKER_COLOR_INDEX, 0);
    cursor_bytes.extend_from_slice(&encode_color(MAP_CELL_MARKER_COLOR).to_le_bytes());
    cursor_bytes.resize(0x40 + 2 * MAP_CHEST_COLOR_INDEX, 0);
    for color in [small_chest_color, big_chest_color] {
        cursor_bytes.extend_from_slice(&encode_color(color).to_le_bytes());
    }
    for color in MAP_SYMBOL_COLORS {
        cursor_bytes.extend_from_slice(&encode_color(color).to_le_bytes());
    }

    let button_sheet = read_png(include_bytes!("../../../data/button_hints.png"))?;
    let mut button_colors = Vec::new();
    let mut button_bytes = Vec::new();
    for y in [0, 8] {
        for x in (0..button_sheet.width).step_by(8) {
            let tile = get_object_tile(&button_sheet, &mut button_colors, x, y);
            button_bytes.extend_from_slice(&encode_character(&tile));
        }
    }
    ensure!(
        button_colors.len() <= 15,
        "button hints use {} colors, more than 15",
        button_colors.len()
    );
    button_bytes.extend_from_slice(&[0, 0]);
    for color in &button_colors {
        button_bytes.extend_from_slice(&encode_color(*color).to_le_bytes());
    }
    button_bytes.resize(BUTTON_HINTS_SIZE, 0);

    let mut marker_colors = Vec::new();
    let mut marker_bytes = Vec::new();
    for bytes in [
        include_bytes!("../../../data/map_portals.png").as_slice(),
        include_bytes!("../../../data/whirlpools.png"),
    ] {
        let sheet = read_png(bytes)?;
        for x in (0..sheet.width).step_by(8) {
            let tile = get_object_tile(&sheet, &mut marker_colors, x, 0);
            marker_bytes.extend_from_slice(&encode_character(&tile));
        }
    }
    ensure!(
        marker_colors.len() == 5,
        "portal and whirlpool markers use {} colors, not 5",
        marker_colors.len()
    );
    let unknown_prize = read_png(include_bytes!("../../../data/unknown_prize.png"))?;
    let mut unknown_prize_colors = UNKNOWN_PRIZE_COLORS.to_vec();
    let mut tile = get_object_tile(&unknown_prize, &mut unknown_prize_colors, 0, 0);
    ensure!(
        unknown_prize_colors.len() == 2,
        "the unrevealed prize marker uses colors other than its white and black"
    );
    for pixel in &mut tile {
        // The flute numbers' white and black are colors 9 and 13 of their palette.
        *pixel = match *pixel {
            0 => 0,
            1 => 9,
            _ => 13,
        };
    }
    marker_bytes.extend_from_slice(&encode_character(&tile));
    // The Light World's colors, then the Dark World's.
    for color in &marker_colors {
        marker_bytes.extend_from_slice(&encode_color(*color).to_le_bytes());
    }
    marker_colors[3..].copy_from_slice(&DARK_WHIRLPOOL_COLORS);
    for color in &marker_colors {
        marker_bytes.extend_from_slice(&encode_color(*color).to_le_bytes());
    }

    for world in 0..2 {
        let mut page = read_png(overworld_background)?;
        // The Light World's Compass sets bit 1, and the Dark World's bit 0.
        let compass_bit = 2 >> world;
        draw_title(&mut page, &glyphs, OVERWORLD_TITLE);
        for area in &patches.overworld_progress[world] {
            let [column, row] = area.position;
            draw_name(
                Some(&mut page),
                &font,
                &area.name,
                8 * usize::from(column),
                8 * usize::from(row),
            )
            .with_context(|| format!("name of {}", area.name))?;
            for (id, [column, row]) in &area.locations {
                let address = get_vram_address(
                    OVERWORLD_BG2_TILEMAPS[world],
                    8 * usize::from(*column),
                    8 * usize::from(*row),
                );
                let mut reveal_mask = compass_bit;
                if let Some((_, bit)) = crate::items::get_inscription(id.room_id.0, id.item_id) {
                    reveal_mask |= bit;
                }
                table.extend(get_location_record(id, address, reveal_mask)?);
            }
        }
        pages.push(page);
    }
    table.extend_from_slice(&0u16.to_le_bytes());

    let mut tilemaps = Vec::new();
    for page in pages.iter().chain(&map_pages) {
        for tile_y in 0..32 {
            for tile_x in 0..32 {
                let mut word = 0;
                if tile_y < HEIGHT / 8 {
                    let tile = get_tile(page, &mut palette, tile_x * 8, tile_y * 8);
                    word =
                        add_character(&mut characters, &mut character_indexes, &tile) | PALETTE_2;
                }
                tilemaps.extend_from_slice(&word.to_le_bytes());
            }
        }
    }
    let map_tilemaps = tilemaps.split_off(pages.len() * DUNGEON_MAP_PAGE_SIZE);
    // The screens upload this many characters.
    ensure!(
        characters.len() <= usize::from(ROOM_CHARACTER_BASE),
        "progress screen pages use {} characters, more than {}",
        characters.len(),
        ROOM_CHARACTER_BASE
    );

    // Palette 3 replaces each bright symbol color with its faded one, and gold with gray.
    let mut faded_colors = HashMap::new();
    for y in 0..8 {
        for x in 0..8 * FADED_SYMBOLS {
            faded_colors.insert(sheet.get_pixel(x, y), sheet.get_pixel(x, y + 8));
        }
    }
    for y in 0..16 {
        for x in 0..16 {
            faded_colors.insert(
                sheet.get_pixel(GOLD_BIG_KEY_X + x, y),
                sheet.get_pixel(GRAY_BIG_KEY_X + x, y),
            );
        }
    }
    ensure!(
        palette.len() <= 15,
        "progress screen pages use {} colors, more than 15",
        palette.len()
    );
    let mut palette_bytes = vec![0; 2];
    for color in &palette {
        palette_bytes.extend_from_slice(&encode_color(*color).to_le_bytes());
    }
    palette_bytes.resize(34, 0);
    for color in &palette {
        let faded = faded_colors.get(color).unwrap_or(color);
        palette_bytes.extend_from_slice(&encode_color(*faded).to_le_bytes());
    }
    palette_bytes.resize(64, 0);

    let symbols = &patches.symbols;
    let mut context = patcher.context("progress screen pages");
    context.write(symbols.progress_characters.to_pc(), characters.concat())?;
    context.write(symbols.progress_tilemaps.to_pc(), tilemaps)?;
    context.write(symbols.progress_palettes.to_pc(), palette_bytes)?;
    context.write(symbols.progress_table.to_pc(), table)?;
    context.write(symbols.progress_cursor.to_pc(), cursor_bytes)?;
    context.write(symbols.button_hints.to_pc(), button_bytes)?;
    context.write(symbols.map_marker_graphics.to_pc(), marker_bytes)?;
    context.write(symbols.dungeon_map_table.to_pc(), map_table)?;
    context.write(symbols.dungeon_map_pages.to_pc(), map_tilemaps)?;
    context.write(symbols.dungeon_map_floors.to_pc(), floor_records.concat())?;
    context.write(symbols.dungeon_map_rooms.to_pc(), drawings.concat())?;
    context.write(symbols.dungeon_map_room_graphics.to_pc(), room_graphics)?;
    context.write(symbols.dungeon_map_symbols.to_pc(), map_symbols)?;
    context.write(symbols.dungeon_map_legends.to_pc(), legends)
}

/// The vanilla dungeon map's floor sheet and the colors of its floor boxes and labels.
struct FloorGraphics<'a> {
    sheet: &'a [[[u8; 8]; 8]],
    box_colors: &'a [Color],
    label_colors: &'a [Color],
}

/// Draw a floor box at x, y, highlighted or plain, labeled with two of the floor sheet's glyphs, as
/// the vanilla dungeon map composes it from BG characters and OBJ highlight and labels.
fn draw_floor_box(
    image: &mut Image,
    graphics: &FloorGraphics,
    x: usize,
    y: usize,
    glyphs: [usize; 2],
    highlighted: bool,
) {
    for tile_y in 0..2 {
        for tile_x in 0..4 {
            // The edge columns use the edge character, and the right half and bottom row mirror
            // the left half and top row.
            let character = if tile_x == 0 || tile_x == 3 { 0 } else { 1 };
            for pixel_y in 0..8 {
                for pixel_x in 0..8 {
                    let source_x = if tile_x >= 2 { 7 - pixel_x } else { pixel_x };
                    let source_y = if tile_y == 1 { 7 - pixel_y } else { pixel_y };
                    let box_index =
                        graphics.sheet[FLOOR_BOX_CHARACTERS[character]][source_y][source_x];
                    let mut color = graphics.box_colors[usize::from(box_index)];
                    let highlight_index =
                        graphics.sheet[FLOOR_HIGHLIGHT_CHARACTERS[character]][source_y][source_x];
                    if highlighted && highlight_index != 0 {
                        color = graphics.label_colors[usize::from(highlight_index)];
                    }
                    image.set_pixel(x + 8 * tile_x + pixel_x, y + 8 * tile_y + pixel_y, color);
                }
            }
        }
    }
    for (index, &glyph) in glyphs.iter().enumerate() {
        for pixel_y in 0..8 {
            for pixel_x in 0..8 {
                let color_index = graphics.sheet[glyph][pixel_y][pixel_x];
                if color_index != 0 {
                    image.set_pixel(
                        x + FLOOR_LABEL_OFFSET.0 + 8 * index + pixel_x,
                        y + FLOOR_LABEL_OFFSET.1 + pixel_y,
                        graphics.label_colors[usize::from(color_index)],
                    );
                }
            }
        }
    }
}

/// Return the number of columns of a dungeon's location symbols: six if more than 25, else five.
fn get_symbol_columns(dungeon: &ProgressDungeon) -> usize {
    if dungeon.locations.len() > 25 { 6 } else { 5 }
}

/// Return the top-left of each dungeon's box. Boxes fill rows of two, each a name line, then the
/// taller box's content, then a blank line. Content is at least the Big Key's two lines, and
/// otherwise as tall as the Small Key slots, three to a line, or the item locations.
fn place_dungeons(dungeons: &[ProgressDungeon], hud_slots: &[u8]) -> Vec<(usize, usize)> {
    let mut positions = Vec::new();
    let mut y = FIRST_ROW_Y;
    for row in dungeons.chunks(2) {
        let mut lines = 2usize;
        for (dungeon, &x) in row.iter().zip(&COLUMN_X) {
            let start = usize::from(dungeon.row) * 8;
            let mut keys = 0usize;
            for &slot in &hud_slots[start..start + 8] {
                if slot != 0xff {
                    keys += 1;
                }
            }
            lines = lines.max(keys.div_ceil(3)).max(
                dungeon
                    .locations
                    .len()
                    .div_ceil(get_symbol_columns(dungeon)),
            );
            positions.push((x, y));
        }
        y += 8 * (lines + 2);
    }
    positions
}

/// Return the VRAM word address of the tilemap entry at pixel x, y.
fn get_vram_address(tilemap: usize, x: usize, y: usize) -> u16 {
    (tilemap + y / 8 * 32 + x / 8) as u16
}

/// Return the BGR555 encoding of a color.
fn encode_color([red, green, blue]: Color) -> u16 {
    u16::from(red >> 3) | u16::from(green >> 3) << 5 | u16::from(blue >> 3) << 10
}

/// Draw the title's capitals with white bodies and black outlines.
fn draw_title(page: &mut Image, glyphs: &[[u8; 44]], (title, title_x): (&str, usize)) {
    for (index, character) in title.chars().enumerate() {
        if character == ' ' {
            continue;
        }
        let glyph = &glyphs[GLYPH_A + usize::from(character as u8 - b'A')];
        for half in 0..2 {
            for row in 0..8 {
                let plane_0 = glyph[22 * half + 2 * row];
                let plane_1 = glyph[22 * half + 2 * row + 1];
                for column in 0..8 {
                    let shift = 7 - column;
                    let color = (plane_0 >> shift) & 1 | ((plane_1 >> shift) & 1) << 1;
                    if color == 0 {
                        continue;
                    }
                    let x = title_x + 8 * index + column;
                    let y = TITLE_Y + 8 * half + row;
                    page.set_pixel(x, y, if color == 2 { WHITE } else { BLACK });
                }
            }
        }
    }
}

/// Draw a dungeon or area name in uppercase, except for "of", as `draw_text` does.
fn draw_name(
    page: Option<&mut Image>,
    font: &Image,
    name: &str,
    x: usize,
    y: usize,
) -> Result<usize> {
    let mut words = Vec::new();
    for word in name.split(' ') {
        if word == "of" {
            words.push(word.to_owned());
        } else {
            words.push(word.to_uppercase());
        }
    }
    draw_text(page, font, &words.join(" "), x, y)
}

/// Draw text in the small font with its glyph cells' top-left at x, y, or only measure it without
/// a page, and return its width. Each glyph advances by its width less one, so that adjacent
/// outlines overlap.
fn draw_text(
    mut page: Option<&mut Image>,
    font: &Image,
    text: &str,
    x: usize,
    y: usize,
) -> Result<usize> {
    let mut pen = x;
    for (index, word) in text.split(' ').enumerate() {
        if index > 0 {
            pen += NAME_SPACE;
        }
        for character in word.chars() {
            // The font's rows hold capitals, lowercase letters, and digits followed by ' and -.
            let (column, row) = match character {
                'A'..='Z' => (character as usize - 'A' as usize, 0),
                'a'..='z' => (character as usize - 'a' as usize, 1),
                '0'..='9' => (character as usize - '0' as usize, 2),
                '\'' => (10, 2),
                '-' => (11, 2),
                _ => bail!("the small font has no {character:?}"),
            };
            let mut width = 0;
            for glyph_y in 0..8 {
                for glyph_x in 0..8 {
                    let color = font.get_pixel(column * 8 + glyph_x, row * 8 + glyph_y);
                    if color == BLACK {
                        continue;
                    }
                    width = width.max(glyph_x + 1);
                    let color = if color == FONT_OUTLINE { BLACK } else { color };
                    if let Some(page) = &mut page {
                        page.set_pixel(pen + glyph_x, y + glyph_y, color);
                    }
                }
            }
            pen += width - 1;
        }
    }
    Ok(pen + 1 - x)
}

/// Return the palette 2 color indexes of the 8×8 tile at x, y, adding new colors to the palette.
fn get_tile(image: &Image, palette: &mut Vec<Color>, x: usize, y: usize) -> [u8; 64] {
    let mut tile = [0u8; 64];
    for tile_y in 0..8 {
        for tile_x in 0..8 {
            let color = image.get_pixel(x + tile_x, y + tile_y);
            // Index 0 is transparent and unused, since the pages are opaque.
            let index = match palette.iter().position(|&entry| entry == color) {
                Some(index) => index,
                None => {
                    palette.push(color);
                    palette.len() - 1
                }
            };
            tile[tile_y * 8 + tile_x] = index as u8 + 1;
        }
    }
    tile
}

/// Return the tilemap word of a tile of color indexes, without its palette bits: an existing
/// character in any flip, or a new 4bpp character.
fn add_character(
    characters: &mut Vec<[u8; 32]>,
    character_indexes: &mut HashMap<[u8; 64], u16>,
    tile: &[u8; 64],
) -> u16 {
    // Horizontal flip is bit 14 and vertical flip bit 15.
    for flip in 0..4 {
        let mut flipped = [0; 64];
        for y in 0..8 {
            for x in 0..8 {
                let source_x = if flip & 1 != 0 { 7 - x } else { x };
                let source_y = if flip & 2 != 0 { 7 - y } else { y };
                flipped[y * 8 + x] = tile[source_y * 8 + source_x];
            }
        }
        if let Some(&index) = character_indexes.get(&flipped) {
            return index | flip << 14;
        }
    }
    let index = characters.len() as u16;
    characters.push(encode_character(tile));
    character_indexes.insert(*tile, index);
    index
}

/// Return the OBJ color indexes of the 8×8 tile at x, y, adding new colors to the palette.
/// Transparent pixels are index 0, and the palette starts at index 1.
fn get_object_tile(image: &Image, palette: &mut Vec<Color>, x: usize, y: usize) -> [u8; 64] {
    let mut tile = [0u8; 64];
    for pixel_y in 0..8 {
        for pixel_x in 0..8 {
            if !image.is_opaque(x + pixel_x, y + pixel_y) {
                continue;
            }
            let color = image.get_pixel(x + pixel_x, y + pixel_y);
            let index = match palette.iter().position(|&entry| entry == color) {
                Some(index) => index,
                None => {
                    palette.push(color);
                    palette.len() - 1
                }
            };
            tile[pixel_y * 8 + pixel_x] = index as u8 + 1;
        }
    }
    tile
}

/// Return the 4bpp character of a tile of color indexes.
fn encode_character(tile: &[u8; 64]) -> [u8; 32] {
    let mut character = [0; 32];
    for y in 0..8 {
        for x in 0..8 {
            let color = tile[y * 8 + x];
            let bit = 0x80 >> x;
            for plane in 0..4 {
                if color & (1 << plane) != 0 {
                    character[(plane / 2) * 16 + 2 * y + plane % 2] |= bit;
                }
            }
        }
    }
    character
}

/// Decode a PNG into RGBA pixels.
fn read_png(bytes: &[u8]) -> Result<Image> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info()?;
    let mut buffer = vec![0; reader.output_buffer_size().context("PNG too large")?];
    let info = reader.next_frame(&mut buffer)?;
    let channels = info.color_type.samples();
    let mut pixels = Vec::new();
    for pixel in buffer[..info.buffer_size()].chunks(channels) {
        let alpha = if channels == 4 { pixel[3] } else { 255 };
        pixels.push([pixel[0], pixel[1], pixel[2], alpha]);
    }
    Ok(Image {
        width: info.width as usize,
        pixels,
    })
}
