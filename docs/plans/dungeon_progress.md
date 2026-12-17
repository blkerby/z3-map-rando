# Dungeon progress screen

Add a screen summarizing each dungeon's Small Keys, Big Key, and item locations, reached from the overworld map. The layout follows the mockup: a wooden frame around a dark panel, a title such as “DARK WORLD DUNGEONS” in the dialogue font in a gap in the frame's top edge, and two columns of dungeon boxes. Each box has the dungeon name in the small font, its Small Key slots, its Big Key, and one symbol per item location.

## Controls

- R on the overworld map opens the screen, showing the world currently viewed on the map.
- L returns to the overworld map.
- Y switches between Light World and Dark World dungeons, instantly as on the map. The screen and the map share `!ViewedArea`, so the world selected on either carries over to the other.
- X closes the screen and returns to gameplay, through the map's existing restore and exit stages.
- R and L transitions fade out and in over 8 frames each, stepping `INIDISP` brightness by 2 per frame. Opening and closing the map keep their current fades.

The flute menu shares the map loader but not its control routine, so it does not respond to R.

## Layout

The Dark World page lists, in two columns and row-major order, Palace of Darkness, Swamp Palace, Skull Woods, Thieves' Town, Ice Palace, Misery Mire, Turtle Rock, and Ganon's Tower. The Light World page uses the same grid for Hyrule Castle, Eastern Palace, Desert Palace, Tower of Hera, and Agahnim's Tower, leaving the remaining space blank. Agahnim's Tower has no Big Key, so its box omits the Big Key icon.

Each box contains:

- **Name**, in `data/small_font.png`. Glyphs are proportional, and each advances by its width minus 1 so that adjacent borders overlap. “of” is lowercase, as in the mockup.
- **Small Key slots**, in a 3-column grid, one per HUD key slot of the dungeon in `DungeonKeySlots` order. Each uses the HUD tile and palette: a dot when not found, the slot's colored key when held, and a check when spent.
- **Big Key**, 9×13 pixels, gray when not held and gold when held.
- **Location symbols**, one per item location except the boss prize, each in its own BG1 tile so that one tilemap word selects it, in a per-dungeon number of columns (5 for most, 6 for Ganon's Tower in the mockup). The symbol classifies the placed item: solid circle for Major, hollow circle for High, X for Big and Small Keys, hollow square for Maps and Compasses, and dot for Mid, Minor, and Junk. A location is revealed once it is collected or once its dungeon's Map is held, wherever the Map was found. An unrevealed location shows a bright “?”; a revealed location shows its symbol, bright while uncollected and faded once collected. A revealed empty location (`Nothing`) always shows a faded dot, as if it held a collected Junk item.

## Location order

[`data/dungeon_progress.json`](../../data/dungeon_progress.json) lists the dungeons of each world in display order, and each dungeon's locations in display order, so that locations can be reordered without code changes. It follows `paired_keys.json`: each dungeon has its upstream `room_id` and a `name` for readability, and each location is an upstream `items[].id` in that room. Boss prizes are not listed. The initial lists follow the upstream item order. The catalog builder checks that each dungeon's list contains every non-prize location in its room exactly once, and nothing else.

```json
{
  "light": [
    {"room_id": 97, "name": "Hyrule Castle", "item_ids": [1, 2, 3]}
  ],
  "dark": [
    {"room_id": 133, "name": "Palace of Darkness", "item_ids": [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]}
  ]
}
```

## Rendering

The screen is Mode 1 with two layers: BG1 (4bpp) for everything except the Small Key slots, and BG3 (2bpp) for the Small Key slots, so that they reuse the HUD's tiles, palettes, and tilemap words (`KeySlotTiles`, `!TileKeyDot`, `!TileKeyCheck` in `paired_keys.asm`) unchanged. BG3 palettes occupy colors 0–31, so BG1 uses palettes 2–7 and leaves palettes 0–1 to the HUD colors, loaded from the HUD palette at `$9BD660` (which already contains the customized heart color).

| VRAM range | Size | Use |
| --- | ---: | --- |
| `$0000-$3FFF` | 32 KiB | BG1 characters |
| `$4000-$5FFF` | 16 KiB | OBJ characters, as left by the map |
| `$6000-$63FF` | 2 KiB | Light World BG1 32×32 tilemap |
| `$6400-$67FF` | 2 KiB | Dark World BG1 32×32 tilemap |
| `$6800-$6BFF` | 2 KiB | Light World BG3 32×32 tilemap |
| `$6C00-$6FFF` | 2 KiB | Dark World BG3 32×32 tilemap |
| `$7000-$7FFF` | 8 KiB | HUD BG3 characters |

This stays within the VRAM the map already overwrites, so the map's existing exit restores gameplay. Opening the screen copies the 4 KiB of HUD characters that the map saved at `$7F2000` back to `$7000`. Returning to the map reruns `LoadMode1Map`, which borrows that range again, but it must skip saving it there: the saved copy is still valid. A flag set by the L transition selects this. The NMI job that commits `BG1SC` for the map also commits `BG3SC` on this screen, so Y switches both layers in one VBlank.

### Static content

The frame, panel, title band, title, and names do not depend on the seed. The patcher renders them at patch time into BG1 characters and one BG1 tilemap per world, deduplicating characters including flips:

- The background is `data/dungeon_progress/background_light.png` or `background_dark.png`: the frame and the empty panel, with the gap in the top edge sized to that world's title. The gap leaves 3 black pixels on each side of the title's 8-pixel cells, beyond which 2-pixel end caps close the frame. Both titles start at x = 48.
- Titles use the dialogue font's uppercase glyphs, which come from the input ROM rather than `data/english_font.2bpp` (lowercase and punctuation only). The patcher draws them from the glyphs it decodes in `graphics.rs`, with the body in white and the outline in black, in 8-pixel cells.
- Names are drawn pixel by pixel from `data/small_font.png` at fixed positions per box. In the font, black is transparent, gray is the outline (drawn black), and white is the body. The apostrophe follows the digits.
- `data/dungeon_progress/symbols.png` holds the symbols in 8×8 cells, bright in the first row and faded in the second: solid circle, hollow circle, X, hollow square, dot, and “?” (bright only). The gold and gray Big Keys follow in 16×16 cells. Transparent pixels show the panel. Bright and faded variants share characters and differ by palette, as do the gold and gray Big Keys; the patcher derives each alternate palette from the corresponding pixels of the two variants.

The patcher writes the characters, both tilemaps, and the palettes to free ROM space recorded in `rom_map`, with exported symbols.

### Seed-dependent content

The catalog builder reads the location order lists into the patch catalog as ordered `ItemLocationId`s per world and dungeon, along with the tier of each item kind from the item records. The patcher then writes one table per world:

- Per dungeon: its row (`$040C / 2`), its Map bit, the Big Key bit and its tilemap address (or none), and the BG3 tilemap address of its first Small Key slot.
- Per location: its BG1 tilemap address, its revealed symbol's tilemap word (already faded for an empty location), and its collected flag as a word address and mask. The fortune teller's resolution of `CollectedFlag` into an address and mask in `fortune_teller.rs` moves to a shared function used by both.

At load, during forced blank, the ASM copies both worlds' static tilemaps from ROM to VRAM and then writes each dynamic cell directly to VRAM: each location's “?”, bright symbol, or faded symbol, the Big Key's palette, and each Small Key slot's tile. The slot tile comes from a routine factored out of the HUD key-grid drawing in `paired_keys.asm`, so the HUD and this screen classify keys identically. Hyrule Castle uses the Sewers row and both rows' bits, as receipts do.

## Steps

Each step should leave the game playable.

1. **Assets.** Done: the apostrophe in `data/small_font.png`, the backgrounds and symbol sheet in `data/dungeon_progress/`, and the initial `data/dungeon_progress.json`.
2. **Static screen.** Render the static content in the patcher. Add the R, L, Y, and X controls, the 8-frame transitions, the VRAM layout, and the map reload without the HUD save. Verify a round trip between the map and the screen in both worlds, then exit and check the HUD, overworld graphics, and palettes.
3. **Dynamic content.** Add the location order lists to the catalog builder's configuration and the catalog data, the patcher tables, the shared key-slot routine, and the drawing of keys, Big Keys, and location symbols. Check a seed in each key placement mode, including keys and dungeon items placed outside their dungeon.
4. **Documentation.** Move the lasting design into `docs/reference/engine/vram.md`, describe the controls in `docs/reference/gameplay.md`, add a CHANGELOG entry, and remove this plan.

## Later: dungeon maps

A cursor (the green arrow in the mockup, an OBJ) selects a dungeon. A opens that dungeon's map, and B on the dungeon map returns to this screen, including on a dungeon map opened with X inside a dungeon. Opening the vanilla dungeon map for a dungeon other than the current one, from the overworld, needs its own design.
