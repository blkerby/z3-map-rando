# Bazel migration

## Motivation

The catalog cache is easy to get wrong because several parts of the build have to agree on what each builder reads and writes. Cargo uses a list of watched paths to decide when to run the builder. The builder maintains separate lists of Rust source files and data inputs to decide which catalogs to reuse. A new input can affect the output without appearing on either list, leaving a stale catalog in an otherwise successful build.

The cache can also miss a deleted output. For example, the preset builder writes both `preset_catalog.bin` and `settings_data.json`. If only the JSON file is deleted, the builder can report a cache hit and leave the frontend without its settings data.

The goal is for an incremental build to produce the same complete set of artifacts as a clean build. With Bazel, each action can declare its tools, inputs and outputs once. The same declarations drive cache invalidation and determine which project files the sandbox makes available. This should expose missing dependencies during development while letting us reuse expensive work like retiling and assembly.

## Migration approach

Carry out the whole migration on a branch, then evaluate it against `main`. Before changing the build, record baseline timings from `main`, including the rebuild that `npm run dev` performs after editing `generator` and `common_types`. Replace the old build path of each consumer in the same change that moves it to Bazel, and use `main` for comparisons afterward.

Stop early only for a hard blocker, such as ordinary edits remaining much slower than on `main` or a release platform that can't be built.

## Build ownership

- Keep the workspace and per-crate `Cargo.toml` files and `Cargo.lock`. Use [rules_rs](https://registry.bazel.build/modules/rules_rs/0.2.6/) to derive local and external Rust dependencies. Each package can load `all_crate_deps`, `aliases` and `crate_data` from `@crates//<package>:data.bzl`. Avoid a second list of Rust dependencies or a custom manifest generator.
- Use Bazel targets for Rust libraries, binaries and tests, compile-time data, build tools, generated files and packaging. Keep the dependency from a consumer to a generated file explicit. A catalog action runs a compiled builder with declared inputs, options and outputs. Bazel tracks the builder executable and its dependencies. Builders receive relative paths as arguments. They have no cache or Git queries, and never look up the checkout location or resolve links to it.
- Accept workspace-wide feature unification for third-party crates unless it causes a concrete problem. Apart from `bundle-catalogs`, keep the current Cargo feature declarations. Model ROM map validation as a separate target so ordinary builds can coexist with it. Always bundle the catalogs in the CLI, keeping the command-line catalog overrides. Keep Vite responsible for frontend development and hot reload.
- Make Bazel the only supported way to build, run, test and lint the Rust code, and to provide IDE support. Keep Cargo for declaring and updating dependencies and for `cargo fmt`. Commands such as `cargo check` may still work on library crates, but don't maintain or document them.
- Use fixed repository paths for all sources, including the submodules. Remove `catalog-build.toml`, its default file and `BuildConfig`, along with the code in the server and CLI that reads the configuration at runtime. Make the compression level a Bazel build setting that defaults to 3.
- Use Bazel's default sandbox to catch accidental use of undeclared inputs. It gives each action a directory containing only its declared inputs. It doesn't block absolute paths, which is acceptable because the builders are trusted project code. On Linux and macOS, don't let actions fall back to running without a sandbox. Windows has no equivalent by default, so rely on the Linux builds to catch missing declarations in shared actions.
- Preserve catalog formats, seed compatibility, settings processing and release behavior.

## 1. Verify Rust development under rules_rs

Pin the Bazel and Rust toolchains and ruleset. Start with the versions used in the experiments where compatible. Build `generator` and its four local dependencies, including the settings schemas read by `seed_data`. Compare the resolved normal, test and build dependencies against Cargo. Change a local and an external dependency in a temporary checkout and confirm that Bazel follows the manifests and lockfile without a BUILD edit.

The dependency queries with `rules_rs` 0.2.6 matched all 17 manifests, including the optional dependencies when enabled. The compilation and IDE experiments used Bazel 9.0.0, `rules_rust` 0.76.3 and Rust 1.100.1 on Linux. Repeat them with `rules_rs` before adopting it. In particular, check that the generated aliases, feature settings, rust-analyzer setup and compiler flags work together.

| Warm operation | Cargo | Bazel without rustc incremental compilation | Bazel with unsandboxed incremental compilation |
| --- | ---: | ---: | ---: |
| Unchanged build | 87 ms | 183 ms | 196 ms |
| Edit `compute_costs` in `generator` | 459 ms | 2.93 s | 402 ms |
| Change a public type in `common_types` | 835 ms | 7.20 s | 906 ms |
| Compiler diagnostics after saving | 167 ms | 3.02 s | 548 ms |

Use these medians as a comparison on the same machine. They don't cover the catalog tools, which Bazel builds in its exec configuration, where `per_crate_rustc_flag` doesn't apply. Include them by measuring the complete development rebuild against the baseline from `main`. Match the Cargo dev profile's optimization level 1, debug information and overflow checks. Measure several distinct edits after warming the cache. Check cross-crate navigation, hover, diagnostics, test execution and alternating IDE saves and command-line builds.

### Sandboxed incremental compilation

Use incremental compilation for first-party Rust libraries in development while keeping them sandboxed. A persistent cache isn't enough by itself, because `rustc` also depends on its working directory and Bazel gives each sandbox a new path. Run `rustc` through a small wrapper that provides a fixed path:

1. Bazel creates its usual sandbox and starts the wrapper there.
2. The wrapper recreates the sandbox's tree in a fixed directory outside it. Directories are real and files link directly to the sandbox links' targets. Links from earlier compilations are removed, so undeclared files stay unavailable.
3. The wrapper runs `rustc` from that directory with a persistent incremental cache beside it, replacing any sandbox paths in the arguments and environment.
4. The outputs are written back to the sandbox for Bazel to collect.

Give each combination of Bazel server, configuration and crate its own directory, so parallel builds and the IDE don't interfere with each other. Where `linux-sandbox` is used, make the directory writable with `--sandbox_writable_path`. Compile without the wrapper or a persistent cache in CI and releases.

A simulation outside Bazel compiled a copy of `generator` from a directory of links, editing `compute_costs` before each run. The times include recreating the links.

| Setup | Median compile |
| --- | ---: |
| No incremental cache | 1.70 s |
| Persistent cache, new directory each time | 1.88 s |
| Persistent cache, fixed directory | 0.21 s |

An undeclared file used by `include_str!` failed to compile in the fixed directory, including after it had been declared and then removed again. The simulation didn't restrict access to compiled dependencies. Prototype the wrapper in Bazel with `generator` and its local dependencies, using the custom `rustc` support in `rules_rs`. Check output collection, path replacement, timings, parallel builds, undeclared crates, and undeclared files reached through `../` paths.

## 2. Prove catalog invalidation with retiling

Pass each action only the inputs and options it needs.

1. Expose the retiling project as a Bazel input tree with tracked file membership, including additions and removals. Declare the tile fingerprints separately. Pass compression as an action argument.
2. Build a small executable around the existing retiling compiler and catalog writer. Give it only the declared source tree, fingerprints and output path. Write `retiling_catalog.bin` directly to its Bazel output. Compare it with a fresh [existing build](../reference/cli.md) using the same inputs.
3. Add an undeclared relative read to the builder and confirm that the build fails. Repeat the check with an ASM include once assembly moves to Bazel.
4. Edit, add, remove and rename source files without committing. Change fingerprints, compression and compiler behavior independently. Confirm that an unrelated edit leaves the action cached, a missing output is restored, and a failed build cannot publish a partial result. Compare warm and cold timings with the current builder.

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

Build the project's patched Asar as a tool. Preserve per-patch assembly reuse where practical. Start with conservative include sets, then measure the cost of a single ASM edit. Package the declared outputs directly so stale files from removed patches can't enter the catalog. Keep ROM map validation available for all patches, including optional ones.

Separate the [settings revision](../reference/data-formats/settings-data.md) from Bazel's cache keys before removing the preset fingerprint. Specify which settings processing code, schemas and prepared data determine the revision. Check that a processing change advances it and that the browser and native outputs agree. Keep [project version](../reference/project-version.md) generation separate, with explicit release and commit metadata. Preserve the frontend and server's shared build ID.

Check each action against a clean build and inspect which actions rerun after representative edits. In particular, delete only `settings_data.json` or one generated sprite and verify recovery, then remove a sprite from the manifest and verify that its old file disappears. Test concurrent consumers and an interrupted build.

## 4. Switch consumers one at a time

- Give the CLI explicit inputs for the five catalogs, map pool and version. Give the editor just its patch and preset catalogs and tile fingerprints, including the transitive requirements of presets.
- Give the server its runtime files at fixed paths and preserve the frontend's expected asset layout. Update [frontend preparation](../../frontend/scripts/prepare.js) and the dev watcher to request Bazel outputs once per change. Keep development and release browser packages separate. If staging files under `build/` is still necessary, use one explicit export step and keep staged files out of the build inputs.
- Build the browser for `wasm32-unknown-unknown`, preserving the wasm-bindgen and wasm-opt packaging steps. Compare imports, compressed sizes and room checks in a browser. Enabling default `rand` features in the Cargo release build added 2,752 Brotli-compressed bytes and produced identical Basic results for 144 rooms. Repeat with the actual Bazel package before considering separate platform dependency resolution.
- Give the checked patcher the generated ROM map table. Enable `check-rom-map` only for that target, and verify that the ordinary browser and CLI don't pull in validation dependencies.

## 5. Cut over CI and releases

Compare the relevant outputs and behavior with `main`. Exercise existing formatting, lint, unit and integration checks, strict catalog validation, seed corpus patching with a local vanilla ROM, and generation with overflow checks enabled. Keep local ROMs out of shared caches. Verify Docker packaging, the release CLI's compression level 18, and editor artifacts on Linux, Windows and macOS. Preserve the release workflow's use of the image built by CI.

Remove the remaining cache fingerprints, locks, build scripts and watcher lists. Document the supported commands, build settings, IDE setup and sandbox behavior in the reference docs, and update the commands in the README and other docs. After evaluating the result against `main`, remove this plan and its index entry.
