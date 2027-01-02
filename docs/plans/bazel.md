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
- Use Bazel's default sandbox to catch accidental use of undeclared inputs. It gives each action a directory containing only its declared inputs. It doesn't block absolute paths, which is acceptable because the builders are trusted project code. On Linux and macOS, use `processwrapper-sandbox` without falling back to running unsandboxed. Windows has no equivalent by default, so rely on the Linux builds to catch missing declarations in shared actions.
- Preserve catalog formats, seed compatibility, settings processing and release behavior.

## 1. Verify Rust development under rules_rs

The server and its nine local dependencies build with Bazel 9.4.0, `rules_rs` 0.2.6 and Rust 1.100.1, including the settings schemas read by `seed_data` and the images embedded in `patcher`. Compare the resolved normal, test and build dependencies against Cargo. Change a local and an external dependency in a temporary checkout and confirm that Bazel follows the manifests and lockfile without a BUILD edit.

The dependency queries with `rules_rs` 0.2.6 matched all 17 manifests, including the optional dependencies when enabled. The earlier compilation and IDE experiments below used Bazel 9.0.0, `rules_rust` 0.76.3 and Rust 1.100.1 on Linux. Check that the generated aliases, feature settings and compiler flags match Cargo.

| Warm operation | Cargo | Bazel without rustc incremental compilation | Bazel with unsandboxed incremental compilation |
| --- | ---: | ---: | ---: |
| Unchanged build | 87 ms | 183 ms | 196 ms |
| Edit `compute_costs` in `generator` | 459 ms | 2.93 s | 402 ms |
| Change a public type in `common_types` | 835 ms | 7.20 s | 906 ms |
| Compiler diagnostics after saving | 167 ms | 3.02 s | 548 ms |

Use these medians as a comparison on the same machine. Measure the complete development rebuild, including the catalog tools, against the baseline from `main`. Measure several distinct edits after warming the cache.

### Sandboxed incremental compilation

The default toolchain in [`tools/rust`](../../tools/rust/BUILD.bazel) compiles this project's crates incrementally while keeping them sandboxed. A persistent cache isn't enough by itself, because `rustc` also depends on its working directory and Bazel gives each sandbox a new path. The toolchain replaces the `process_wrapper` of `rules_rust` with a [script](../../tools/rust/process_wrapper.sh) that recreates the sandbox at a fixed path, runs the original `process_wrapper` there and moves the outputs back. Each Bazel output base, configuration, crate and kind of action has its own directory.

CI uses `--config=ci`, which selects the standard toolchain and compiles without the incremental cache. The two toolchains don't share cached Rust actions, including those of external crates.

`--config=release` matches Cargo's release profile, also without the incremental cache. It turns the cache off through a build setting that doesn't apply to build tools, so switching between ordinary and release builds doesn't recompile them: once both are built, alternating takes about a second.

The following medians are for building `generator` after an edit, with both configurations sandboxed.

| Edit | `--config=ci` | Default |
| --- | ---: | ---: |
| `compute_costs` in `generator` | 3.10 s | 0.49 s |
| Public type in `common_types` | 9.82 s | 1.04 s |

In a prototype, rebuilding a small tool that links `generator` and running it took 0.55 s after an edit, compared with 2.60 s without the cache. Undeclared files, including those reached through `../`, and undeclared crates failed to compile. Builds recovered after failures, removed declarations and an interruption.

### IDE support

Run [`scripts/generate-rust-project.sh`](../../scripts/generate-rust-project.sh) to write `rust-project.json`, which rust-analyzer reads in any editor without editor settings. Rerun it after changing crates, dependencies or toolchains. The file contains absolute paths, so Git ignores it. While it exists, rust-analyzer uses it instead of `Cargo.toml` and knows only about the crates that have Bazel targets.

The file has rust-analyzer run [`tools/rust/check.sh`](../../tools/rust/check.sh) after each save, which runs Clippy on all the crates. Clippy has its own setting for JSON messages, so the check shares compiled crates with ordinary builds. The default check command of `rules_rust` instead changes the message format of the compiler itself, so it needs a separate output base and compiles everything twice. Sharing the output base means that checks and command-line builds take turns. With messages going to files, every lint is reported as a warning and only compile errors make Clippy fail. `--config=ci` prints the messages as text and treats warnings as errors.

These times are from driving rust-analyzer directly with `generator` and its four local dependencies. Navigation within and between crates, `serde` derives and errors in dependent crates also worked.

| Operation | Time |
| --- | ---: |
| First check after an ordinary build | 1.2 s |
| Warning appears after an edit to `generator` | 0.6 s |
| Error appears in `logic_catalog` after an edit to `common_types` | 0.9 s |
| Warning appears while `generator` also builds on the command line | 0.8 s |

### Server rebuilds

The incremental toolchain links with the LLD that comes with Rust, as Cargo does. With the system's default linker, the edits below took 4.2 to 8.0 s. `--config=ci` still uses the default linker.

These are medians for rebuilding the server after an edit. On `main`, Cargo also runs the server's build script, which updates the catalogs. Bazel's server target doesn't include the catalogs, so compare it with the middle column.

| Edit | Cargo, as on `main` | Cargo without the build script | Bazel |
| --- | ---: | ---: | ---: |
| None | 0.19 s | 0.20 s | 0.24 s |
| `main.rs` in `server` | 1.18 s | 1.23 s | 1.75 s |
| `compute_costs` in `generator` | 2.86 s | 1.40 s | 2.12 s |
| Public type in `common_types` | 5.81 s | 4.27 s | 5.37 s |

IDE checks and server builds take turns, so a check waits if the server build starts first:

| Edit | Check alone | Check after a server build |
| --- | ---: | ---: |
| `compute_costs` in `generator` | 0.93 s | 2.54 s |
| Public type in `common_types` | 2.20 s | 3.96 s |

Building the server from scratch took 161 s with Cargo and about 205 s with Bazel. If the waits become a problem, have `dev.js` start its build after a longer delay, or give the checks a separate output base and compile everything twice.

### Remaining work

- Decide whether to build the C libraries behind `aws-lc-sys` and `zstd-sys` from Bazel modules, as `rules_rs` suggests. Their Cargo build scripts work but use the system's C compiler.
- Try the IDE setup in an editor, including running tests from it.
- Add Windows to `MODULE.bazel` and the toolchain as its consumers move. macOS isn't supported. Windows has no sandbox and runs every action in the same directory, so find out whether the incremental cache works there without the fixed path.

## 2. Prove catalog invalidation with retiling

`//tools/catalogs:retiling_catalog` builds the retiling catalog, byte for byte the same as the existing builder's. The [`catalog` rule](../../tools/catalogs/defs.bzl) runs a builder on its declared inputs and passes it the compression level, which `--//tools/catalogs:compression_level` sets. The root package provides the submodule's files, since the submodules have no BUILD files. Only its JSON files are inputs, because the compiler reads no others.

Edits to a palette, a tile fingerprint, the compression level and the compiler each rebuilt the catalog, as did adding, renaming and deleting an area, all without committing. Restoring each input restored the same catalog. Edits to an unread PNG, unrelated data and an unrelated crate left the action cached, as did a comment that didn't change the compiled builder. Deleting the catalog restored it, and a failed build left no catalog behind. Reading an undeclared file through a relative path failed the build.

| Operation | Existing builder | Bazel |
| --- | ---: | ---: |
| First build, including the builder | 80 s | 39 s |
| Unchanged | 0.15 s | 0.17 s |
| Palette edit | 1.41 s | 1.11 s |
| Compiler edit | 2.89 s | 1.91 s |

The existing builder's first build also compiles the code for the other catalogs. Compiling the Bazel tools at optimization level 1 instead of the default 3 made their first build only slightly faster, at 33 s, and both edits slower, so keep the default.

## 3. Move the remaining catalog actions

`//tools/catalogs` builds all five catalogs, the settings data, the Logic page data and the frontend's sprite files. Each catalog has a folder in `crates/catalogs/`, with its format in `catalog` and its builder in `compiler`. Editing a builder doesn't relink the others or rebuild the server and browser package. `catalog_builder` calls the same crates until the release builds use Bazel. The readers for `z3-json-data`, items, paired keys and sprite metadata are in `crates/catalogs/source_data`.

| Target | Inputs | Outputs |
| --- | --- | --- |
| `//tools/catalogs:logic_catalog` | Logic sources, items, paired keys, strict strat ID option | `logic_catalog.bin` |
| `//tools/catalogs:preset_catalog` | Logic catalog, upstream tech and room notes, presets, tech and notable data, items, sprite manifest | `preset_catalog.bin`, `settings_data.json` |
| `//tools/catalogs:logic_data` | Logic and preset catalogs | `logic_data.json` |
| `//tools/catalogs:link_sprite_catalog` | Sprite manifest and sprite files | `link_sprite_catalog.bin`, `link_sprites/` directory |
| `//patches:ips`, `//patches:symbols` | Patched Asar, ASM entry points and includes | IPS files and `symbols.sym` |
| `//tools/catalogs:patch_catalog` | Assembly outputs, logic sources, items, paired keys, dungeon progress and maps, overworld progress, English messages | `patch_catalog.bin` |

`--//tools/catalogs:strict_strat_ids` makes a missing strat ID an error. Bazel also builds the patched Asar, as `//:asar`, with the system's C++ compiler. Each ASM file is assembled by its own action, with every `.inc` file as an input. Only the current patches' outputs are passed to the packager, so files from removed patches can't enter the catalog.

All the outputs match the existing builder's except `previews.png`, which has the same pixels but is 2% smaller. Bazel compiles each external crate with the features that the whole workspace needs, and the editor selects a different compression library for PNG files.

Edits to each kind of input and to each builder reran only the actions that depend on them, and restored inputs gave the same outputs. A single ASM edit takes about 0.2 s, and an edit to `symbols.inc`, which reassembles all 63 files, about 0.3 s. Editing the patch compiler takes 1.4 s, and the preset compiler 3.4 s. Deleting only `settings_data.json`, one sprite or `symbols.sym` restored it, and removing a sprite from the manifest removed its file. An undeclared ASM include failed the build. Two builds requested at once and an interrupted build also gave correct results.

### Remaining work

- Asar's target uses the sources and settings of its CMake build for Linux and macOS. Add those for Windows with the platform.
- Asar also writes each patched ROM, which Bazel keeps, for 58 MB in total. Avoid this if it becomes a problem for shared caches.
- Keep [project version](../reference/project-version.md) generation separate, with explicit release and commit metadata. Preserve the frontend and server's shared build ID.

## 4. Switch consumers one at a time

### CLI and editor

`//crates/cli:z3-map-rando` always embeds the map pool, catalogs and version, and `//crates/editor:z3-overworld-editor` embeds its two catalogs and the tile fingerprints. `bazel run` runs programs in the current directory, so that relative paths work. The Cargo build scripts remain for the release workflows until step 5. Then remove them, along with the CLI's `bundle-catalogs` feature and its handling of `catalog-build.toml`.

For three seeds, the CLI gave the same seed data and ROMs as Cargo's. The editor validated the retiling project and opened its window.

Development builds after an edit, with warm caches:

| Edit | Cargo | Bazel |
| --- | ---: | ---: |
| CLI's `main.rs` | 1.7 s | 2.6 s |
| `compute_costs` in `generator`, for the CLI | 3.1 s | 2.4 s |
| Preset, for the CLI | 3.0 s | 2.9 s |
| Editor's `launch.rs` | 3.3 s | 5.4 s |
| Preset, for the editor | 3.6 s | 5.5 s |

### Tests and tools

`bazelisk test //...` runs all the tests. The integration tests are in the crates that they test and read the catalogs as declared inputs. Tests check the patcher's writes against the [ROM map](../reference/engine/patches.md#rom-map), using a test-only build of the patcher. They read the map when they run, so no table is generated and changing the map doesn't recompile anything.

`--test_arg=--ignored` runs the slow generation tests, and `scripts/check-seed-corpus.sh` runs the test that needs a ROM. Its ROM isn't a declared input, which keeps it out of shared caches, so the script turns off cached results.

`render_world_maps` reads its catalogs and map pool from the files that Bazel puts beside the binary. Running it with Cargo requires giving their paths.

### Website

`npm run dev`, `npm run build` and `npm run check` use Bazel for the server, catalogs, settings data, project version and browser package, as described in [the frontend guide](../reference/frontend.md#develop). Development files are in `build/dev/`, and optimized ones in `build/`. The Docker image packages the output of `npm run build`.

Times from saving an edit until `npm run dev` has finished reloading, with warm caches:

| Edit | Time |
| --- | ---: |
| File that nothing uses | 0.4 s |
| Preset, ASM file or map pool | 1.2 s |
| `compute_costs` in `generator` | 3.5 s |
| Browser crate only | 3.3 s |
| Text inside the server's `main` function (the server's build alone takes about 7 s with Cargo too) | 6.3–8.9 s |

The optimized browser package was checked against wasm-pack's with 720 room checks, which gave identical results. It is 594,722 bytes after Brotli compression instead of 572,992. The editor enables the `zlib-rs` feature of `flate2`, which Bazel applies to the whole workspace. Consider resolving the browser's dependencies separately if the size matters. The first release build of the server and browser package took about 6 minutes.

## 5. Cut over CI and releases

### CI and the Docker image

CI runs the tests and Clippy in one job, so that they share compiled crates. Clippy's warnings fail it. The job for the Docker image runs `npm run build` on the runner, and the [`Dockerfile`](../../Dockerfile) only packages the result. Building inside Docker would need the Bazel cache to be passed into the build and back out on each new runner.

Each job has its own cache in GitHub's Actions cache, set up by [`setup-bazel`](../../.github/actions/setup-bazel/action.yml). Only `main` saves it, when the dependencies or Bazel settings change. These times are from running the jobs' commands in an Ubuntu 24.04 container. The runs without a cache used 7 or 8 cores. The others used 4 cores and a new container with the saved cache, after edits to `common_types` and `generator` that recompile most of this project's crates.

| Job | Without a cache | With the cache | Saved cache, compressed | Disk use |
| --- | ---: | ---: | ---: | ---: |
| Tests and Clippy | 11.7 min | 4.0 min | 1.1 GB | 7.6 GB |
| `npm run build` for the image | 12.2 min | 4.5 min | 0.8 GB | 5.9 GB |

The server in the resulting image served the website and generated a seed. The workflows haven't run on GitHub yet. The image job only runs for pushes to `main` and releases, and only `main` saves the caches, so those parts first run after merging.

### Releases

Build the CLI and editor with Bazel for Linux and Windows, with compression level 18 for the CLI. Drop the editor's macOS build. Then remove `catalog_builder`, `catalog-build.toml` and its default file, the CLI's `bundle-catalogs` feature, and the build scripts of the CLI and editor. Nothing else uses the builders as libraries except the editor, which uses the retiling builder, so make the others plain binaries.

Windows builds can only be tested on GitHub. Add a temporary workflow for the `bazel` branch that builds both programs and runs the tests on Windows, continuing after failures to show as many problems as possible.

### Development on Windows

On `main`, the tools for the CLI, editor and website support Windows. Match that: the CLI, editor and tests build, `npm run build` works and `npm run dev` starts. This needs the Windows downloads of `wasm-bindgen` and `wasm-opt`. Reloading after changes to the server probably doesn't work on `main` either, since Windows locks running programs, so treat it as a separate improvement.

### Finish

Compare the relevant outputs and behavior with `main`, including generation with overflow checks enabled. Keep local ROMs out of shared caches.

Remove the remaining cache fingerprints, locks and watcher lists. Document the supported commands, build settings, IDE setup and sandbox behavior in the reference docs, and update the commands in the README and other docs. After evaluating the result against `main`, remove this plan and its index entry.
