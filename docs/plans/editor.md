# Overworld editor in the workspace, with emulator launch

Move [Z3OverworldEditor](https://github.com/blkerby/Z3OverworldEditor) into this workspace as the `editor` crate so it can reuse the retiling compiler and patcher. Then add an editor action that patches a ROM showing the current area with the selected theme and layers and launches an emulator with Link at a chosen spot. The editor keeps its own version and release cycle, separate from the randomizer's.

## Step 1: Finish the move

The editor is imported under `crates/editor` with its history, builds and is checked with the rest of the workspace on Rust 1.100.1, and has its own release workflow. Remaining:

1. Sort `crates/editor/todo.txt` into `docs/plans/` or delete it.
2. Push the README pointing to the new location in the old repository, and archive it.

When the work is complete, move the lasting design into the docs and remove this plan.
