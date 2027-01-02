# Overworld editor

The overworld editor (`crates/editor`, binary `z3-overworld-editor`) edits the retiling project in [ALTTPRetiling](https://github.com/kjbranch/ALTTPRetiling). It is released separately from the randomizer; see the [release checklist](release-checklist.md#editor-releases). The `retiling_compiler` crate compiles the same project files into the randomizer's retiling catalog.

Build and run it from the repository with Bazel, adding `--config=release` before the target for an optimized build:

```sh
bazelisk run //crates/editor:z3-overworld-editor
```

It embeds the patch and preset catalogs and the [tile fingerprints](../../data/tile_fingerprints.json) for [launching the game](#launching).

## Project files

| Path | Contents |
| --- | --- |
| `Palettes/<name>.json` | A palette's ID, sixteen colors, and the 8x8 tiles it owns, with PNG exports of the colors and tiles alongside. |
| `Areas/<area>/<theme>.json` | One theme of an area: metadata and layers. |
| `Areas/<area>/Shared/cutscenes.json` | Shared [cutscene scripts](engine/cutscenes.md) for the area. The theme name `Shared` is reserved. |
| `Areas/<area>/<theme>/cutscenes.json` | Optional replacement for the entire shared script list. |
| `Areas/<area>/<theme>/<layer>.png` | PNG export of one layer. |
| `DynamicTiles/replacements.json` | Dynamic tile groups. |
| `conditions.json` | Edge variants, edge variant aliases, and edge slot aliases used by layer conditions. |

Tile placements refer to tiles by editor palette ID and tile index within that palette, not by hardware palette row. Flips use the editor's encoding.

The file types are defined once, in `retiling_compiler::source`: the editor loads and saves them, and the compiler reads them. The editor also shares the randomizer's code for reading vanilla data from the ROM (`patcher::import::Importer`) and for evaluating layer conditions (`retiling_catalog::condition`).

## Areas

An area theme file contains:

- `world`: `"light"`, `"dark"`, or `"special"`, the same in every theme of the area;
- `other_world_area`: the paired area in the other world;
- `vanilla_map_id`: the top-left vanilla map ID, absent for areas without a ROM map;
- background settings: `bg_color`, `bg_layering`, and camera follow and drift;
- `size`: `[width, height]` in 256-pixel screens; and
- `layers`.

### Layers

Layers are ordered from bottom to top. Each has a name that is unique within the area and safe to use as a filename, a `background` of `bg1` or `bg2`, a `condition` on edge variants, and sparse `screens`. Every area has at least one BG2 layer. An absent placement exposes the layer below. A present placement replaces the whole 8x8 cell; its color-zero pixels are transparent only when BG1 and BG2 are composited.

A layer may also list overworld `entrances`. Within an area, an entrance is identified by its `destination`: for a door or pit, the ROM entrance ID selecting its vanilla `EntranceData` record; for a trigger into a special overworld area or back out of one, the special-area ID (`$0180` Sacred Grove, `$0181` Under the Bridge, `$0182` Zora's Waterfall) entered or left. Its other fields are its `kind` (`door`, `pit`, `special` for a trigger into a special area, or `return` for a trigger in one leading back to the overworld), its trigger `tiles` in 16x16 tiles from the area's top-left, and for doors into rooms with an exit record, an `exit_offset`: Link's position on exit in pixels from the top-left corner of the tiles' bounding box. A door's `door` gives the door drawn opened when Link exits: `wooden`, `bombable`, `sanctuary`, or `castle`, or none; the opened graphics come from the theme's art through the dynamic tiles. A special or return trigger's `direction` (`up`, `down`, `left`, or `right`) is the direction Link walks during the transition; where Link appears in the special area is vanilla's. An entrance takes each field from the last selected layer that sets it, and a layer can remove one with `removed`. The import fills each Main layer with the vanilla entrances (`patcher::import::Importer::load_entrances`), with exact exit offsets and doors from the exit records and `EntranceData`, and the special and return triggers from `patcher::import::SPECIAL_TRANSITIONS`. A pit's tiles are not the hole but where the game looks it up: the fall first moves Link to 16 pixels above the top of the screen, so they lie about half a screen above the hole, and vanilla lists several when Link can fall with the camera in different rows ([pit entrances](engine/entrances.md#pit-entrances)).

```json
{ "destination": 1, "kind": "door", "tiles": [ [ 11, 15 ] ], "exit_offset": [ 8, -8 ] }
```

A layer may also list `secrets`: what is revealed by interacting with a tile, such as by cutting a bush, lifting a rock, or bombing a wall. Within an area, a secret is identified by its `tile`, in 16x16 tiles from the area's top-left; for one under a larger object, such as a 2x2 rock, it is the object's top-left tile. The last selected layer with an entry for the tile gives its `kind`: `green_rupee`, `hoarder`, `bee`, `random_pack`, `bomb`, `heart`, `hole`, `portal`, `stairs`, `bombable_entrance`, or `none` to remove the secret of a lower layer. A secret has no effect on a tile that cannot be interacted with, and does not include the pit or door it reveals, which are separate entrances. The game saves only one flag per area for opened stairs and one for a bombed entrance, so an area should have at most one of each. The import fills each Main layer with the vanilla secrets (`patcher::import::Importer::load_secrets`).

```json
"secrets": [ { "tile": [ 4, 15 ], "kind": "hole" }, { "tile": [ 8, 7 ], "kind": "none" } ]
```

A layer may also list `sprites`: enemies, characters, and items, including the invisible ones that wait for Link to dash into a tree or pull on one. Within an area, a sprite is identified by its `tile`, in 16x16 tiles from the area's top-left, so a tile holds at most one. The last selected layer with an entry for the tile gives its `kind`, one of the names of [`SpriteKind`](../../crates/catalogs/retiling/catalog/src/lib.rs), or `none` to remove the sprite of a lower layer.

If a layer has `sprites_after_agahnim`, that list replaces its `sprites` once Agahnim is defeated; an empty list means that the layer then has no entries. Otherwise its `sprites` apply throughout. The import fills each Main layer with the vanilla sprites (`patcher::import::Importer::load_sprites`), including `sprites_after_agahnim` only where vanilla's lists differ. It does not import vanilla's lists for the time before Zelda's rescue.

```json
"sprites": [ { "tile": [ 9, 51 ], "kind": "blue_guard" } ], "sprites_after_agahnim": []
```

Screens are cropped fragments of the layer:

```json
{
  "name": "Main",
  "background": "bg2",
  "screens": [
    {
      "position": [36, 6],
      "size": [3, 2],
      "palettes": [[null, 8, null], [8, null, null]],
      "tiles": [[null, 142, null], [158, null, null]],
      "flips": [[null, 0, null], [0, null, null]]
    }
  ]
}
```

`position` and `size` are `[x, y]` and `[width, height]` in 8x8 tiles. Loading accepts fragments of any size, but rejects fragments whose size does not match their grids, that extend outside the area, or that overlap another fragment in the same layer. An absent placement is `null` in all three grids. Saving divides the area into 32x32-tile regions, crops each to its occupied bounds, and omits empty regions, which keeps the output deterministic.

### Room maps

A layer in a light-world or dark-world area can have a `map` object with full `palettes`, `tiles`, and `flips` grids for the room's overworld map artwork, at vanilla's scale. The grid dimensions are twice the area `size`: 4x4 tiles for a small room and 8x8 for a large one. `map` is omitted when the layer has no map edits.

Selected room map edits compose into a single map background, regardless of the background of their owning layers. Layer conditions and order apply as for gameplay layers. An absent placement leaves the lower map layer unchanged; a present placement replaces the cell, and its transparent pixels show the backdrop, not the replaced placement.

### Clouds and reference maps

The areas `Light World Clouds` and `Dark World Clouds` hold the overworld map clouds. Each has only a `Base` theme, shared by all room themes in its world, with `size: [2, 2]`: a 64x64-tile canvas covering the whole 512x512 map. Their world is derived from their names, and Add Area creates them with that world.

The areas `Light World Map` and `Dark World Map` hold vanilla's assembled map tilemaps, including the outer border, imported from the ROM as reference artwork for copying into room maps.

## Editing

Visible layers resolve from bottom to top within BG1 and BG2 separately, and the two backgrounds are then composited per pixel according to the area's background layering. When an area loads, the bottom BG1 layer and the bottom BG2 layer are shown, the BG2 layer is selected, and other layers are hidden. Selecting a hidden layer shows it. Selection, visibility, and the drawer state are not saved and not undoable; layer edits and drawing are undoable.

Selections read only the selected layer and can include transparent cells, which erase the destination when pasted. The erase tool removes placements from the selected layer. In areas with a vanilla map ID, the bottom BG2 layer needs a placement in every cell, so there the erase tool is disabled and pasting leaves cells unchanged where the selection is transparent. Room maps are not restricted.

A dark and light gray checkerboard marks cells that the patcher would reject. These are placements whose palette or tile does not exist and, in the main canvas for areas with a vanilla map ID, cells without a placement in any visible BG2 layer. Empty cells are not marked while every BG2 layer is hidden, so that BG1 can be viewed alone. To show the background through BG2, place a tile whose pixels are all color zero.

Deleting a palette, or its last row of tiles, is refused while any room, room map, or dynamic tile uses a tile in it. The check reads every area in every theme, taking unsaved edits from the areas that are loaded.

The Layers drawer, between the main canvas and the right panel, manages the layer list, visibility, order, name, background, and condition. The secondary area uses a layer dropdown instead, and shows only the selected layer. The condition preview selects visible layers by evaluating their conditions against edge variants chosen for each edge slot.

For light-world and dark-world rooms other than the cloud areas, the Layers drawer also shows the room map canvas, with the same editing tools.

### Objects

The Objects dropdown selects one kind of object to show over the main area, along with its panel: none, entrances, secrets, or sprites. The choice is not saved or undoable.

#### Entrances

The Entrances view draws a labeled box over each trigger tile of the entrances that the visible layers define, yellow for doors, blue for pits, and purple for special and return triggers, and opens a panel describing the selected entrance: its destination, kind, door, exit offset, direction, and the layer giving its position. Clicking a box selects it, and dragging it records the moved tiles in the selected layer, adding an entry for the destination there if needed. The panel's button removes the selected layer's entry for the entrance. Entrance edits are undoable; the selection is not saved.

#### Secrets

The Secrets view draws a labeled box over the tile of each secret that the visible layers define, green for items and orange for holes, portals, stairs, and bombable entrances. Clicking any tile selects it, so the tile tools are unavailable on the main canvas in this view. The panel shows the selected tile's position, the layer defining its secret, and a dropdown that sets its kind in the selected layer. Dragging a secret moves it in the selected layer, replacing any secret at the destination. An entry that would only repeat what the visible layers below define is left out, so moving a lower layer's secret adds a `none` entry at its old tile, and moving it back removes both entries. A secret defined by a layer above the selected one cannot be dragged. The panel's button removes the selected layer's entry for the tile. Secret edits are undoable; the selection is not saved.

#### Sprites

The Sprites view works like the Secrets view, but only moves and removes sprites. Each box is labeled with the initials of the sprite's name, or the first three letters of a single word, and the panel gives the full name of the selected one. Red boxes can be dragged. Gray boxes are locked, as other data or scripts may depend on their positions (`is_sprite_locked` in `crates/editor/src/state.rs`): they cannot be moved, removed, or replaced by dropping another sprite on them. The panel's buttons remove the selected sprite, adding a `none` entry if a lower layer defines it, or remove the selected layer's entry for the tile.

If any layer of the area has `sprites_after_agahnim`, the panel chooses whether to show the sprites from before or after Agahnim's defeat, and edits change the selected layer's list for that time. If the selected layer has only `sprites`, its edits apply to both. In light-world areas, a checkbox gives the selected layer a `sprites_after_agahnim` list, starting as a copy of its `sprites`, or removes that list. Sprite edits are undoable, including this one.

### Launching

Pressing `L` over the main area patches the vanilla ROM and starts the emulator with Link at the hovered tile, both chosen in Settings. The vanilla ROM is also the one last chosen for import. The launch reads the project from disk, relying on auto-save, and compiles it with `retiling_compiler` and the tile fingerprints bundled into the editor. Unless conditions are previewed, it replaces the conditions of the area's layers so that the patcher selects the layers checked in the layer drawer, along with the layers that cutscenes draw and the event overlay layers. It then builds a preview seed (`crates/editor/src/preview_seed.rs`) from the area's theme and the condition preview's edge variants, which also choose the area's open borders, with a Piece of Heart at every item location other than the dungeon prizes, which stay vanilla, and patches it with the bundled patch and preset catalogs, quick boot, and the start location. The ROM is written to `preview.sfc` in the editor's cache directory, and the emulator is started with its path as the only argument. A special area takes the theme of the rooms leading into it and has no edge variants; leaving it returns Link to the trigger tile that leads in. Areas without a vanilla map ID cannot be launched. The build script updates the bundled catalogs from the same `catalog-build.toml` as the CLI, so building the editor requires the submodules.

### PNG export

Each layer exports a full-area RGBA PNG containing only that layer, with absent placements and color zero transparent. Saving exports the layers that changed; renaming or deleting a layer removes its old PNG. A full rebuild removes all PNGs and exports every layer.

### Map tile count

Project Settings has a `Count map tiles` action that estimates the overworld map's tile usage in each world, assuming Mode 7, where terrain and clouds share one tile pool and different flips are separate tiles. A tile's identity is its palette ID, tile index, and flip. It scans the room maps of all themes and layers, including unsaved edits, and the world's cloud area:

1. Tiles used by more than one room, or by the clouds, are general and count once.
2. The remaining tiles are room-specific. For each room, take the largest room-specific count among its themes.
3. The world's count is the general count plus the sum of the per-room counts.

The report also gives the number of distinct palettes used, out of eight. It is an estimate of authored usage, not of final VRAM usage, and is recalculated only on request.
