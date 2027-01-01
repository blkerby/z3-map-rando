# Seed data

Status: draft, partially written. A seed record is everything stored for a generated seed. The [seed migration rules](#versioning-and-migration) apply to saved seeds from every build, including the dev site.

## Contents

The JSON record stores resolved values in `settings` and their provenance in `settings_document`, the cleaned settings document. `vanilla_map` is `true` for the vanilla overworld layout, which uses its own connections and edges, and is omitted otherwise. Generation results are stored per room in `rooms`, each identified by its `room_id`, with optional fields: `position` (the top-left map cell `[x, y]` of every overworld room), `theme` (the retiling theme ID of every overworld room, applying to both worlds; special areas take the theme of their parent room), and `items` (the `item_id` and `item` of each of the room's item locations). `borders` lists the open borders of a randomized layout, each by the `[x, y]` cell `position` on its west or north side, its `side` (`east` or `south`), and its edge `variant`; unlisted borders are closed. `progression` lists the item locations needed to reach the goal, as `{room_id, item_id}` objects grouped into steps in collection order, each needed item at the latest step it can be collected (see the [progression analysis](../generation/progression.md)); it is omitted when empty. The CLI writes plain JSON; the backend's object store transparently applies Zstd compression to stored objects.

A seed record contains at least:

- the release that generated it;
- the **pinned settings document** used for generation (see [settings.md](settings.md#live-and-pinned-settings));
- the **resolved values** generation actually used;
- the generation results (to be written).

The pinned settings document is the public form of the creator's settings document: it includes unsaved edits as tweaks and carries no user preset name or other user metadata. References to built-in presets are not private and are kept as the creator selected them.

## Settings

The resolved values are authoritative for what generation used. They retain the scope hierarchy with concrete values in place of preset references and sparse value entries. A behavior-preserving migration of these values supplies the seed baseline for customizable patch settings and racing rules, without needing current built-in preset resolution at patch time.

The pinned settings document records the preset selections and original tweaks behind those values. The preset definitions it references are not stored, so the seed does not record the defaults that its tweaks replaced. Settings that differ from today's presets without being in this document differ only because presets or settings changed after the seed was generated.

To display a seed, the backend serves it with its settings document and resolved values migrated to the current setting definitions, preserving behavior as closely as possible. The stored record is not rewritten.

The frontend displays the result with current Svelte components and [bundled display data](settings-data.md). The displayed values are the migrated resolved values. They are shown against the document's preset selections under the current built-in presets: the values differing from what those presets give now are shown as the creator's tweaks if the document contains them, and otherwise as differences from the current preset. The latter come from presets retuned and settings added since. Where migration supplied a scope's preset selection because the seed predates the scope, the served seed lists the scope in `added_scopes`, and the selection is shown as such a difference too. A creator's tweak that matches what the presets give now is not shown. New settings receive historical compatibility values from migration; renamed or removed options receive the closest current representation, with any limitation reported. No historical UI description or renderer is needed.

Newly generated seeds use this same inspection path, including seeds requested by an outdated frontend. The displayed values come from the backend's seed data, not from re-resolving the request against the frontend's bundled presets. Generation can also return notices explaining that older settings were upgraded.

The current patcher reads customizable gameplay values by their current keys. The same behavior-preserving migrations, including [vocabulary rules](settings.md#vocabulary-rules), therefore apply before its inputs are constructed. The stored seed is never rewritten. Importing its settings document for future generation additionally performs the separate live-settings update to current built-in presets/defaults; historical viewing and patching omit that update.

## Reading seed records

Seed records, including their pinned settings documents, are read strictly. Malformed input and identifiers that are neither current nor retired are errors, reported clearly and left unmodified in storage. A seed record that cannot be read is a bug to fix rather than something to approximate.

Recognized historical value conversions may report an unavoidable approximation; unknown input must not be silently replaced by today's preferred defaults.

## Versioning and migration

Only current code runs on the site and in the browser: saved seeds are read, displayed, replayed, and patched by the current code and catalogs, never by the release that generated them. Backward compatibility comes from migrating saved data to the current representation.

Seed records are migrated by shape (see [common principles](README.md#common-principles)); `metadata.generator_version` and the settings document's `randomizer_version` record the randomizer version that wrote them. Compatible extensions, such as optional fields whose absence keeps the old meaning, need no migration.

`SeedData::read` applies the [settings migrations](settings.md#versioning-and-migration) to the record's resolved values and pinned settings document before deserializing it, so the generator, spoiler, and patcher see the current settings representation. In particular, a setting introduced after the seed was saved receives its historical value, reproducing the behavior the seed was generated with. For a seed whose item pool predates the count of Nothing, it also counts the locations that the pool left empty as Nothing, so that the settings can be reused to generate a new seed. The stored record is not rewritten.

Identifiers saved in generation results, including room and item IDs, Small Key door IDs, and border variant names, are permanent. Seeds are interpreted against current catalogs: the patcher selects border graphics from the current retiling catalog by variant name, and the [spoiler](../generation/spoiler.md) builds overworld connections from the current logic catalog's edge variants. A border variant must also stay allowed on every room edge slot that allowed it, since a saved border needs it on both rooms it joins. Such an identifier may therefore be removed or renamed, or a variant dropped from a slot, only together with a migration that maps it to a current equivalent preserving connectivity and gameplay meaning. Border variant renames are listed in one ordered table, `RENAMED_EDGE_VARIANTS` in [`seed_data::seed_migration`](../../../crates/seed_data/src/seed_migration.rs), oldest first, which `SeedData::read` applies to each saved border; the table is the only record of retired variant names, and a retired name is never reused. Retired saved items are replaced by `migrate_items` in the same module, which `SeedData::read` applies to the room placements before deserializing, matching each by the shape of its saved value: a dungeon Compass, saved as `{"compass": <room ID>}`, becomes `twenty_rupees`. In a seed whose settings lack `starting_state` › `maps`, placed Maps revealed items as Compasses do now, so they become Compasses and the seed starts with every Map: a dungeon Map, saved as `{"map": <room ID>}` or `{"dungeon_map": <room ID>}`, becomes a `dungeon_compass`, and an overworld Map, saved as `{"compass": <world>}` or `{"overworld_map": <world>}`, becomes an `overworld_compass`. The form of migrations for other identifiers is not yet designed. These identifiers and their names, the variants each edge slot allows, theme IDs, and item names are committed in [`data/seed_vocabulary.json`](../../../data/seed_vocabulary.json), and the [`seed_vocabulary`](../../../crates/seed_data/tests/seed_vocabulary.rs) test checks it against the current catalogs; the test describes the rules for updating it.

## Seed corpus

The [seed corpus](../../../data/seed_corpus/) stores complete saved seeds under `seed_data` in a JSON wrapper. Name each fixture `<generator_version>-<seed_name>.json` using the values from the saved metadata. Add representative seeds when a release changes generation settings or substantially changes the structure of other saved seed data. Keep the saved records intact and set the wrapper's required `check_reachable` boolean to `true` for each new fixture. A small corpus can cover both map layouts, shuffled and fixed keys, empty placements, and different starting equipment and skill settings.

The [corpus test](../../../crates/patcher/tests/seed_corpus.rs) reads each seed through `SeedData::read`, validates its migrated resolved settings, replays the spoiler with those settings, and prepares the seed-specific retiling catalog used for browser patching. These checks use the current catalogs and require no vanilla ROM.

The ignored `generate_and_replay_seed_corpus` [test](../../../crates/generator/tests/generation.rs) generates a new seed with each corpus seed's migrated settings, to check that they can be reused. Run it with `bazelisk test --test_arg=--ignored //crates/generator:generation`. It is run as part of the [release checklist](../release-checklist.md).

With `check_reachable` enabled, the test reports every item location in the current logic catalog that replay cannot reach. If review confirms that a logic change legitimately makes a historical placement unreachable, set the fixture's flag to `false`. Replay and retiling preparation must still succeed.

Before each release, the ROM-backed test patches each saved seed eight times. It samples customization options independently using one fixed-seed random number generator across fixtures in filename order. The first two samples use quick boot with an ordinary overworld start and a Sacred Grove start, respectively. The other six use the normal game start. Patch errors report the fixture, sample number, and patch settings. See the [release checklist](../release-checklist.md).

## To be written

- Generation results needed for viewing and patching.
- Spoiler log.
- Captured racing ruleset (see the [racing rulesets plan](../../plans/racing-rulesets.md)).
- Seed IDs and URL scheme.
