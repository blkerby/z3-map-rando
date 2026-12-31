# Settings

Status: draft. A settings document organizes values and preset selections hierarchically by scope. Drafts, saved user presets, files, generation requests, and generated seeds use this format.

The [migration rules](#versioning-and-migration) apply to persisted settings, presets, and saved seeds written by any build, including dev-site builds.

## Live and pinned settings

Every settings document uses the same format but is used in one of two modes:

- A **live settings document** is migrated to the current setting definitions while preserving the meaning of its entries. A separate live-settings update then adopts current built-in presets and defaults for untweaked values. Drafts, saved user presets, files, and generation requests are live settings documents.
- A **pinned settings document** is stored with a seed record next to the resolved values generation used (see [seed-data.md](seed-data.md)). It preserves the creator's preset selections and original tweaks; the referenced preset definitions are not stored. The resolved values are authoritative: the pinned document is migrated to the current setting definitions but never re-resolved to reproduce them.

Resolving settings produces their **resolved values**: complete concrete values organized by the same scopes, without preset references. A **tweak** assigns a value differing from the selected presets' baseline. Internal UI stores and Rust types can use another representation where useful; they do not determine the persisted JSON shape.

## Format

A settings document has these fields. Field names are provisional:

| Field | Contents |
| --- | --- |
| `randomizer_version` | The randomizer version that wrote the document (see [versioning](#versioning-and-migration)) |
| `preset` | The built-in root preset supplying the baseline |
| setting keys | Root-scope values |
| scope IDs | Nested objects containing the settings for those scopes |

The document itself represents root scope. A child scope such as `dungeon_items`, `skill`, `item_pool`, `starting_state`, `fortune_teller`, `endgame`, or `item_progression` is a nested object; it can select its own built-in `preset` and contain values, family objects, and further child scopes. A value is a JSON scalar (boolean, number, or string) or an array of option tokens at its setting's [path](#identifiers); any object is a scope or family, never a value. An array is a single value: a tweak replaces the whole array. Documents are sparse: only tweaks are present. Shared setting definitions identify each setting's scope and therefore its location in the document. UI section names do not determine that path.

There is one preset selection per scope object. Its ID is local to that scope: root `preset: "default"` selects the root default, while `preset: "hard"` inside `skill` selects the skill preset. The selected preset supplies a baseline, child scope objects customize their respective parts, and explicit values override the applicable baseline. JSON property order has no effect. A selected child preset replaces the values throughout that child scope, so values from a previously inherited preset cannot linger. A child object without a preset selection retains its inherited baseline and applies only its explicit changes.

User-defined presets remain root-only and based directly on a built-in root preset. A nested `skill` object is part of the root settings document, not a separately saved user preset. Built-in preset definitions use the same scoped settings objects. The name `preset`, the root's `randomizer_version`, and child scope IDs cannot also identify a setting at the same object level.

## Example settings

```json
{
  "preset": "default",
  "skill": {
    "preset": "hard",
    "tech": {
      "5": false
    }
  },
  "starting_state": {
    "equipment": { "fire_rod": true },
    "resources": { "heart_capacity": 2 }
  },
  "map_layout": "vanilla"
}
```

This starts with the default root preset, applies Hard skill assumptions, then selects vanilla map layout disables bomb boosts, and starts with the Fire Rod and two hearts. The default item pool deducts the starting Fire Rod from placement. The preset definitions come from the built-in presets, not this settings object, so the untouched values of live settings follow current built-ins. Documents carry no informational names; displays take names from the shared data.

## Identifiers

A setting is identified by its path: the object keys leading to it, in the shape of the resolved [default preset](../../../data/presets/generation/root/default.json) and its selected child presets, including the [default item pool](../../../data/presets/generation/item_pool/default.json), such as `map_layout` or `skill` › `tech` › `5`. Paths follow semantic scopes, never the UI layout. Keys are lowercase `snake_case`; where a Rust field or enum corresponds to a setting or option token, its Serde name follows the key, not the reverse. Option tokens are scoped to their setting, and built-in preset IDs to their scope.

Settings generated from data are members of a family object, keyed by stable IDs written as decimal strings where numeric:

| Family | Path | Member identity |
| --- | --- | --- |
| Technique | `skill` › `tech` › `<tech_id>` | Upstream tech ID |
| Proficiency | `skill` › `proficiencies` › `<tech_id>` | Upstream tech ID |
| Notable | `skill` › `notables` › `<room>` › `<notable_id>` | Upstream room ID and room-scoped notable ID |
| Item count | `item_pool` › `items` › `<item>` | Item token from [`data/items.json`](../../../data/items.json) |
| Item weight | `item_progression` › `weights` › `<item>` | Item token from [`data/items.json`](../../../data/items.json), or `nothing` |

`starting_state` contains `equipment`, `maps`, and `resources` objects. Equipment uses booleans for unique items and named tiers for progressive items and the Ocarina. Maps contain the booleans `dungeon_maps`, `dungeon_compasses`, `overworld_maps`, and `overworld_compasses`. Resources contain whole-heart capacity, bomb/arrow capacities, starting bomb/arrow ammunition, rupees, and the contents of each of the four bottle slots `bottle_1`–`bottle_4` (`none`, `empty`, `red_potion`, `green_potion`, `blue_potion`, `fairy`, `bee`, or `gold_bee`). `item_pool` contains `items` pickup counts, `deduct_starting_items` (equipment only), `scale_consumables` (adjust consumables to fit the available locations), and `bomb_upgrade_size`/`arrow_upgrade_size` (1–99 each). `fortune_teller` contains `hint_item_name`, `hint_location` (`none`, `region`, or `location`), `mark_map`, and `base_price` (0–333), applied by the patcher ([fortune tellers](../gameplay.md#fortune-tellers)). `endgame` contains `ganons_tower_crystals`, `ganon_crystals`, and `super_bomb_crystals` (0–7 each), the crystals needed for each, and `fast_ganon`, whether the Pyramid hole starts open ([endgame](../gameplay.md#endgame)). `item_progression` contains `first_step_items`, an array of different item pool tokens other than `nothing`, one copy of each of which is placed in the [first placement wave](../generation/placement.md#main-placement); `weights`, the positive probability weight (at most 100) of each ordinary pool item and Nothing in [placement waves](../generation/placement.md); and the booleans `delay_progression` and `drop_unneeded_items`, which [adjust the placement](../generation/placement.md#adjustment). Resolved values retain these authored choices; generation derives the remaining pickup pool.

Identifiers are permanent: a key, option token, or built-in preset ID keeps one meaning while current and is never reused after removal, including identifiers that only appeared on the dev site. A retired identifier found in any document can therefore only carry its old meaning (see [vocabulary rules](#vocabulary-rules)).

Technique, notable, and room identities come from [z3-json-data](https://github.com/vg-json-data/z3-json-data), which the randomizer relies on to keep them stable and never reuse them. When upstream changes one anyway, the randomizer retires the old identifier with a vocabulary rule like any other.

## Versioning and migration

Every settings document records in `randomizer_version` the [project version](../project-version.md) that wrote it, whose settings representation it follows. Every writer sets it: the frontend when it saves, exports, or submits a document, and the backend and CLI when they process one. Documents written before the field was introduced lack it. Migration does not consult it (see [common principles](README.md#common-principles)); it is recorded so that a version-based migration remains possible if a change ever cannot be recognized by its shape.

[`seed_data::settings_migration`](../../../crates/seed_data/src/settings_migration.rs) keeps two ordered lists, `GENERATION_MIGRATIONS` and `CUSTOMIZATION_MIGRATIONS`, both oldest first. Append new entries and preserve earlier entries and their historical values. Apply the list for the input’s kind of settings in order, wherever each migration’s shape is found. A migration that retires an identifier never overwrites a current value already present, so migrations are harmless on input that is already current and need no version to decide whether they apply. Migrations act at two levels:

- **Settings documents** are migrated while still sparse. Live documents then go through preset resolution and validation. The seed reader migrates a pinned document alongside the seed’s authoritative resolved values and skips preset resolution.
- **Resolved values** saved in a seed record are migrated when the seed is read (see [seed-data.md](seed-data.md#versioning-and-migration)). The CLI and browser patcher use `CustomizationSettings::read` to migrate resolved customization JSON before deserialization. Customization settings are separate from the seed record.

For a new generation or customization setting, append `Added(path, historical_value)` to the corresponding list unless it is a tech or notable toggle that defaults to disabled in old seeds. Choose the value that reproduces the behavior of older files, which may differ from the current default. Resolved values lacking the setting receive that value. Settings documents need nothing for an added setting: a live document inherits the current baseline, and a seed's pinned document is explained by its resolved values. For example, resolved v1.0 customization files receive `true` for both `other_item_messages` and `crystal_cutscenes`, while live customization documents that omit them inherit the selected preset. For an option rename, append a `RenamedOption(path, old, new)` entry for each retired token. It replaces an explicit value at that path in both settings documents and resolved values. For example, a saved seed missing `/keys` first receives its historical value `simple` from `Added`, then the rename translates it to `fixed`, and later migrations move it to `/key_placement`. A live preset that omits the setting continues to inherit its selection.

For an added setting whose historical value is that of an existing setting that remains in use, append `AddedFrom(added_path, existing_path)`. Resolved values lacking the added setting copy the existing one. For example, splitting `canSuperbunnyTreePull` (tech 22) from tech 13 gives an old seed the same value for both. As with `Added`, settings documents are left alone: a current document may tweak the existing setting and omit the added one because it matches its baseline, so it cannot be told apart from an older document.

The generator treats missing tech and notable toggles in resolved settings as disabled. After applying explicit migrations, the saved-seed API fills in missing toggles for current techs and notables with `false` so the seed page can display and reuse those values.

A child scope added after seeds were first saved has an **added scope** migration naming the built-in preset of that scope closest to the values the scope's added migrations give. Resolved values lacking the scope receive an empty object for those settings to fill, and the seed's pinned settings document selects that preset, so the seed view shows tweaks only where the historical values differ from the preset. Live documents need nothing and inherit the current baseline.

For a setting key rename within the same object, append a `RenamedSetting(old_path, new_key)` entry. It moves the stored value in both settings documents and resolved values. If both keys exist, the current key takes precedence.

For an added setting whose historical value depends on another choice, append `DerivedChoice(existing_path, added_path, tokens)`, followed by a `RenamedSetting` that retires the existing key. It applies to both settings documents and resolved values, and leaves an added setting that is already present. Retiring the key is what identifies an older document: a current document omits an added setting that matches its baseline, so it would otherwise look like an older one. For example, `/map_placement` derives from the retired `/keys`, which controlled both keys and Maps, before `/keys` becomes `/key_placement`.

The [Dungeon items scope](../generation/keys.md#placement) splits `key_placement` across Small Keys and Big Keys and `map_placement` across Maps and Compasses. Legacy Subdungeon placement becomes Dungeon with the Friendly key restriction. Explicit Dungeon, World and Anywhere placements use Unconstrained to preserve their original rules. Legacy Fixed placement maps to Dungeon for Small Keys and Big Keys with the Friendly restriction. Saved seeds keep their original key locations, while new games always shuffle chest keys, torch keys and the freestanding key in Tower of Hera. Seeds that predate the scope use `friendly` as the preset baseline and retain their migrated placement rules. The old `randomize_loose_keys` toggle maps to `dungeon_items.key_drops`, with `false` becoming `fixed` and `true` becoming `shuffled`. Saved seeds retain their recorded door pairings. Generating a new seed with Fixed key drops uses the curated pairings even when the original seed randomized those pairings.

For a change of scope, append `MovedSetting(old_path, new_path)` after adding any new scope. Both live documents and resolved values move an existing entry to the new path, creating missing destination objects as needed. An existing destination value wins, and a child preset selection is preserved. Sparse documents with no old entry inherit the selected baseline. For a boolean that becomes a choice, `BooleanToChoice(path, disabled, enabled)` converts only boolean values. For example, the old root `quickswap` setting maps `false` to `off` and `true` to `classic` before moving to `/item_selection/quickswap`. Moving a control between UI sections without changing its scope does not require a settings migration.

### Vocabulary rules

Vocabulary changes are migrated without versioning, by a rule attached to each retired identifier. Since identifiers are never reused, a rule can run whenever its identifier is found, in live documents, pinned documents, and seeds' resolved values. The current implementation supports setting key and option token renames. The following rules guide implementation when another kind of vocabulary change is needed:

- **Renamed:** the identifier is replaced by another, keeping the value.
- **Value map:** old values map to new ones, optionally under a new path, e.g. a toggle becoming a choice: `{ "false": "off", "true": "full" }`.
- **Converted:** a small function replaces the entry with current ones, for splits, merges, and changes of meaning.
- **Dropped:** the setting has no equivalent; lenient readers report it as removed rather than unreadable.
- **Preset replaced:** a renamed or retired built-in preset ID is replaced by its new ID or closest alternative in each scope's `preset` selection. For a seed this changes only the baseline its tweaks are shown against, since its resolved values are authoritative. For a live document, replacing a retired preset changes the values it inherits, so the player is notified; a rename is silent.

Rules are migrations, applied once each in list order. A setting's value kind may change in place only when old values are distinguishable from new ones by JSON type (such as a toggle becoming a choice), with a value-map rule for the old type; any other change of meaning, such as rescaling a count, needs a new key. Adding an option token needs no rule.

The [seed vocabulary](../../../data/seed_vocabulary.json) records the original generation paths under `generation_settings` and the v1.0 customization paths under `customization_settings`. Keep both lists fixed. Record string option tokens by setting path under `generation_options` or `customization_options`, including retired tokens alongside their replacements. A renamed or moved setting keeps the entry for its old path and has another for its current one. Paths are JSON Pointers into resolved settings, such as `/starting_state/equipment/sword`. The `presets` map records built-in generation preset IDs by scope.

The [vocabulary test](../../../crates/catalog_builder/tests/seed_vocabulary.rs) compares each schema’s paths with the recorded paths after applying setting additions and renames, and checks that every recorded option token migrates to a current schema value. Retiring a persisted path, token, or preset ID requires a migration. A separate test round-trips current generation option tokens through the Rust settings type.

The [generation corpus](../../../data/generation_settings_corpus/) and [customization corpus](../../../data/customization_settings_corpus/) hold historical resolved values as plain JSON. Keep historical fixtures intact. To add one, save the resolved values from the source revision with all child presets expanded and identify the revision and preset in the filename. Run `cargo test -p catalog_builder --test seed_vocabulary --test seed_corpus` with current catalogs.

Keep permanent tests focused on guarantees shared across migrations. Both corpus tests migrate every fixture, check that a second pass leaves it unchanged, strictly validate the result, and deserialize it into the current Rust type. Use temporary tests during development for individual migration rules, then remove them before finishing. For example, check an addition’s exact historical value and inheritance when omitted from a live document, or verify an option rename’s exact replacement in both sparse and resolved inputs.

### Behavior-preserving migration

Structural migrations and [vocabulary rules](#vocabulary-rules) bring persisted settings documents and values into the current settings representation while preserving their behavior as closely as possible. They do not adopt new built-in defaults as a side effect. Migration always precedes validation against current definitions: sanitizing first would discard obsolete identifiers and values before they could be translated.

Preserve the distinction between inherited values and explicit tweaks. Do not resolve a live settings document into a historical value map and turn all those values into tweaks. Apply compatibility values for newly introduced settings to the seed's resolved values.

Pinned settings documents and seeds' resolved values receive the same structural and semantic migration, so the backend returns seeds in the current settings representation. A retired preset ID in a pinned document is replaced by its closest alternative; this changes only the baseline the seed's tweaks are shown against, never its resolved values.

The original pinned settings document and resolved values remain unchanged in storage; migration produces an upgraded copy. Migrations that cannot preserve meaning exactly report the translation or limitation. Pinned input remains subject to [strict reading](seed-data.md#reading-seed-records), rather than the live editor's lenient fallback.

### Bringing live settings up to date

A live settings document is processed in this order:

1. Apply the [migrations](#versioning-and-migration), including vocabulary rules.
2. Apply the separate live-settings update: resolve preset applications against current built-ins, allowing inherited values and newly introduced settings to follow their current defaults.
3. Validate the complete resolved candidate against the JSON schemas and semantic rules, with optional [recovery](#lenient-loading) for what remains unreadable. Strict consumers reject invalid input.
4. Resolve and normalize tweaks against the current selected baseline (see below).

The update in step 2 preserves explicit tweaks; it does not replace their values with new defaults. Changes of value kind and identifiers have already been handled by migration.

A pinned settings document omits the live-settings update and is not resolved: its seed's migrated resolved values are authoritative. For display, the seed view shows those values against the document's preset selections under current built-ins, recomputing the tweaks as the values that differ from that baseline (see [seed-data.md](seed-data.md#settings)). The original tweaks stay in the stored document.

### Normalization

A tweak equal to its selected baseline is redundant and is removed. For live settings, compare after adopting current built-in presets/defaults. Pinned settings documents are not normalized. The browser stores the normalized document in place of the original, as described below.

This does not replay every intermediate release's defaults. Enforcing a rule that a tweak disappears if it matched any intervening baseline would require additional historical baseline facts or explicit change rules. Whether that stronger normalization guarantee is worth retaining is an open question, rather than a dependency on storing complete historical shared-data exports.

## Lenient loading

Recovery allows a live settings document to be loaded without discarding it when some submitted entries cannot be interpreted. This can happen when a vocabulary rule is missing or when the settings document comes from a newer deployment, such as a preset exported from the dev site and imported on the release site. Loading a live settings document is therefore lenient:

- **Whole-number proficiency levels are clamped.** Only levels with a ranked difficulty are selectable. Recovery uses the highest selectable level at or below the requested value, or the lowest selectable level if the request is below the minimum. The corrected value remains a tweak when it differs from the selected preset.
- **Other unreadable entries revert to their baseline.** An entry with an unknown key, an invalid option token (including one in an array, which reverts as a whole), an out-of-range value for another setting, or a reference to an unknown built-in preset is dropped. The affected setting takes the value given by the settings document's presets, not the raw setting default. An unknown preset reference falls back to its scope's default preset, or to the default root preset.
- **Recovery always yields a loadable document.** If dropping and restoring individual entries does not make a document readable, the changes in each affected child scope are dropped, keeping its preset selection, and then all changes, keeping the root preset; each step is reported. A document that still cannot be processed, or stored text that is not valid JSON, indicates a bug: the editor names it and lets the player copy it, then discards it.
- **Fallback is never silent.** Loading returns the usable settings document together with a list of what was dropped or replaced, and the editor shows that list. Entries dropped by an explicit "dropped" rule are reported as removed settings rather than as unreadable input.
- **The cleaned form replaces the original.** A stored draft or preset is overwritten by its cleaned form as soon as it is loaded, so its notices are shown once. Input dropped because of a missing rule is not recovered if the rule is added later.
- **One processing implementation, explicit recovery policy.** The generation endpoint is strict. The CLI is strict by default and enables recovery with `--recover-settings` alongside `--settings`. Browser loading and import use recovery through the backend's [settings processing endpoint](backend-api.md#settings-processing). The browser stores each document with the [settings revision](settings-data.md#repository-and-build) it was processed under, and loads documents stored under the current revision without processing them again; saved presets are processed when first selected. A page from another build than the server's has its requests rejected and reloads rather than use the results ([build ID](../backend.md#build-id)). The pinned settings document stored with the seed is the cleaned document actually used.
- **Validity across settings is not repaired.** If the resolved values violate a cross-setting constraint, such as an item pool that does not fit the available locations, the editor or generation reports it and generation is blocked; values are never adjusted automatically to make the settings document valid.

A fallback caused by a missing migration for an older document is a bug on both dev-site and release builds.

Validation uses separately maintained [generation](../../../schema/settings/generation.json), [skill](../../../schema/settings/skill.json), and [customization](../../../schema/settings/customization.json) JSON schemas for complete resolved values. Fixed objects reject unexpected properties; dynamic maps validate values generically while Rust checks their keys, permitted proficiency levels, and item minimums against prepared data. Missing document entries inherit recursively from the selected baseline. A required field still missing after resolution is a blocking preparation inconsistency in either mode.

Strict mode reports invalid values, unexpected keys, unknown dynamic IDs, and unknown presets as blocking errors. Recovery selects fallback presets before resolution, removes unexpected submitted entries, clamps whole-number proficiency levels, and restores other invalid known entries or malformed containers from the selected baseline while preserving siblings. It applies repairs in one batch and revalidates once, then deserializes into Rust settings once. Unattributable findings and remaining failures stay blocking. Reports retain string-segment paths, reasons, and replacement values where applicable. An invalid value beneath an unknown key produces only the removal finding.

Whole-valued JSON numbers such as `10`, `10.0`, and `1e1` are accepted equivalently and normalized to integers without a recovery notice. Fractions are not rounded, only proficiency levels are clamped during recovery, and strings are not converted. The processor retains the original input independently of this working copy.

Pinned settings documents are read strictly, as part of the [seed record](seed-data.md#reading-seed-records), without live recovery or the live-settings update.

## Generation requests

The frontend submits the settings document through the [generation endpoint](backend-api.md#generation). The backend migrates and updates it through the same live-settings path, including when the frontend bundled older data. The resulting seed records the settings actually used. The frontend shows any upgrade notices and lets the user inspect the authoritative result through the normal seed view, which shows the seed's resolved values rather than re-resolving the request.

## Customization presets

Customization presets store the Link sprite, heart color, heart beep, reduced flashing, reduced rain noise, music, and the `button_bindings` object at the root, so selecting a scope preset never replaces the bindings. `button_bindings` sets `grid_quickswap_activate` to the shoulder that shows Grid quickswap (`l`, `r` or `l_or_r`) and assigns a face button (`a`, `b`, `x` or `y`) to each of `grid_quickswap_up`, `grid_quickswap_down`, `grid_quickswap_left` and `grid_quickswap_right`; processing reports a cross-setting error when two directions share a button, and the patcher rejects such values. The `menu_speed` and `message_boxes` scopes offer `default` and `fast` presets, the `item_selection` scope offers `default`, `fast` and `clean`, and the Default root selects `default` for all three. Customization presets follow the same revision and import rules as generation presets and apply when saving a ROM. The shared seed link carries the generation settings. [Customization schema](../../../schema/settings/customization.json)

`link_sprite` is `default` for the vanilla sprite, the ID of a curated sprite, or `custom` for the player's own sprite file. The schema accepts any string, and settings processing checks the ID against the list in the preset catalog, so curated IDs are not recorded in the seed vocabulary. Like other identifiers, an ID is never reused for another sprite. An unknown ID falls back to the selected preset's sprite in recovery mode. `custom` does not identify the file, which whoever applies the settings must supply.

On a generated seed page, unlocking generation settings permits temporary local edits. When saving the ROM, the edited settings replace the seed's settings, so every setting the patcher reads takes its edited value, such as starting state, capacity upgrade sizes, and cross-room dash. Edits to skill assumptions affect spoiler replay. The placements and layout come from the saved seed. Edits are kept in the browser tab, so they survive reloads, while the seed opened in another tab shows its recorded values; relocking restores them. Players can save edits as a preset or carry them into a new game. [Proposed race constraints](../../plans/racing-rulesets.md)

## Open questions

- Whether live normalization must replay intermediate baseline changes, and if so, which compact change rules provide the necessary history.
- How the committed vocabulary will reference a conversion rule when a released identifier first needs one.
