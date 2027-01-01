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

The release workflow still builds with Cargo, as described in the rest of this section. Its `bundle-catalogs` feature builds all five catalogs and embeds their files directly from the configured output directory. Generation consumes the embedded logic and retiling catalogs, and the preset catalog when no settings are given; patching consumes the retiling and patch catalogs, and the Link sprite catalog when the customization settings select a curated sprite. The feature is disabled by default so ordinary `cargo check` and workspace builds work without generated catalogs. Explicit catalog paths override bundled bytes. If an unbundled binary receives no override, it reads the required catalogs from `build/logic_catalog.bin`, `build/retiling_catalog.bin`, `build/patch_catalog.bin`, and `build/preset_catalog.bin` relative to the working directory:

- `--logic-catalog <PATH>`
- `--retiling-catalog <PATH>`
- `--patch-catalog <PATH>`
- `--preset-catalog <PATH>`

The Link sprite catalog has no override: an unbundled binary reads `build/link_sprite_catalog.bin`. `--link-sprite <file>` uses a ZSPR file instead, whatever sprite the customization settings select, and is required if they select `custom`.

Generation needs the logic and retiling catalogs to produce item placements and saved world-layout choices. Patching needs the saved seed, ROM, current retiling catalog, and current patch catalog matching the patcher. It does not need the logic catalog or archived versions of generation catalogs. Bundled binaries provide the catalogs without additional user arguments. For each release tag, CI builds bundled binaries for Linux x86_64 and Windows x86_64 with `compression_level` 18 and attaches them to the GitHub release (see the [release checklist](release-checklist.md)).

The `catalog_builder` crate exposes separate library modules through one builder CLI with `logic`, `retiling`, `link-sprites`, `patches`, `presets`, and `all` subcommands. All read their options from shared configuration, with fixed catalog filenames inside the output directory. It can populate the ignored top-level `build/` cache independently of the randomizer CLI feature:

```sh
cargo run -p catalog_builder -- all
```

Source paths default to the root-level `z3-json-data`, `ALTTPRetiling`, and `z3-sprites` submodules. Builders and bundled builds copy the checked-in `catalog-build.default.toml` to the Git-ignored `catalog-build.toml` if missing, then read the local file without overwriting or merging it. Relative paths are resolved from the repository root. The builder CLI only selects which catalogs to build; all options come from local configuration.

By default, build the repository's patched Asar submodule incrementally with CMake under `build/asar/`, using Release mode and only the standalone target. Local configuration uses `asm` and `asar_source` to select the ASM directory and patched Asar checkout. An explicit `asar_executable` path in the local configuration skips building Asar and takes precedence over the source path. The template comment must warn that this override needs our patched IPS output support and that upstream Asar will not work. This requires initialized Asar sources, CMake, and a C++ toolchain, without automatic downloads. The builder assembles outdated patches, tracking recursive literal `incsrc` dependencies, and bundles them with current symbols and location mappings. IPS files become local artifacts rather than tracked data. Location mappings and item encodings come directly from `z3-json-data`, not the logic catalog. Application order and phases stay in patcher code. Symbol manifest generation and patch-catalog packaging are implemented: `symbols.asm` exports the shared interface into the catalog's typed `PatchSymbols`, with exact export correspondence checked during building. Shared configuration and catalog caching are implemented. IPS files are generated only under the local artifact directory; the tracked IPS files and old Python builder scripts have been removed. Catalog fingerprints use source Git commits, Rust code inputs collected at crate granularity for the shared builder and each catalog’s supporting crates, effective compression level, and external inputs. Dirty or non-Git source checkouts rebuild whenever the catalog cache is invoked. The cache lock spans catalog updates.

With `bundle-catalogs`, the CLI's `build.rs` registers the local configuration file and external input paths supplied by `CatalogCache::collect_input_paths()` using Cargo's `rerun-if-changed`. The catalog builder owns source-directory, tile-fingerprint, assembler, and source Git metadata tracking; the CLI only forwards those paths. Directory tracking covers additions and removals as well as edits. When inputs change, the script invokes `CatalogCache::update_all()` and existing fingerprints decide which artifacts need rebuilding under the shared lock. Unchanged builds skip the script and CLI recompilation. The configured output paths are supplied for direct `include_bytes!` embedding; catalogs are not copied to `OUT_DIR`. Debug and release share expensive generation and assembly work. Without the feature, skip catalog generation and embedding and omit the builder dependency.

Generated directories and catalog outputs are not watched, because their timestamp updates can trigger further builds. After manually deleting catalog outputs while retaining Cargo artifacts, run `cargo clean -p cli` before the next bundled build. The build script releases the cache lock before Rust reads the catalogs for embedding. Avoid concurrent cache updates during compilation; there are no per-build catalog snapshots.

```sh
cargo build -p cli --release --features bundle-catalogs
```

Gate embedding declarations and the builder dependency with the feature. Bundled builds, including `cargo check --all-features`, need the source data and Asar for any artifacts requiring generation. The existing cache handles source changes and configured paths whenever the bundled build invokes it.

The CLI owns the embedded assets; the generator and patcher libraries accept data from callers. `patcher::patch_rom` now consumes seed data and the current catalogs to build a retiled ROM with the saved item placements. CLI patching integration is implemented;
