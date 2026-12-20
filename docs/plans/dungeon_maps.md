# Dungeon maps and overworld maps

Replace the vanilla dungeon map with a double-size map, reachable both with X inside a dungeon and from the [dungeon progress screen](../reference/gameplay.md#progress-screens), showing each item location's symbol at its place in its room. Replace the per-dungeon Compasses with one overworld Map per world, which reveals that world's overworld item locations on the overworld progress screen. The layout follows `~/Documents/mockup2.png`.

## Controls

- On the dungeon progress screen, a cursor (an OBJ, the green arrow of the progress screen mockup) selects a dungeon. The D-pad moves it between the dungeon boxes of the viewed world. It starts on the first dungeon of the world, or on the dungeon whose map B returned from.
- A on the dungeon progress screen opens the selected dungeon's map, and B on a dungeon map returns to the dungeon progress screen, fading out and in as for L and R. A and B play the world-switch sound, as L and R do.
- X inside a dungeon opens its map, as in vanilla (done). Only B, X, Up, and Down act on a dungeon map; from the dungeon progress screen, L and R continue the cycle as usual.
- X in any other interior except Ganon's room opens the overworld map (done). It and the progress screens, when opened from an interior or a dungeon, center on the overworld area through which Link entered and show his marker at that entrance. A spawn counts as entering through its room's exit.
- Up and Down on a dungeon map switch floors instantly, with the pause menu's cursor sound (done). The map opens on Link's floor in his current dungeon, and otherwise on the floor of the dungeon's main entrance, `entrance_floor` in `data/dungeon_progress.json` (done).
- X closes any of these screens and returns to gameplay where it was opened, in a dungeon or on the overworld.

## Exit by reload

All screens of the cycle, and the dungeon map, are entered either from the overworld or from a dungeon. Instead of saving and restoring what each screen overwrites, closing any of them reloads the gameplay graphics, tilemaps, and palettes of the current overworld area or dungeon room from scratch during the fade, without reinitializing sprites or room state. The screens may then use VRAM freely, and need no case for how they were entered. Saving the HUD characters to `$7F2000` and restoring them is then unneeded.

On the overworld this is done: the map's exit reloads the overworld as in vanilla, and the HUD characters with one DMA from the characters the patcher composes. Within the group, what a screen overwrites and its neighbor needs is reloaded: the progress screens reload the HUD characters for their key slots, and returning to the map reloads the map. OBJ characters are left alone, since the map draws Link's head from his last gameplay graphics. The vanilla dungeon map's exit, which redraws the dungeon, is the starting point for a dungeon.

## Dungeon map

### Layout

As in the mockup:

- The dungeon's name in a framed box at the top left.
- The floor list below it, one labeled box per floor (“B1”, “1F”, …), with the shown floor highlighted and Link's head beside his current floor in his current dungeon (done). The boxes, labels, and highlight are the vanilla map's, composed from the input ROM. Hyrule Castle lists the Sewers' floors and, above them after a gap, the castle's floors, since their vanilla grids overlap.
- The floor's 5×5 grid of rooms in a frame at the right, each room 32×32 pixels: the vanilla dungeon map graphics scaled 2× at patch time from the input ROM, with their chests painted over with the floor. The entrance arrows, in the small chests' yellow but larger, stay. There is no new artwork (done).
- The key legend below: each of the dungeon's HUD key slots, with its tile, beside the short name of its door (done).

Each quadrant of a room Link has visited is drawn bright, and any other is drawn dim, whether or not the dungeon's Map is held (done). Setting `!HideUnmappedRooms` in `progress_screens.asm` restores vanilla's hiding of unvisited quadrants without the Map, for use if dungeon layouts are randomized.

### Item symbols

Each item location except the boss prize shows the dungeon progress screen's symbol at its place on the map, without its outline, as an OBJ: white until collected and dark blue after, as in the mockup. Every location is drawn, since every room is; with `!HideUnmappedRooms`, a location is drawn only when its quadrant is shown. Its symbol shows once it is revealed by the progress screen's rules, by collecting it, holding the dungeon's Map, or being an always-revealed key; until then, in place of “?”, it shows the vanilla map's chest as a marker: a yellow small chest, or an orange big chest at a big chest location. A location holding Nothing is dark blue once revealed (done).

In `data/dungeon_maps.json`, each dungeon's `items` array gives each location's position in pixels within its supertile's cell, the top-left of its 8×8 OBJ, so that positions can be tuned by hand. With `!HideUnmappedRooms`, the quadrant holding the symbol's center decides when it is shown. The supertile comes from z3-json-data, and the floor and cell from the input ROM's map grids. The initial file was generated once from the vanilla positions of chests, pot keys, and sprite drops, scaled to the cell and snapped to the nearest free 8-pixel tile covered by the room's drawing; torch, block, and freestanding keys started at the cell's center. The catalog builder checks that it lists exactly the dungeon progress screen's locations (done).

### Small Key locks

Each dungeon's `locks` array in `data/dungeon_maps.json` lists one entry per `door_id` in `paired_keys.json`. The `name` is for reference. The patcher uses the input ROM's north or west door face to select the cell and orientation. The signed `position` gives the top-left of the 8×8 symbol in pixels from the cell's top-left, independently of any staircase arrow. A staircase lock appears only on the locked side and shows the bottom half of the north door symbol. Each lock uses its key's HUD color, outlined in black, and disappears when the key is spent.

### Staircase arrows

Each dungeon's `stairs` array in `data/dungeon_maps.json` lists one arrow per staircase endpoint. The hexadecimal `supertile` selects the cell in the ROM's floor grids. As for items, `position` gives the top-left of the 8×8 symbol in pixels from the cell's top-left. Negative coordinates let arrows straddle a wall. Increasing X moves the arrow right and increasing Y moves it down. Moving an arrow leaves its lock in place. Each end of a staircase shows a yellow 6×3 triangle pointing up or down toward the destination floor. A stair entry with a `door_id` shows its arrow only after that Small Key door opens. The link uses the door ID regardless of where either symbol is drawn. Stairs between layers of the same room have no marker.

### Link's position

On Link's floor in his current dungeon, a bracket of four white corners with a black outer outline is centered on his position in his room's cell, in place of the vanilla brackets around the room. In a 32-frame cycle it holds contracted, 9 pixels across, for 8 frames, expands over 8, holds expanded, 15 pixels across, for 8, and contracts over 8. It is drawn over the item symbols, locks, and arrows. On his dungeon's other floors, the cell at the same place is marked instead by red corners on the inner pixel of its grid lines, 5 pixels long, still and drawn under the symbols. Neither is drawn when his room is not in his floor's grid.

### Rendering

The rooms are on BG2 with the name box and floor list, and switching floors uploads the new floor's room area in one VBlank. Item symbols, locks, and staircase arrows are OBJ, drawn each frame (done; see [vram.md](../reference/engine/vram.md#progress-screens)).

## Overworld maps

- The per-dungeon Compasses are replaced by one overworld Map per world, `Item::OverworldMap(World)`, saved as `{"overworld_map": "light"}` or `{"overworld_map": "dark"}`; dungeon Maps are `Item::DungeonMap(SourceRoomId)`, saved as `{"dungeon_map": <room ID>}`. The item kinds are `dungeon_map` and `overworld_map`, and there is no `compass` kind: Compasses are reserved for other uses. `World` is in `common_types` and serializes in lowercase. Overworld Maps are not progression, and stay in the `dungeon` category of `data/items.json`, which keeps them out of the item pool settings. The `overworld_map` record has no `upstream_name`, so the vanilla Compass resolves to no item kind, and its locations are ordinary.
- Generation places exactly one of each during the key placement phase, uniformly among the empty ordinary locations of its own world, as it places dungeon Maps within their scope. A location's world is that of its entrance for an interior, as for World key placement. With Key placement set to Anywhere, an overworld Map may be placed in either world. They are not in the item pool settings and have no placement weights.
- The 11 vanilla Compass locations become ordinary locations. After the two overworld Maps, 9 more locations are left for the item pool, so the default item pool's 20 Rupees rise from 23 to 32 to fill them.
- An overworld Map reveals the symbols of its world's overworld locations on the overworld progress screen, as a dungeon Map does for its dungeon. Collecting still reveals a location without it.
- Outside dungeons, the pause menu shows the overworld Map of the current world (bit 6 of `$7EF3CA`) in the Big Key's spot, since the heart pieces take the Compass spot. Dungeons show no Compass.
- Receipt messages name the overworld Map's world. Turning off **Other item message boxes** hides an overworld Map's message in its own world (bit 6 of `$7EF3CA`), as a dungeon Map's in its dungeon. Pickups use the vanilla Map graphics. On the progress screens and dungeon maps, all Maps show the hollow square.

### Saved data

- **Save RAM:** the overworld Maps use bits 1 (Light World) and 0 (Dark World) of the vanilla Map word `$7EF368`, which no dungeon row uses. Overworld location records store their world's bit as their reveal bit, and drawing reads the Map word for every list. The vanilla Compass word `$7EF364` is unused.
- **Settings:** no setting is added, so no settings migration is needed. Old resolved values keep 23 Rupees, so their pools are 9 items smaller than the locations left for them, and generation fills the difference with `Nothing`. Live documents inherit the new default, and a document that sets 20 Rupees explicitly keeps its count. Check this with the settings corpus and a temporary test of an old default document.
- **Seeds:** saved `compass` items with an integer value, which carry a dungeon, migrate to `twenty_rupees`; those with a string, the world Compasses of earlier development builds, migrate to `overworld_map`; and `map` items migrate to `dungeon_map`. See [seed-data.md](../reference/data-formats/seed-data.md#versioning-and-migration) and `data/seed_vocabulary.json`.

## Steps

Each step should leave the game playable.

1. **Exit by reload.** Done for the overworld (see above).
2. **Navigation.** Done outside dungeons: X in other interiors opens the overworld map, and the dungeon progress screen's cursor and A open a placeholder dungeon map page with the dungeon's name box, from which B returns. Opening the vanilla dungeon map from the progress screens was dropped: its graphics stage replaces the gameplay tilesets, OBJ characters, and sprite palettes.
3. **Dungeon map frame.** Done: the vanilla data is in [dungeon_map.md](../reference/vanilla/dungeon_map.md). X in a dungeon loads the overworld map unseen, as in other interiors, and opens the progress screens on the dungeon's map page, which shows its name box and floor list with instant floor switching.
4. **Dungeon map rooms.** Done: the 2× rooms with visited brightness per quadrant, switching with the floor.
5. **Item symbols.** Done: `data/dungeon_maps.json` is generated and read into the catalog, and the symbols are drawn as OBJ. Its positions remain to be tuned by hand.
6. **Overworld maps.** Done: items, the default item pool, the seed migration, generation, receipts, save bits, the pause menu, and the overworld progress screen's reveal.
7. **Key legend.** Done: below the map, each of the dungeon's HUD key slots with the short name of its door (`shortName` in z3-json-data), wrapping to two lines where needed, on BG3 (see [vram.md](../reference/engine/vram.md#progress-screens)). Ganon's Tower's `shortName`s were shortened to the mockup's to fit its 8 slots.
8. **Map markers.** Small Key locks in their key's color until unlocked, staircase arrows, and Link's position (done).
9. **Documentation.** Move the lasting design into the reference docs, add a CHANGELOG entry, and remove this plan.

