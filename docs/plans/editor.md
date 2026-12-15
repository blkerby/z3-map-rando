# Overworld editor in the workspace, with emulator launch

Move [Z3OverworldEditor](https://github.com/blkerby/Z3OverworldEditor) into this workspace as the `editor` crate so it can reuse the retiling compiler and patcher. Then add an editor action that patches a ROM showing the current area with the selected theme and edge variants and launches an emulator with Link at a chosen spot. The editor keeps its own version and release cycle, separate from the randomizer's.

## Step 1: Finish the move

The editor is imported under `crates/editor` with its history, builds and is checked with the rest of the workspace on Rust 1.100.1, and has its own release workflow. Remaining:

1. Sort `crates/editor/todo.txt` into `docs/plans/` or delete it.
2. Push the README pointing to the new location in the old repository, and archive it.

## Step 2: Special-area start locations

`PatchSettings` takes an optional start location in an ordinary overworld area (ID below `$80`) and a quick-boot flag for editor launches (see `crates/patcher/src/start_location.rs` and `patches/src/quick_boot.asm`). Special areas such as Zora's Domain load through a different module and are not yet supported as start locations.

## Step 3: Editor launch action

Add the emulator command and vanilla ROM path to the editor's global settings. Add an action on the area view that launches at the clicked position: it compiles the retiling catalog with `retiling_compiler`, using a bundled copy of `tile_fingerprints.json`, and reads the project from disk, since the editor auto-saves edits. It then builds the seed with `build_preview_seed` (`crates/editor/src/preview_seed.rs`) from the bundled patch and preset catalogs, the area's theme, and the condition preview's edge variants, patches the ROM with quick boot and the clicked start location, writes it to a cache directory, and starts the emulator with the ROM path. Report failures through the editor's existing error display. Remove `src/bin/export_rom.rs`, which this action replaces.

## Step 4: Hand-picked layers

Launches use the edge variants of the editor's condition preview. The editor can also show layers chosen by hand, independent of conditions. Supporting those in a launch would need a patcher override of layer selection; add it only if launching with edge variants proves insufficient.

## Step 5: Shared code

Replace the editor's code that duplicates the randomizer's: the layer condition evaluator (the editor's `condition.rs` and the patcher's `retiling/condition.rs`), vanilla import (the patcher's `import.rs` is based on the editor's), and the project file types (the editor's `persist.rs` and the compiler's source types).

When the work is complete, move the lasting design into the docs and remove this plan.
