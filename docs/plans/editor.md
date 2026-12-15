# Overworld editor in the workspace, with emulator launch

Move [Z3OverworldEditor](https://github.com/blkerby/Z3OverworldEditor) into this workspace as the `editor` crate so it can reuse the retiling compiler and patcher. Then add an editor action that patches a ROM showing the current area with the selected theme and edge variants and launches an emulator with Link at a chosen spot. The editor keeps its own version and release cycle, separate from the randomizer's.

## Step 1: Move the editor

1. Import the editor's history under `crates/editor` with `git subtree add`. Drop its `AGENTS.md`, `ci/`, `.github/`, and `rust-toolchain.toml`. Sort `notes.txt`, `todo.txt`, and `plans/` into the docs organization: implemented designs go to `docs/reference/`, pending work to `docs/plans/`, and obsolete notes are deleted. The editor's CC0 `LICENSE` is dropped, and the editor adopts the repository's MIT license.
2. Rename the package to `editor` with a binary named `z3-overworld-editor`, and migrate it to edition 2024. Let the shared `Cargo.lock` unify dependency versions, keeping the `png` and `flate2` pins only if they are still needed.
3. Upgrade the toolchain to Rust 1.100.1 in `ci.yml`, `release.yml`, and the `Dockerfile`, and fix any new formatting or Clippy findings across the workspace.
4. Include the editor in the CI formatting, Clippy, and test jobs, installing any system libraries that iced and rfd need on Linux. The Docker build already selects its packages, so it does not build the editor.
5. Add an `editor-release.yml` workflow triggered by `editor-v*` tags. These do not match the randomizer's `v*` trigger. Build on the same three-platform matrix as the CLI release, since the editor will bundle the patch catalog and needs the same Asar build. Take the version from the editor's Cargo package version, and name archives `z3-overworld-editor-<version>-<platform>`. Release notes are written when publishing.
6. Update links and descriptions that point to the old repository: `README.md`, `docs/overview/architecture.md`, the frontend About page, `AGENTS.md`, and the comment in `crates/patcher/src/import.rs`. Add a pointer to the new location in the old repository's README and archive it.

The editor's behavior is unchanged in this step.

## Step 2: Retiling compiler crate

Move the ALTTPRetiling compiler from `catalog_builder` into its own crate, used by both the catalog builder and the editor, so the editor does not depend on the generator and logic crates. The editor bundles `tile_fingerprints.json`. The editor auto-saves edits, so the compiler reads the project from disk.

## Step 3: Start at a chosen position

The patcher currently has no way to choose where the game starts. Add an optional patch, applied only for editor launches, that boots directly into the overworld at a given area, world, and pixel position, skipping the title and file select. The patcher writes the location through exported symbols. Choose the save state the game starts with, such as post-rain progress and a basic item set, so that the area behaves as it does in a typical seed.

## Step 4: Preview seed

Build seed data for the vanilla layout, with the current area using the selected theme and its borders using the edge variants from the editor's condition preview. The patcher then selects layers from their conditions, as it does for a real seed. Find out what else the patcher requires from seed data and settings, and whether constructing the data directly is simpler than running the generator on the vanilla layout. Other areas keep their usual themes, so seams with neighbors are expected.

The editor can also show layers chosen by hand, independent of conditions. Supporting those in a launch would need a patcher override of layer selection. Start with edge variants and add the override only if it proves necessary.

## Step 5: Editor launch action

Add the emulator command and vanilla ROM path to the editor's global settings. Add an action on the area view that launches at the clicked position: it compiles the retiling catalog, builds the preview seed, patches the ROM, writes it to a cache directory, and starts the emulator with the ROM path. Report failures through the editor's existing error display. Remove `src/bin/export_rom.rs`, which this action replaces.

## Step 6: Shared code

Replace the editor's code that duplicates the randomizer's: the layer condition evaluator (the editor's `condition.rs` and the patcher's `retiling/condition.rs`), vanilla import (the patcher's `import.rs` is based on the editor's), and the project file types (the editor's `persist.rs` and the compiler's source types).

When the work is complete, move the lasting design into the docs and remove this plan.
