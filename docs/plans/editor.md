# Overworld editor in the workspace, with emulator launch

Move [Z3OverworldEditor](https://github.com/blkerby/Z3OverworldEditor) into this workspace as the `editor` crate so it can reuse the retiling compiler and patcher. Then add an editor action that patches a ROM showing the current area with the selected theme and edge variants and launches an emulator with Link at a chosen spot. The editor keeps its own version and release cycle, separate from the randomizer's.

## Step 1: Finish the move

The editor is imported under `crates/editor` with its history, builds and is checked with the rest of the workspace on Rust 1.100.1, and has its own release workflow. Remaining:

1. Sort `crates/editor/todo.txt` into `docs/plans/` or delete it.
2. Push the README pointing to the new location in the old repository, and archive it.

## Step 2: Start location

Starting a new game at a chosen outdoor position is general randomizer support, so that a future option can start seeds at a random location. Skipping the menus is specific to editor launches.

1. Start location: the patcher accepts an optional start location: an area ID below `$80` and a pixel position from the area's top-left. It is a patch-time input for now. A randomizer option would choose the location during generation, record it in the seed data, and pass the same input to the patcher. When given a location, the patcher fills vanilla's unused underworld exit record 5 (room ID `$FFFF`) and sets an exported flag. `new_game.asm` then makes a new file's first load go outdoors through that record, as vanilla's Pyramid restart does through room `$0020`, with the world taken from the area ID. Later loads use the normal restart menu.
2. Camera: the patcher computes the record's scroll, tilemap address, camera triggers, and scroll offsets from the position and the area's place in the seed's layout. Derive the rule from vanilla's camera code, and check it temporarily by regenerating vanilla's exit records from their areas and Link positions. Test small and large areas, positions near each edge, and both worlds in Mesen, including scrolling to a neighbor.
3. Quick boot: an optional patch, applied only for editor launches, skips the title, file select, and name entry. It initializes save slot 1 through vanilla's `InitializeSaveFile`, so the starting state applies, ends the rain, and loads the file with `CopySaveToWRAM`.
4. Special areas such as Zora's Domain load through a different module and are left for later.

## Step 3: Preview seed

Build seed data for the vanilla layout, with the current area using the selected theme and its borders using the edge variants from the editor's condition preview. The patcher then selects layers from their conditions, as it does for a real seed. Find out what else the patcher requires from seed data and settings, and whether constructing the data directly is simpler than running the generator on the vanilla layout. Other areas keep their usual themes, so seams with neighbors are expected. The seed's settings use the All equipment preset, so the area can be explored freely.

The editor can also show layers chosen by hand, independent of conditions. Supporting those in a launch would need a patcher override of layer selection. Start with edge variants and add the override only if it proves necessary.

## Step 4: Editor launch action

Add the emulator command and vanilla ROM path to the editor's global settings. Add an action on the area view that launches at the clicked position: it compiles the retiling catalog with `retiling_compiler`, using a bundled copy of `tile_fingerprints.json`, and reads the project from disk, since the editor auto-saves edits. It then builds the preview seed, patches the ROM, writes it to a cache directory, and starts the emulator with the ROM path. Report failures through the editor's existing error display. Remove `src/bin/export_rom.rs`, which this action replaces.

## Step 5: Shared code

Replace the editor's code that duplicates the randomizer's: the layer condition evaluator (the editor's `condition.rs` and the patcher's `retiling/condition.rs`), vanilla import (the patcher's `import.rs` is based on the editor's), and the project file types (the editor's `persist.rs` and the compiler's source types).

When the work is complete, move the lasting design into the docs and remove this plan.
