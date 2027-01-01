# Bazel migration

## Motivation

The catalog cache is easy to get wrong because several parts of the build have to agree on what each builder reads and writes. Cargo uses a list of watched paths to decide when to run the builder. The builder maintains separate lists of Rust source files and data inputs to decide which catalogs to reuse. A new input can affect the output without appearing on either list, leaving a stale catalog in an otherwise successful build.

The cache can also miss a deleted output. For example, the preset builder writes both `preset_catalog.bin` and `settings_data.json`. If only the JSON file is deleted, the builder can report a cache hit and leave the frontend without its settings data.

The goal is for an incremental build to produce the same complete set of artifacts as a clean build. With Bazel, each action can declare its tools, inputs and outputs once. The same declarations drive cache invalidation and determine which project files the sandbox makes available. This should expose missing dependencies during development while letting us reuse expensive work like retiling and assembly.

## Migration approach

Start with the retiling catalog. Prove that the builder can only read declared project inputs, that changing any of them invalidates its output, and that ordinary Rust edits remain fast. Keep the existing build available for comparison until each consumer has switched over.

## Build ownership

- Keep the workspace and per-crate `Cargo.toml` files and `Cargo.lock`. Use [rules_rs](https://registry.bazel.build/modules/rules_rs/0.2.6/) to derive local and external Rust dependencies. Each package can load `all_crate_deps`, `aliases` and `crate_data` from `@crates//<package>:data.bzl`. Avoid a second list of Rust dependencies or a custom manifest generator.
- Use Bazel targets for Rust libraries, binaries and tests, compile-time data, build tools, generated files and packaging. Keep the dependency from a consumer to a generated file explicit. A catalog action runs a compiled builder with declared inputs, options and outputs. Bazel tracks the builder executable and its dependencies. The builder has no cache, Git queries or knowledge of the developer's checkout paths.
- Accept workspace-wide feature unification for third-party crates unless it causes a concrete problem. Keep the current Cargo feature declarations. Model bundled CLI and ROM map validation as separate targets so ordinary builds can coexist with those variants. Keep Vite responsible for frontend development and hot reload.
- Preserve catalog formats, seed compatibility, settings processing and release behavior. Keep Cargo usable for library development. Before retiring an application build script, decide which standalone Cargo commands still need to work and document how they obtain prepared assets. Avoid maintaining two catalog build graphs.

## 1. Verify Rust development under rules_rs

Pin the Bazel and Rust toolchains and ruleset. Start with the versions used in the experiments where compatible. Build `generator` and its four local dependencies, including the settings schemas read by `seed_data`. Compare the resolved normal, test and build dependencies against Cargo. Change a local and an external dependency in a temporary checkout and confirm that Bazel follows the manifests and lockfile without a BUILD edit.

The dependency queries with `rules_rs` 0.2.6 matched all 17 manifests, including the optional dependencies when enabled. The compilation and IDE experiments used Bazel 9.0.0, `rules_rust` 0.76.3 and Rust 1.100.1 on Linux. Repeat them with `rules_rs` before adopting it. In particular, check that the generated aliases, feature settings, rust-analyzer setup and compiler flags work together.

| Warm operation | Cargo | Bazel without rustc incremental compilation | Bazel with local incremental compilation |
| --- | ---: | ---: | ---: |
| Unchanged build | 87 ms | 183 ms | 196 ms |
| Edit `compute_costs` in `generator` | 459 ms | 2.93 s | 402 ms |
| Change a public type in `common_types` | 835 ms | 7.20 s | 906 ms |
| Compiler diagnostics after saving | 167 ms | 3.02 s | 548 ms |

Use these medians as a comparison on the same machine. Match the Cargo dev profile's optimization level 1, debug information and overflow checks. Measure several distinct edits after warming the cache. Check cross-crate navigation, hover, diagnostics, test execution and alternating IDE saves and command-line builds.

Use a development configuration for local incremental compilation of first-party Rust libraries only. Changing sandbox paths prevented reuse even with a persistent cache. Running those compile actions locally with a stable working directory reused 69 of 70 `generator` object files after a function edit. Give each Bazel server its own rustc cache so the IDE and command line don't invalidate each other's work.

The experiment matched actions with `--strategy_regexp=rlib.//crates/=local` and passed `-Cincremental=../../z3-incr` through `per_crate_rustc_flag`. Both the action description and the relative path depend on Bazel internals. Verify the matched actions and cache locations before adopting these flags. Keep catalog actions sandboxed in development. Use sandboxed compilation without this local exception in CI and releases, including for Rust files embedded by `include_str!` and `include_bytes!`.

## 2. Prove catalog invalidation with retiling

Use [catalog-build.default.toml](../../catalog-build.default.toml) as the inventory of local configuration to preserve. Resolve source and tool overrides from `catalog-build.toml` when setting up Bazel repositories. Track changes to the configuration and the selected files. Pass only the relevant inputs and options to each action. Treat `output_directory` as an export destination for consumers outside Bazel.

1. Expose the retiling project as a Bazel input tree with tracked file membership, including additions and removals. Support local checkout overrides without editing the submodule. Declare the tile fingerprints separately. Pass compression as an action argument.
2. Build a small executable around the existing retiling compiler and catalog writer. Give it only the declared source tree, fingerprints and output path. Write `retiling_catalog.bin` directly to its Bazel output. Compare it with a fresh [existing build](../reference/cli.md) using the same inputs.
3. Verify isolation with deliberate reads of an undeclared sibling file, an absolute checkout path and a symlink pointing outside the declared tree. Check the actual execution strategy. The earlier experiments used `processwrapper-sandbox`. A sandbox working directory alone does not prevent absolute host reads. If necessary, run the builder in a restricted filesystem exposing only its toolchain, declared inputs and writable output and scratch directories. Derive that view from the action's inputs. Stop here if the required restriction cannot be enforced.
4. Edit, add, remove and rename source files without committing. Change fingerprints, compression and compiler behavior independently. Confirm that an unrelated edit leaves the action cached, a missing output is restored, and a failed build cannot publish a partial result. Compare warm and cold timings with the current builder and verify the same behavior with a non-Git override.

Identify how the isolation requirement will be met on Linux, macOS and Windows before switching the editor release builds. Keep the existing workflow on any platform whose replacement is unverified.

## 3. Move the remaining catalog actions

Use separate tools where their Rust dependencies differ, so editing one builder doesn't relink every tool. Start with whole source directories where the builder discovers files dynamically. Narrow them only if measurements warrant it. Preserve relative paths and deterministic ordering. The table lists the principal inputs in addition to the builder and its options.

| Action | Inputs | Outputs |
| --- | --- | --- |
| Logic | Logic sources, items, paired keys, strict strat ID option | `logic_catalog.bin` |
| Presets | Logic catalog, upstream tech and room notes, presets, tech and notable data, items, sprite manifest, settings revision | `preset_catalog.bin`, `settings_data.json` |
| Logic page | Logic and preset catalogs | `logic_data.json` |
| Link sprites | Sprite manifest and sprite files | `link_sprite_catalog.bin`, complete `link_sprites/` directory |
| Assembly | Patched Asar, ASM entry points and includes | IPS files and `symbols.sym` |
| Patch packaging | Assembly outputs, logic sources, items, paired keys, dungeon progress and maps, overworld progress, English messages | `patch_catalog.bin` |

Build the project's patched Asar as a tool and support the existing executable override. Preserve per-patch assembly reuse where practical. Start with conservative include sets, then measure the cost of a single ASM edit. Package the declared outputs directly so stale files from removed patches can't enter the catalog. Keep ROM map validation available for all patches, including optional ones.

Separate the [settings revision](../reference/data-formats/settings-data.md) from Bazel's cache keys before removing the preset fingerprint. Specify which settings processing code, schemas and prepared data determine the revision. Check that a processing change advances it and that the browser and native outputs agree. Keep [project version](../reference/project-version.md) generation separate, with explicit release and commit metadata. Preserve the frontend and server's shared build ID.

Check each action against a clean build and inspect which actions rerun after representative edits. In particular, delete only `settings_data.json` or one generated sprite and verify recovery, then remove a sprite from the manifest and verify that its old file disappears. Test concurrent consumers and an interrupted build.

## 4. Switch consumers one at a time

- Give the bundled CLI explicit inputs for the five catalogs, map pool and version. Keep the unbundled CLI independent of catalog generation. Give the editor just its patch and preset catalogs and tile fingerprints, including the transitive requirements of presets.
- Give the server its runtime files and preserve the frontend's expected asset layout. Update [frontend preparation](../../frontend/scripts/prepare.js) and the dev watcher to request Bazel outputs once per change. Keep development and release browser packages separate. If staging files under `build/` is still necessary, use one explicit export step and keep staged files out of the build inputs.
- Build the browser for `wasm32-unknown-unknown`, preserving the wasm-bindgen and wasm-opt packaging steps. Compare imports, compressed sizes and room checks in a browser. Enabling default `rand` features in the Cargo release build added 2,752 Brotli-compressed bytes and produced identical Basic results for 144 rooms. Repeat with the actual Bazel package before considering separate platform dependency resolution.
- Give the checked patcher the generated ROM map table. Exercise `check-rom-map` and `bundle-catalogs` independently and together without enabling either throughout the workspace. Verify that the ordinary browser and CLI don't pull in validation or bundling dependencies.

## 5. Cut over CI and releases

Run both paths side by side until the relevant outputs and behavior agree. Exercise existing formatting, lint, unit and integration checks, strict catalog validation, seed corpus patching with a local vanilla ROM, and generation with overflow checks enabled. Keep local ROMs out of shared caches. Verify Docker packaging, the release CLI's compression level 18, and editor artifacts on Linux, Windows and macOS. Preserve the release workflow's use of the image built by CI.

Switch each workflow only after its replacement passes. Until then, fall back to the existing command for that workflow. Remove obsolete cache fingerprints, locks, build scripts and watcher lists once no consumer relies on them. Document the supported commands, configuration overrides, IDE setup and isolation guarantees in the reference docs, then remove this plan and its index entry.
