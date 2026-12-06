# Pending work

## Planned

- Give Sacred Grove and Under the Bridge separate themes and asset records within [area `$80`](splitting_area_80.md).
- Investigate why traversal reachability depends on collection order: with the same inventory, collecting an item in a later closure can lose locations that an earlier collection reaches, and a single closure over all items can differ from step-by-step closures. Seen during progression analysis with Heart Containers, Pieces of Heart, and the Cape; in some cases the lost location is Blind's boss drop in Thieves' Town, whose fight involves the Blind follower, the reveal flag, and damage. Determine whether the local-state reducer discards states needed later or incremental scheduling misses a re-evaluation, and fix it where practical. This also affects generation and the spoiler replay. [Traversal](../docs/generation/traversal.md#local-states)

## Deferred

- When the first released identifier is retired, define its retired vocabulary entry and migration to a current equivalent. For a retired settings document key, verify that migration runs before recovery and that strict processing accepts the migrated document. [Seed vocabulary](../crates/catalog_builder/tests/seed_vocabulary.rs)
- Extend [settings migrations](../docs/data-formats/settings.md#versioning-and-migration) to customization documents and record built-in customization preset IDs so that renaming or retiring one requires a migration.
- Design schemas for saved seed records and evaluate which API wrappers need one.
- Evaluate running browser patching in a background worker.
- Distinguish refill sources that can be reused during a route from those that reset only between routes. Preserve valid cached traversal states when adding route refills and revisit how capacity-dependent refills are represented. [Traversal](../docs/generation/traversal.md#magic-ammunition-and-bottles)
- Tune placement balance and progression pacing, model the alternative save-and-quit destinations in generation logic, evaluate smaller traversal graphs for the Small Key pass, and measure incremental traversal performance.
- If NMI measurements show that ordinary scrolling transitions spend too long uploading the full 512-byte palette, implement row uploads with `$15=$80`. Track changed background rows in an 8-bit mask and mirror each changed row from `$7EC300` to `$7EC500`. NMI should upload the marked rows and clear the mask. A pending full upload, including `$81`, takes precedence and clears the mask. Keep this independent of `$17=$03`. [Overworld asset loading](../docs/engine/overworld_assets.md)
- Add an item filter to the spoiler list, support route starts from other spawn points by tracking their unlocking discoveries, and give health, magic, and arrows dedicated route-state icons. [Spoiler](../docs/generation/spoiler.md)
- Define [racing rulesets](racing-rulesets.md) for patch-time settings.
- Before public deployment, serve content-hashed frontend assets through a [CDN](cdn.md).
- When generated dungeons need new layouts or a larger character set, implement [compiled rooms and dungeon tilemap streaming](dungeon.md).
- Write the remaining equipment receipts and review the reachable signs, pond messages and fortune-teller dialogue that still use the Japanese text. [English message script](../docs/engine/message_codes.md)
