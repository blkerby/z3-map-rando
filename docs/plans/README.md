# Pending work

## Planned

- [Migrate catalog generation and application builds to Bazel](bazel.md), keeping Rust dependencies in Cargo manifests.
- Move the overworld editor into the workspace and add a launch-in-emulator action. [Editor](editor.md)
- Add a Tools menu to the editor toolbar holding the Conditions and Dynamic tiles toggles, with checkmarks on open panels. [Editor](../reference/editor.md)
- Store overworld entrances in layers so the editor can show and move them, deriving exits and door graphics from their tiles. [Entrances](entrances.md)
- Give Sacred Grove and Under the Bridge separate themes and asset records within [area `$80`](splitting_area_80.md).
- Replace the dungeon map with a double-size map showing item locations, reachable from the dungeon progress screen. [Dungeon maps](dungeon_maps.md)

## Deferred

- Investigate [overworld sprite conflicts](overworld_sprite_palettes.md) during scrolling transitions, including hiding only conflicting outgoing sprites and sharing palettes with a fixed 4bpp remap.
- When the first released identifier is retired, define its retired vocabulary entry and migration to a current equivalent. For a retired settings document key, verify that migration runs before recovery and that strict processing accepts the migrated document. [Seed vocabulary](../../crates/catalog_builder/tests/seed_vocabulary.rs)
- Extend [settings migrations](../reference/data-formats/settings.md#versioning-and-migration) to customization documents and record built-in customization preset IDs so that renaming or retiring one requires a migration.
- Design schemas for saved seed records and evaluate which API wrappers need one.
- Evaluate running browser patching in a background worker.
- Distinguish refill sources of ammunition and partial health or magic that can be reused during a route from those that reset only between routes. Preserve valid cached traversal states when adding route refills and revisit how capacity-dependent refills are represented. [Traversal](../reference/generation/traversal.md#magic-ammunition-and-bottles)
- Tune placement balance and progression pacing, model the alternative save-and-quit destinations in generation logic, evaluate smaller traversal graphs for the Small Key pass, and measure incremental traversal performance.
- If NMI measurements show that ordinary scrolling transitions spend too long uploading the full 512-byte palette, implement row uploads with `$15=$80`. Track changed background rows in an 8-bit mask and mirror each changed row from `$7EC300` to `$7EC500`. NMI should upload the marked rows and clear the mask. A pending full upload, including `$81`, takes precedence and clears the mask. Keep this independent of `$17=$03`. [Overworld asset loading](../reference/engine/overworld_assets.md)
- Add an item filter to the spoiler list, support route starts from other spawn points by tracking their unlocking discoveries, and give health, magic, and arrows dedicated route-state icons. [Spoiler](../reference/generation/spoiler.md)
- Define [racing rulesets](racing-rulesets.md) for patch-time settings.
- When generated dungeons need new layouts or a larger character set, implement [compiled rooms and dungeon tilemap streaming](dungeon.md).
- Write the remaining equipment receipts and review the reachable signs, pond messages and fortune-teller dialogue that still use the Japanese text. [English message script](../reference/engine/message_codes.md)
