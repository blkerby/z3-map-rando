# Dungeon progress screen

Add a screen summarizing each dungeon's Small Keys, Big Key, and item locations, reached from the overworld map. The layout follows the mockup: a wooden frame around a dark panel, a title such as “DARK WORLD DUNGEONS” in the dialogue font on a black band over the top edge, and two columns of dungeon boxes. Each box has the dungeon name in the small font, its Small Key slots, its Big Key, and one symbol per item location.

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
- **Big Key**, 8×16, gray when not held and gold when held, from the mockup.
- **Location symbols**, one 8×8 symbol per item location, in a per-dungeon number of columns (5 for most, 6 for Ganon's Tower in the mockup). The symbol classifies the placed item: solid circle for Major, hollow circle for High, X for Big and Small Keys, square for Maps and Compasses, and dot for Mid, Minor, and Junk. A symbol is bright when its location is uncollected and faded when collected. “?” replaces the symbol under conditions still to be defined.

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

- The background (frame, panel, and empty title band) comes from a full-screen PNG extracted from the mockup.
- Titles use `data/english_font.2bpp` in its 8-pixel cells, so each glyph is two tile-aligned characters, using the glyph codes in `ENGLISH_GLYPHS`.
- Names are drawn pixel by pixel from `data/small_font.png` onto the panel color at fixed positions per box.
- The Big Key and location symbols, including “?”, come from a symbol sheet extracted from the mockup. Bright and faded variants share characters and differ by palette, as do the gray and gold Big Key.

The patcher writes the characters, both tilemaps, and the palettes to free ROM space recorded in `rom_map`, with exported symbols.

### Seed-dependent content

The catalog builder adds to the patch catalog the ordered item locations of each of the 13 dungeons, taken from the dungeon room files in `z3-json-data` (excluding Pyramid of Power), and the tier of each item kind from the item records. The patcher then writes one table per world:

- Per dungeon: its row (`$040C / 2`), the Big Key bit and its tilemap address (or none), and the BG3 tilemap address of its first Small Key slot.
- Per location: its BG1 tilemap address, its bright symbol's tilemap word, and its collected flag as a word address and mask. The fortune teller's resolution of `CollectedFlag` into an address and mask in `fortune_teller.rs` moves to a shared function used by both.

At load, during forced blank, the ASM copies both worlds' static tilemaps from ROM to VRAM and then writes each dynamic cell directly to VRAM: the faded palette for each collected location, the Big Key's palette, and each Small Key slot's tile. The slot tile comes from a routine factored out of the HUD key-grid drawing in `paired_keys.asm`, so the HUD and this screen classify keys identically. Hyrule Castle uses the Sewers row and both rows' bits, as receipts do.

## Steps

Each step should leave the game playable.

1. **Assets.** Commit `data/small_font.png`, then add an apostrophe for “THIEVES' TOWN”, “GANON'S TOWER”, and “AGAHNIM'S TOWER”. Extract the background and the symbol sheet from the mockup into `data/`.
2. **Static screen.** Render the static content in the patcher. Add the R, L, Y, and X controls, the 8-frame transitions, the VRAM layout, and the map reload without the HUD save. Verify a round trip between the map and the screen in both worlds, then exit and check the HUD, overworld graphics, and palettes.
3. **Dynamic content.** Add the catalog data, the patcher tables, the shared key-slot routine, and the drawing of keys, Big Keys, and location symbols. Check a seed in each key placement mode, including keys and dungeon items placed outside their dungeon.
4. **Documentation.** Move the lasting design into `docs/reference/engine/vram.md`, describe the controls in `docs/reference/gameplay.md`, add a CHANGELOG entry, and remove this plan.

## Later: dungeon maps

A cursor (the green arrow in the mockup, an OBJ) selects a dungeon. A opens that dungeon's map, and B on the dungeon map returns to this screen, including on a dungeon map opened with X inside a dungeon. Opening the vanilla dungeon map for a dungeon other than the current one, from the overworld, needs its own design.

## Open questions

- When does a location show “?” instead of its symbol?
- Which locations appear: boss prizes, boss Heart Containers, and fixed loose keys when loose keys are not randomized? Which symbol does an empty location (`Nothing`) use?
- Should locations appear in upstream order, or grouped by symbol?
