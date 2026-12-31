# Gameplay VRAM layout

Addresses below are VRAM word addresses. Sizes are physical bytes, so each `$400`-word tilemap screen block occupies 2 KiB.

The overworld uses a rearranged layout with 64x32 BG1 and BG2 tilemaps and an expanded shared character region. The BG3 reduction to a streamed 32x32 tilemap applies to dungeons as well, because both modes share the HUD and pause-menu paths; otherwise dungeons keep their vanilla layout.

The BG3 UI characters `$000–$17F` (vanilla sheets `$6A`, `$6B` and `$69`) are composed by the patcher and stored uncompressed, so `LoadDefaultGraphics` uploads them with one DMA ([`ui_graphics.asm`](../../../patches/src/ui_graphics.asm)). The map and progress screens reload them with the same upload. The patcher adds the HUD key characters `$15–$17`, swaps the heart characters' colors 1 and 3, and adds the Y badge at `$150` and Grid quickswap's characters.

The animated menu streams one row per scroll step. Instant pause menu instead queues one 2 KiB upload from the menu buffer at `$7E1000` on each transition. Opening draws the inventory and sets BG3 vertical scroll to `$FF18`. Closing resets the scroll, clears the buffer and copies the rebuilt 330-byte HUD into row 2 and the following rows. Both transitions suppress the normal graphics and compact HUD transfers for that VBlank.

Grid quickswap uses columns 8–23 of BG3 rows 8–20 below the HUD. The bottle submenu uses columns 26–29 of the same rows, with its own selection ring. The patcher adds 91 item, cursor and placeholder characters to the UI characters' unused kana slots `$000–$014`, `$018–$028`, `$02D–$032` and `$151–$17F` ([`data/grid_tiles.bin`](../../../data/grid_tiles.bin)). Empty slots use four flips of character `$17F` to center a white 2×2 square with a black outline and transparent corners. Grid uses its own icon table with the inventory menu’s slot positions and variant offsets to build a separate tilemap at `$7ECCC0`, leaving the gameplay stripe buffer available. Opening Grid, showing or hiding the bottle column, switching bottles and inventory changes upload 13 complete rows (832 bytes). Cursor movement updates the old and new four-row bands (256 bytes each, once for the same band). Idle frames need no grid transfer. Closing uploads transparent rows from ROM. These transfers run before the existing NMI jobs so a message or other incoming interface can draw over the cleared area.

## Vanilla layout

| VRAM range | Size | Use |
| --- | ---: | --- |
| `$0000-$0FFF` | 8 KiB | BG2 64x64 tilemap |
| `$1000-$1FFF` | 8 KiB | BG1 64x64 tilemap |
| `$2000-$3FFF` | 16 KiB | Shared BG1/BG2 4bpp character graphics |
| `$4000-$5FFF` | 16 KiB | OBJ character graphics |
| `$6000-$6FFF` | 8 KiB | BG3/HUD 64x64 tilemap |
| `$7000-$7FFF` | 8 KiB | BG3/HUD character graphics |

## Overworld layout

The 64x32 BG1/BG2 tilemaps are at `$6000-$6FFF`, and the BG3 tilemap is at `$3C00`. OBJ and BG3 graphics keep their vanilla locations. The shared BG1/BG2 character region is 30 KiB, or 960 characters, compared with vanilla's 16 KiB and 512 characters.

| VRAM range | Size | Use |
| --- | ---: | --- |
| `$0000-$3BFF` | 30 KiB | Shared BG1/BG2 4bpp character graphics |
| `$3C00-$3FFF` | 2 KiB | BG3/HUD 32x32 tilemap |
| `$4000-$5FFF` | 16 KiB | OBJ character graphics |
| `$6000-$67FF` | 4 KiB | BG2 64x32 tilemap |
| `$6800-$6FFF` | 4 KiB | BG1 64x32 tilemap |
| `$7000-$7FFF` | 8 KiB | BG3/HUD character graphics |

## Mode 1 world map

The [map compiler](../../../crates/patcher/src/retiling/world_map.rs) combines terrain and clouds on BG1. The two worlds share 1,024 4bpp characters including a blank tile. Each world has eight 16-color palettes. Tilemap words select the palette and flips.

| VRAM range | Size | Use |
| --- | ---: | --- |
| `$0000-$3FFF` | 32 KiB | Shared map characters |
| `$4000-$5FFF` | 16 KiB | OBJ characters |
| `$6000-$67FF` | 4 KiB | Light World BG1 |
| `$6800-$6FFF` | 4 KiB | Reserved for Light World BG2 |
| `$7000-$77FF` | 4 KiB | Dark World BG1 |
| `$7800-$7FFF` | 4 KiB | Reserved for Dark World BG2 |

The [world map patch](../../../patches/src/overworld_world_map.asm) keeps a 64×32 window of each 64×64 tilemap in VRAM, composing each row in WRAM before its upload (see [cloud cover](#cloud-cover)). Both windows start at the top visible tile row and wrap every 32 rows. Each vertical tile crossing queues one new 128-byte row per world for NMI job `$15`. Each composed row is contiguous and transfers in two halves to the two 32×32 screen blocks. BG2 stays disabled. Dark World BG1 displaces the first 4 KiB of HUD graphics. On exit, during forced blank, the map reloads the HUD graphics from scratch. Opened from an interior, the map enters and leaves through the vanilla dungeon map's fade, save, and restore stages, which rebuild the room; their forced-blank restore also returns to the underworld layout and reloads the HUD graphics. In a dungeon, the map loads as from any interior, including its marker graphics, but skips its brightening, and the progress screens start with the dungeon's map page.

The 256×224 viewport stays within the central 320×320 pixels of the 512×512 map. The D-pad pans from Link's position at a fixed scale. Y switches the viewed world at the same camera position. The tilemap base, palette, and sprites change together during VBlank. Link appears only in his current world.

The flute menu opens on the first destination and moves up to three pixels per axis per frame to keep the selection at least 32 pixels from each edge. Selection and confirmation remain active during motion.

### Cloud cover

Each frame on the overworld, the map patch records the 256x256-pixel screens at four points around the viewport's center (`!explore_distance` sets how far) in `$7EF490-$7EF4CF`: 16 words for the Light World, then 16 for the Dark World, one per row of screens, with bit 0 the leftmost. Screens are positions in the world, which the map layout does not change during a game. Loading the map copies these rows, and if the `SharedExploration` customization flag is set, combines both worlds' rows, or uncovers every screen if either overworld Map is held. The saved rows stay separate, so the customization can change for an existing save. Loading then uncovers each screen directly between two uncovered ones, repeating until none are left, since the cloud edges on both sides would not fit. It then marks the uncovered cells, along with a mask for each other cell of its uncovered neighbors and whether it is narrow, one of exactly two covered cells between uncovered ones in its row, in an 18x18 grid per world: the 16x16 screens of 2x2 tiles, and a border of cells for the clouds around the map.

A row starts from the world's tilemap under full cloud cover. Uncovered cells copy their tiles from the uncovered tilemap, and cells with uncovered neighbors copy the nonzero words of an edge pattern, one per mask, which the map compiler writes for each world. If the world's overworld Map is held, or either Map with `SharedExploration`, the row is copied whole from the uncovered tilemap instead, which has its own border.

The compiler takes the full cover from the Light World's `Full Cloud Cover` layer for both worlds, substituting the Dark World's cloud palette. The edges use the tiles of the `one room visible` layer, which is only an example for artists; `get_cloud_edge` chooses them. Narrow cells have their own top edge, and plain cloud inside their edges.

The top of the Tower of Hera or Ganon's Tower spans two screens. While clouds cover either, it shows over them as a 16x16 sprite, which matches any uncovered half, under the map's other markers. If either screen, or either of the two below them, is uncovered, the row's composition also copies the two tiles of the tower's base from the uncovered tilemap, in place of cloud edges. The compiler gives those tiles BG priority, so that they cover the sprite's lower half, which has a cloud outline. Loading the map uploads both towers' OBJ characters to `$40-$43` and `$50-$53`, common sprite characters that the map does not otherwise use and that every exit reloads, and their shared colors to OBJ palette 6, tinted when it rains. The compiler takes them from tiles 66 to 69 of each world's cloud palette.

An uncollected prize's marker shows its pendant or crystal when its world's prizes are revealed: when the world's overworld Map is held, in the Light World when Sahasrahla's item is received (`$7EF3D4` bit `$02`), or in the Dark World when Agahnim is defeated (`$7EF3C5` at least 3). Otherwise, it shows a "?" if the screen of its dungeon's door is among the uncovered rows. The "?" is the 8x8 OBJ character `$4B`, which the map loads after the portal and whirlpool characters, in the flute numbers' OBJ palette 1. It blinks as pendants do, showing for 16 frames of every 32, in step with the crystals' icons. The patcher converts it from [`data/unknown_prize.png`](../../../data/unknown_prize.png), whose two opaque colors stand for the flute numbers' white and black. The Tower of Hera's "?" instead follows the test for showing the tower's base, so its `PrizeDoorScreens` entry is unused. The patcher writes each door's row and screen bit to `PrizeDoorScreens` from the layout. The door's screen can differ from the marker's, so a marker may show over clouds.

Portal and whirlpool markers show on the map of their world, and on the flute map, when the world's overworld Map is held or the screen that contains the portal or whirlpool is among the uncovered rows. The patcher writes each marker's position and its row and screen bit to `MapMarkers`. The markers are 8x8 objects in OAM slots `$12-$21`, under the map's other markers. Portals cycle through OBJ characters `$44` to `$46` and whirlpools through `$47` to `$4A`, showing each for 16 frames. The characters load with the tower tops' characters. Their colors are the first 5 of OBJ palette 5: 3 for portals, then 2 for whirlpools, which differ in the Dark World to match its water. The progress screens replace this palette, so the map loads the viewed world's colors on return, as well as on opening and switching worlds. The patcher converts the markers from [`data/map_portals.png`](../../../data/map_portals.png) and [`data/whirlpools.png`](../../../data/whirlpools.png).

### Progress screens

The [dungeon and overworld progress screens](../gameplay.md#progress-screens) run in Mode 1 within the map's control stage ([`progress_screens.asm`](../../../patches/src/progress_screens.asm)). Fading in from the map loads both screens and the dungeon map pages' characters during forced blank, so that moving between the screens, or Y between worlds, only changes `BG2SC`, `BG3SC`, and the main screen layers in one VBlank, and moving to a dungeon map page only adds the uploads of its key legend and its tilemap, a frame apart. NMI job `$15`, which switches the map's world, runs `SelectProgressPage` instead while a progress screen is shown, choosing the page from `!ProgressScreen` and `!ViewedArea`.

| VRAM range | Size | Use |
| --- | ---: | --- |
| `$0000-$2A7F` | 21.25 KiB | BG2 characters `$000-$2A7`, shared by the progress pages and dungeon map pages |
| `$2A80-$33FF` | 4.75 KiB | Dungeon map room characters, BG2 `$2A8-$33F` |
| `$3400-$37FF` | 2 KiB | Dungeon map page BG2 32x32 tilemap, shared by both worlds |
| `$3800-$3BFF` | 2 KiB | Light World overworld progress BG2 32x32 tilemap |
| `$3C00-$3FFF` | 2 KiB | Dark World overworld progress BG2 32x32 tilemap |
| `$4000-$53FF` | 10 KiB | OBJ characters, as left by the map, with the dungeon progress cursor in `$45E0-$45FF` and the dungeon map's item symbols, locks, stairs, and Link's position markers in `$5000-$527F` |
| `$5400-$57FF` | 2 KiB | Dungeon map page BG3 32x32 tilemap (key legend), in OBJ name table 2 |
| `$5800-$5FFF` | 4 KiB | OBJ characters, as left by the map, including the button hints in `$5800-$58DF` and `$5900-$59DF` |
| `$6000-$67FF` | 4 KiB | Light and Dark World dungeon progress BG2 32x32 tilemaps |
| `$6800-$6FFF` | 4 KiB | Light and Dark World dungeon progress BG3 32x32 tilemaps (key slots) |
| `$7000-$77FF` | 4 KiB | HUD BG3 characters `$000-$0FF` |
| `$7800-$7BFF` | 2 KiB | The shown dungeon's key legend BG3 characters `$100-$17F` |
| `$7C00-$7FFF` | 2 KiB | Gameplay BG3 characters |

The screens reload only the UI characters `$7000-$7BFF`. `$7C00-$7FFF` keeps gameplay BG3 characters that no exit reloads, so the tilemaps stay out of it. A dungeon map page's key legend replaces UI characters `$100-$17F`, which the screens do not show, and its BG3 tilemap uses OBJ name table 2 past the item symbols, which the map does not use. Both exits reload both.

BG2 (4bpp) holds everything except the Small Key slots and the dungeon map's key legend, which use BG3 so that the slots reuse the HUD's characters, palettes, and tilemap words. The overworld progress screen hides BG3. BG3 palettes occupy colors 0–31, so BG2 uses palettes 2 and 3, and the dungeon map's rooms palettes 4 to 6. Colors 0–31 come from the gameplay palette. The map uses only BG1, so its scroll and color math stay in place for the return.

This stays within the VRAM the map overwrites, so the map's exit restores gameplay, and its forced-blank HUD restore returns `BG2SC` and `BG3SC` to the overworld layout. Loading reloads the HUD characters, which the dungeon progress screen's key slots use. Opening the map indoors or outdoors selects Link's overworld map pose (`$01FC`). The sprite upload places the overworld icon in the head tiles (OBJ character `$000`) and the dungeon floor icon in the unused body tiles (`$002`). Both remain available while the map suspends per-frame sprite uploads. Returning to the map calls `ReloadWorldMap`, which reloads the map's characters, tilemap window, and palette at the current camera and viewed world.

The dungeon progress screen's cursor is OBJ characters `$05E–$05F` in OBJ palette 5, whose first colors the map's portal and whirlpool markers use while the map shows. The dungeon map's item symbols and chest markers are OBJ characters `$100-$10B` in name table 2, which the map does not use, in colors 12 to 15 of the same palette. Small Key locks use characters `$10C-$123` for north, west, and staircase locks per HUD slot, with the eight HUD key colors copied to colors 4 to 11, outlined in the cursor's black. Staircase arrows use characters `$124-$125` in the small chest’s yellow. Link's position marker uses character `$126`, a corner in the symbols' white outlined on its outer side in the cursor's black, and the marker of his cell on other floors character `$127`, a corner in red, color 3. A locked staircase uses the same spent-key bit for its lock and arrow. The lock uses character `$FF` after unlocking and the arrow uses `$FF` before unlocking, so the renderer skips the hidden symbol. Both exits reload these characters with the gameplay sprite graphics, and every palette. A on the dungeon progress screen sets `!ProgressState` to its open-legend state, in which the next NMI's job `$15` uploads the selected dungeon's key legend from bank `$B5`: its BG3 tilemap rows (256 bytes) and characters (at most 2 KiB). The frame after sets the open-page state, in which the next NMI copies its map page tilemap (2 KiB) from bank `$B3` to the dungeon map page. The frame after that selects the page and queues the stripes of its key legend's icons and its floor, which the following NMI uploads along with the page switch. B only selects the dungeon progress page. The pages share the progress screens' characters and palettes. Each floor's record in bank `$B4` holds the vanilla stripes (`$14` = 1, from `$1002`) that redraw its box plain or highlighted, each of its 5×5 cells' room and drawing, a pointer to its symbol records, and the dungeon's bit in the saved Map and Compass words. A drawing is a cell's 4×4 tilemap words in the bright palette 4; palette 5 holds the same colors dimmed as vanilla dims unvisited rooms, and palette 6 hides the rooms, leaving the cell's black and grid lines. Unvisited quadrants are dim with the Map and hidden without it, as in vanilla. Opening a page or switching floors queues the box stripes and one stripe per tile row of the 20×20-tile room area for the next NMI, about 930 bytes, choosing each quadrant's palette from its room's saved visited bits and the Map. This runs past the vanilla general stripe buffer `$1000-$10FF` into the room-drawing stripe buffer `$1100-$197F`, which is unused while the map is open, since every exit from the map rebuilds the room. Each frame, the floor's symbols are drawn as OBJ from slot 5, from their records' screen positions, characters, and collected flags, where their quadrant's visited bit or the Map shows them. The Compass shows item symbols, marked by bit `$80` of their quadrant byte, in every quadrant, and selects their revealed characters. A lock uses the same character with or without the Compass, and its spent-key bit suppresses the symbol once unlocked. On Link's current dungeon's page, the floor indicator uses OBJ character `$002` in OAM slot 0. While his floor is shown, his position marker is four flipped copies of character `$126` in slots 1 to 4, over the symbols, centered on his body scaled to his room's cell; opening the map finds his room `$A0` in his floor's grid, and an 8-entry table stepped every 4 frames of `$1A` sets the corners' distance from the center. On his dungeon's other floors, four flipped copies of character `$127` follow the symbols' slots, so that they are drawn under them, on the inner pixel of the grid lines at the corners of the cell holding that center.

In rain, color math halves the map's terrain and clouds but does not affect objects. `LoadMarkerPalettes` instead loads the palettes of the button hints and of the map's and flute menu's markers (Link, prizes, mirror portal, hint marks, and destination numbers) at 75% brightness, from gameplay's colors before its own rain tint. The tower tops and portal and whirlpool markers load at 50% to match the terrain. The progress screens and dungeon map pages reload the button hints' and Link's palettes at full brightness, and returning to the map dims them again.

The [button hints](../gameplay.md#progress-screens) of the map, the progress screens, and the dungeon map pages are 16x16 objects from OBJ characters `$180-$18D` and `$190-$19D` in name table 2, in OBJ palette 3. None of these screens otherwise use the characters or the palette. The map loads the characters once as it opens, and they stay in place on the progress screens. Every exit reloads the characters and the palette. The flute menu, whose destination numbers use palette 3, skips loading and drawing them. On the map, the hints use OAM slots 0 to 4, so they cover every other object; Link follows in slot 5 and the fortune tellers' hint markers in slots 6 and 7. On the progress screens and dungeon map pages, they use slots 123 to 127, which their other objects leave free. While Y is held, its object uses the pressed button's characters. The patcher converts them from [`data/button_hints.png`](../../../data/button_hints.png), whose buttons share 15 colors at most, and the progress backgrounds have gaps in their frames where the hints appear.

The key legend lists the dungeon's HUD key slots below the map in BG3 tile rows 23 to 26, in the HUD's rows of 3 and in columns 80 pixels apart: each slot's HUD tile, followed by its door's `shortName` in the small font, wrapped at spaces into lines at most 72 pixels wide. Each row of slots is as tall as its name with the most lines. The patcher renders each name in its key's HUD palette, using the key body's color (1 or 2) for the letters and black (3) for the outline. It stores each dungeon's deduplicated 2bpp characters, its four tilemap rows with blank icons, and each slot's icon position. Opening a page queues one stripe per icon, with the tile `GetKeySlotTile` chooses for its slot.

The [patcher](../../../crates/patcher/src/progress_screens.rs) renders the static pages into characters, tilemaps, and palettes in bank `$AE`, renders the vanilla dungeon map rooms of the input ROM doubled into deduplicated characters and drawings in bank `$B4`, renders each dungeon's key legend into bank `$B5`, and writes a table of each dungeon's key slots and Big Key and of every location's tilemap words, collected flag, and revealing Compass bit. Loading copies the tilemaps to VRAM, then writes each seed-dependent cell directly to VRAM from the table and the save state. `GetKeySlotTile` in `paired_keys.asm` chooses each key slot's tile for both the HUD and this screen.

## Dungeon layout

Dungeon BG1, BG2, their graphics, and OBJ graphics keep their vanilla locations. Only the BG3 entry differs from vanilla. Dungeons keep complete 64x64 BG1 and BG2 tilemaps resident and upload whole 32x32 quadrants before scrolling between rooms; they do not stream rows or columns as the camera moves.

| VRAM range | Size | Use |
| --- | ---: | --- |
| `$0000-$0FFF` | 8 KiB | BG2 64x64 tilemap |
| `$1000-$1FFF` | 8 KiB | BG1 64x64 tilemap |
| `$2000-$3FFF` | 16 KiB | Shared BG1/BG2 4bpp character graphics |
| `$4000-$5FFF` | 16 KiB | OBJ character graphics |
| `$6000-$63FF` | 2 KiB | BG3/HUD 32x32 tilemap |
| `$6400-$6FFF` | 6 KiB | Free |
| `$7000-$7FFF` | 8 KiB | BG3/HUD character graphics |

### Dungeon room data in WRAM

The room-object interpreter builds two 64×64 maps of final 8×8 tilemap words. Layer 1 (BG2) occupies `$7E2000–$7E3FFF` and layer 2 (BG1) occupies `$7E4000–$7E5FFF`. Each layer also has a 64×64 collision map with one byte per tile, at `$7F2000–$7F2FFF` and `$7F3000–$7F3FFF` respectively. Collision checks read these WRAM maps.

`LoadBasicObjectAttributes` derives initial collision from the character index, flip bits, and the tile-property table at `$7EFE00`. Later passes override tiles for doors, stairs, pegs, and other objects. A door's collision byte identifies a slot with its type, tilemap location, and direction. Stairs and hidden chests also retain locations used after the room loads.

For ordinary dynamic changes, the drawing routine updates the WRAM tilemap and `Underworld_PrepNextTilemapUpdateDMA` copies the affected words into a stripe command at `$7E1100` for NMI. Collision updates are separate. BG1 and BG2 can scroll independently for room effects.

## Register values

| Layout | `BG1SC` | `BG2SC` | `BG3SC` | `BG12NBA` |
| --- | ---: | ---: | ---: | ---: |
| Vanilla | `$13` | `$03` | `$63` | `$22` |
| Overworld | `$69` | `$61` | `$3C` | `$00` |
| Dungeons | `$13` | `$03` | `$60` | `$22` |

`BG1SC`, `BG2SC`, and `BG3SC` select each tilemap's base and dimensions. `BG12NBA` selects the shared BG1/BG2 character base. Every overworld scene uses the overworld layout.

## Randomized pickup graphics

Randomized pickups reuse the existing OBJ graphics footprints without changing the gameplay VRAM layout or borrowing Link, equipment, or follower tiles. Item receipts and pickups that cannot appear alongside them share the item-receipt slot: characters `$24/$25` at VRAM `$4240` and `$34/$35` at `$4340`. Heart Pieces, loose items (including torch items), and the Mushroom exchange reward use the vanilla Heart Piece slot: characters `$E0/$E1` at `$4E00` and `$F0/$F1` at `$4F00`. Each footprint holds four 8x8 4bpp tiles, totaling 128 bytes. This lets the Spectacle Rock pickup coexist with the falling Ether Tablet item, loose items with chest receipts, and the Mushroom exchange reward with potion purchases.

The item-placement patch caches artwork for the dedicated pickup slot in free WRAM and uploads it after the native dynamic OBJ transfers when a pickup uses that slot. Native graphics loading restores the common sheet on scene changes. The next visible pickup supplies its assigned artwork again. The dynamic item buffer continues to serve ordinary previews and native receipts. Every item graphics load invalidates the preview cache, and preparing the dedicated slot preserves the buffer and its cache identity. All item graphics, including rupee frames, use fixed 128-byte 4bpp ROM entries indexed by graphics ID. The patcher converts the vanilla artwork from the input ROM; custom artwork uses the same layout. `$7FF180-$7FF2FF` contains cache metadata and buffers, within the vanilla free range ending at `$7FF7FF`.

Narrow item images use transparent right-hand tiles and fit the carriers’ existing OAM allocations. Equipment previews reindex the native sword/shield artwork into common item palettes so displaying a different equipment tier does not recolor Link’s equipped sword or shield. Native receipt rendering still uses its original equipment palettes. HalfMagic uses the 16x16 icon from `data/item_icons/half-magic.png`, encoded as four 4bpp tiles in `patches/src/half_magic_graphics.inc`. Purple pixels become transparent; opaque pixels use the upper half of sprite palette 4, shared by Light World and Dark World. Both previews and receipts use this image, with 16x16 dimensions and centering. The receipt uses the normal item renderer and Half Magic's own grant and message table entries, without refilling magic. A shared loader copies the selected ROM entry into the dynamic item buffer for both pickups and receipts. The unified receipt tables reserve 256 entries each in bank `$B1`; the patcher copies their vanilla prefixes from the input ROM, while ASM supplies the Half Magic entries. The receipt bank also contains mirrors of the vanilla dungeon-mask and bottle lookup data required by the initializer. This allocation assumes that pickups sharing a footprint are never on screen together, which holds for the vanilla locations. Each dungeon supertile has at most one [loose item](../generation/keys.md#loose-carriers).
