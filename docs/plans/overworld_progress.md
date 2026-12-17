# Overworld progress screen

Add a screen summarizing the item locations outside dungeons, grouped by area, alongside the [dungeon progress screen](dungeon_progress.md). It shares that screen's frame, panel, title font, small font, symbols, and Y world switch, but has no keys: each line is one area, with its name and one symbol per item location.

## Controls

The overworld map and the two progress screens form a cycle, with L moving to the previous screen and R to the next:

| Screen | L | R |
| --- | --- | --- |
| Overworld map | Overworld progress | Dungeon progress |
| Dungeon progress | Overworld map | Overworld progress |
| Overworld progress | Dungeon progress | Overworld map |

- Moving between the map and either progress screen fades out and in over 8 frames each, as the dungeon progress screen does now.
- Moving between the two progress screens is instantaneous.
- L and R play the map's world-switch sound, as Y does, for every move of the cycle.
- Y switches between the Light World and Dark World on either progress screen. All three screens share `!ViewedArea`, so the viewed world carries over.
- X closes either progress screen and returns to gameplay, as on the dungeon progress screen.

## Layout

The titles are “LIGHT OVERWORLD” and “DARK OVERWORLD”, centered: their 8-pixel cells start at x = 68 and x = 72. Each world's background has the title gap sized to its title, as on the dungeon progress pages.

Each area takes one 8-pixel line, starting at y = 24, with no blank lines between areas:

- Areas are sorted by number of item locations, most first, with ties in list order.
- Symbols are left-aligned in a column starting at the first tile at least 2 pixels right of a name starting at x = 22 that is the page's longest. The Light World column is at x = 120 and the Dark World column at x = 144.
- Names are right-aligned to end 2 pixels before the symbol column.

The Light World has 22 areas, filling lines down to y = 200, and its widest line is Kakariko Village's 14 symbols, ending at x = 232. The Dark World has 11 areas. A list that does not fit the panel is an error at patch time.

Symbols follow the dungeon progress screen's tiers. A location is revealed only once it is collected: an uncollected location shows a bright “?” and a collected one shows its faded symbol. No map reveals overworld locations.

## Area lists

`data/overworld_progress.json` lists each world's areas, each with its name and its item locations as `[room_id, item_id]` pairs, since an area includes the houses and caves whose entrances are in it:

```json
{
  "light": [
    {"name": "Lost Woods", "locations": [[1, 1], [41, 1], [142, 1]]}
  ],
  "dark": [
    {"name": "Bumper Cave", "locations": [[6, 1]]}
  ]
}
```

The initial lists use the area of each location in its catalog hint marker, named as in fortune-teller region hints, in map order. Lockpicker's Corridor's item is listed under Dwarven Smithy. The catalog builder checks that every item location outside the rooms of `dungeon_progress.json` is listed exactly once, and sorts each world's areas by location count into the patch catalog.

## Rendering

The two progress screens share BG2 characters and palettes 2 and 3, and are loaded together during the fade from the map, so that switching between them only changes registers. All four pages' BG2 tilemaps are in VRAM at once:

| VRAM range | Size | Use |
| --- | ---: | --- |
| `$0000-$1FFF` | 16 KiB | BG2 characters, shared |
| `$2000-$23FF` | 2 KiB | Light World overworld progress BG2 tilemap |
| `$2400-$27FF` | 2 KiB | Dark World overworld progress BG2 tilemap |
| `$4000-$5FFF` | 16 KiB | OBJ characters, as left by the map |
| `$6000-$67FF` | 4 KiB | Dungeon progress BG2 tilemaps |
| `$6800-$6FFF` | 4 KiB | Dungeon progress BG3 tilemaps (key slots) |
| `$7000-$7FFF` | 8 KiB | HUD BG3 characters |

`$2000-$3FFF` holds map characters, which `ReloadMode1Map` already restores. The overworld progress screen shows only BG2 and OBJ, so its main screen designation hides BG3. `!ProgressScreen` (`$063B`, the vanilla Mode 7 center Y high byte, which the Mode 1 map leaves unused) records which progress screen is shown: 1 for dungeons and 2 for the overworld, its position in the cycle after the map at 0. With `!ViewedArea`, it selects `BG2SC`, `BG3SC`, and the main screen layers (`$1C` and `TM`) in `SelectProgressPage`, which NMI job `$15` runs while a progress screen is shown, so L, R, and Y between progress screens each take effect in one VBlank.

`progress_screens.asm` and the patcher's `progress_screens.rs` serve both screens: the state machine (`!ProgressState`), page selection, loading, and drawing are shared, and each screen's pages are rendered by the same patcher code from their own backgrounds and lists. The patcher writes the dungeon progress pages, then the overworld progress pages, to `ProgressTilemaps` in bank `$AE`. `place_areas` lays out the overworld lines and checks that they fit the panel.

### Location records

Overworld locations use the same location records as dungeon locations. To cover both reveal rules without special cases, each record stores its unrevealed tilemap word instead of the table's shared “?” word:

- Its BG2 address, its unrevealed word, its revealed word, its collected flag address and mask, and its Map bit.
- A collected location shows its revealed word faded; otherwise a location whose Map bit is held shows its revealed word; otherwise it shows its unrevealed word.
- An overworld location has Map bit 0, so it stays unrevealed until collected. A dungeon location always revealed by the key settings stores its revealed word as its unrevealed word, instead of Map bit 0.

The overworld locations follow the dungeon list in the table as one more list with no key slots and no Big Key.

## Steps

Each step should leave the game playable.

1. **Data and assets.** Done: `data/overworld_progress.json`, its reading, check, and sorting into the patch catalog's `overworld_progress`, and the backgrounds in `data/overworld_progress/`.
2. **Screen cycle.** Done: `progress_screens.asm` and `progress_screens.rs`, the overworld pages' static rendering, the L/R cycle, and the VRAM layout.
3. **Dynamic content.** Change the location records as above and draw the overworld symbols. Check a fresh save and one with collected overworld items, and recheck the dungeon progress screen's key settings cases.
4. **Documentation.** Document both progress screens in `docs/reference/engine/vram.md` and `docs/reference/gameplay.md`, add a CHANGELOG entry, and remove this plan and the dungeon progress plan.
