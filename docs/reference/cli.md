# CLI

The `z3-map-rando` binary calls the generator and patcher libraries. Arguments select generation, patching, or both; there are no subcommands.

## Arguments

| Argument | Meaning | Default |
| --- | --- | --- |
| `--settings <PATH>` | Settings JSON used for generation | Default preset from the preset catalog |
| `--seed <PATH>` | Existing plain seed JSON used for patching | Generate a new seed |
| `--rom <PATH>` | Vanilla ROM to patch | Generate a seed file only |
| `--theme <NAME>` | Whole-game theme selected during generation | `desert` |
| `--rng <U64>` | Numeric seed for item randomization | Choose randomly |
| `--output-dir <DIR>` | Existing directory for default seed and ROM output paths | Current directory; beside the input seed for patch-only ROM output |
| `--output-seed <PATH>` | Output path for plain seed JSON | `z3-map-rando-<SEED-NAME>.json` |
| `--output-rom <PATH>` | Output path for the patched ROM | `z3-map-rando-<SEED-NAME>.sfc` |
| `--version` | Shared project version | |

`--settings` and `--seed` are mutually exclusive, and `--seed` requires `--rom`. When neither is supplied, use the bundled default settings. `--theme` and `--rng` apply to generation; patching an existing seed uses its recorded world layout and item placements.

| Input | ROM supplied | Operation | Outputs |
| --- | --- | --- | --- |
| Settings or defaults | No | Generate | Seed file |
| Settings or defaults | Yes | Generate, then patch | Seed file and ROM |
| Existing seed | Yes | Patch | ROM |

`--output-dir` selects the directory for default output filenames. Explicit `--output-seed` and `--output-rom` paths take precedence and are used as supplied. Without `--output-dir`, default outputs go in the current working directory, except a patch-only ROM goes beside the input seed. Explicit paths do not change the stored seed name. Seed output options apply only to generation; patch-only operation does not rewrite the saved seed. Write plain seed JSON with indentation, and progress and diagnostics to stderr. When `--rom` is supplied, read and verify it before loading catalogs or generating a seed. In combined operation, save the seed file before patching. Generation-only runs without `--settings` end with a tip showing how to patch the saved seed and how to add `--rom` to the initial command to generate and patch together. Read saved seeds through `BufReader` and `serde_json::from_reader`.

```sh
# Generate a seed JSON file using default settings.
z3-map-rando

# Generate with custom settings and a specified numeric RNG seed.
z3-map-rando --settings settings.json --rng 12345

# Patch an existing seed.
z3-map-rando --seed seed.json --rom vanilla.sfc

# Generate and patch using default settings.
z3-map-rando --rom vanilla.sfc

# Override both output paths.
z3-map-rando --rom vanilla.sfc --output-seed seed.json --output-rom seed.sfc
```

## Generation

Expand the settings’ item pool and logically place items in collectible slots using the selected world layout, tech, proficiency, and notable settings. Each complete attempt places dungeon keys according to the [Dungeon items settings](generation/keys.md#placement) and shuffles prizes among prize locations, then orders the pendants and crystals by their final progression sphere. Place the dungeon and overworld Maps and Compasses that Link does not start with uniformly among the locations their individual settings allow, before the first wave. Sample the other slots from the entire remaining ordinary pool, commit candidates that advance collection, and retry failures within bounded wave and complete-attempt budgets. The two Great Fairy exchanges stay at their respective ponds. Completion requires every slot filled and every collected-location bit set in the accepted closure. Save all typed item placements, including fixed items and Small Key door payloads. Return an error if the pool does not have as many items as locations or a generation budget is exhausted.

Use one selected theme for the whole game and record each overworld room's theme and position in `WorldLayout`, along with shared border choices for random maps. See [map randomization](map_randomization.md) for layout selection, [item placement](generation/placement.md) for the placement algorithm, and [gameplay](gameplay.md) for item behavior and current ROM limitations.

The CLI handles files, timestamps, numeric seed selection, seed naming, and bundled assets. Libraries receive their inputs as arguments.

## Seed name and metadata

The initial serializable output types are defined in [`output.rs`](../../crates/seed_data/src/output.rs). See [seed data](data-formats/seed-data.md) for the format. Persist a seed name in metadata when generating a new seed. Loading `--seed` reuses its saved name for default output filenames.

Generate a fresh nine-character name using the numeric RNG seed and the current Unix timestamp in nanoseconds:

1. Start with 32 zero bytes.
2. Copy the `u64` numeric seed's eight little-endian bytes into bytes `0..8`.
3. Copy the timestamp's sixteen little-endian bytes into bytes `8..24`.
4. Seed a separate `rand::rngs::StdRng` with those bytes.
5. Choose nine characters uniformly from this alphabet:

```text
256789BCDFGHJKLMNPQRSTVWXYZbcdfghjkmnpqrstvwxyz
```

The alphabet omits vowels and characters resembling vowels to reduce the chance of forming words. Naming randomness is independent of placement randomness. Repeated generation with the same `--rng` intentionally produces a fresh name; placements are reproducible with the same generator, catalogs, and settings.

Store the numeric RNG seed as a string in JSON to preserve precision. Record the generation timestamp in RFC 3339 UTC format and the SHA-256 hashes of the complete encoded logic and retiling catalogs used for generation. Catalog hashes are provenance only; patching does not require the original catalog versions. Save placements using stable authored `room_id` and `item_id` values, not catalog indices or ROM addresses.

The saved seed includes stable `WorldLayout` choices, not graphical content. At patching time the CLI passes its already-loaded current `RetilingCatalog` unchanged to the patcher, which selects content using the saved layout. The patcher uses the current retiling and patch catalogs. Patch-time customization can therefore expose new options for existing seeds.

The CLI version output and seed metadata use the [project version](project-version.md), independent of Cargo package versions. Builds bundling the catalogs also bundle the version; others read it from `build/version.txt`. The CLI and web service are released together. Seed metadata records the full commit hash in `generator_commit` when `Z3_GENERATOR_COMMIT` is set to a nonempty value, as it is in CI-built Docker images.

## Bundled assets and builds

Without `--settings`, the CLI uses the default root preset from the preset catalog, which the builder prepares from [`data/presets/`](../../data/presets/) and the difficulty data.

Build and run the CLI with Bazel, which embeds the map pool, all five catalogs and the project version:

```sh
bazelisk run //crates/cli:z3-map-rando -- --rom path/to/vanilla.sfc
```

Relative paths are relative to the current directory. Add `--config=release` before the target for an optimized build, which is left at `bazel-bin/crates/cli/z3-map-rando`. The map pool must be at `maps/map_pool.bin`.

Generation uses the logic and retiling catalogs, and the preset catalog when no settings are given. Patching uses the retiling and patch catalogs, and the Link sprite catalog when the customization settings select a curated sprite. These options use other files instead of the embedded ones:

- `--logic-catalog <PATH>`
- `--retiling-catalog <PATH>`
- `--patch-catalog <PATH>`
- `--preset-catalog <PATH>`
- `--map-pool <PATH>`

The Link sprite catalog has no such option. `--link-sprite <file>` uses a ZSPR file instead, whatever sprite the customization settings select, and is required if they select `custom`.

Patching a saved seed requires the current retiling catalog and a patch catalog matching the patcher. It does not need the logic catalog or archived versions of generation catalogs.

For each release tag, CI builds the CLI for Linux x86_64 and Windows x86_64 and attaches the binaries to the GitHub release (see the [release checklist](release-checklist.md)). Builds run on Linux. Adding `--config=windows` to `--config=release` cross-compiles for Windows with LLVM and the libraries of MinGW-w64, and leaves `z3-map-rando.exe` in the same directory. This also works for the [editor](editor.md). It sets `--//tools/catalogs:compression_level=18` for smaller binaries; the default level is 3.

[`//tools/catalogs`](../../tools/catalogs/BUILD.bazel) defines the catalogs, with the builder and inputs of each. `bazelisk build //tools/catalogs:all` builds only the catalogs, in `bazel-bin/tools/catalogs/`. `//:asar` builds the patched Asar in the `asar` submodule, whose IPS output support the build relies on, so an upstream Asar will not work. [`//patches`](../../patches/BUILD.bazel) assembles the patches with it.

The CLI owns the embedded assets; the generator and patcher libraries accept data from callers.
