# Project architecture

The project has the following main components:

- [**Map generation**](#map-generation): A machine-learning system that generates a statistically balanced pool of geometrically coherent overworld layouts offline.
- [**Retiling**](#retiling): Hand-crafted retilings of the game's overworld into various themes and edge variations.
- [**Logic**](#logic): Hand-written JSON data describing the game's logic nodes, including logical requirements (items, tech, resources, etc.) for strats that move from one node to another.
- [**ASM patches**](#asm-patches): Modifications to the game engine, producing IPS patches and a symbol manifest.
- [**Catalog builders**](#catalog-builders): Tools to compile retiling, logic, patching, preset, and Link sprite data into compact binary catalogs.
- [**Generator**](#generator): The core of the randomizer, which places items to create a logically beatable randomized game ("seed") based on a layout from the pool or the vanilla layout.
- [**Patcher**](#patcher): The final step which combines a vanilla ROM, IPS patches, seed data, and retiling data to create a playable, randomized ROM.
- [**CLI**](#cli): Command-line tools for running generation and patching locally.
- [**Web backend**](#web-backend): A server that exposes generation and seed storage behind an HTTP JSON API.
- [**Web frontend**](#web-frontend): A web application that requests seeds via the API and patches the player's ROM locally using WebAssembly.

## Map generation

A central feature of the randomizer is that it rearranges and rethemes the areas of the overworld. The overworld remains an 8x8 grid of 512x512 pixel units, and each area keeps its interior features including enemies, entrances, items, and secrets. The core randomized elements are

- area placement: where an area is placed on the grid
- area theme: the tile theme used for the area, such as Desert, Swamp, or Forest (currently only Desert is supported)
- area edge variants: modifications to allow areas to flexibly connect to their neighbors

Each Light World area and its corresponding Dark World area form one randomization unit: they move to corresponding slots together and use the same selected tile theme. An area's neighbor-edge connections also align between Light World and Dark World, though as in the vanilla game, certain rare edge connection types may only permit traversal in one world.

Edge variants are normalized to specific sizes and positions so that they can connect modularly to neighboring rooms. Not every edge variant works in every position of every room, because of constraints dependent on the room's shape and features, so rearrangement needs a large enough pool of edge variants to avoid being too heavily constrained.

Map generation is implemented a separate repo, [z3-map-gen](https://github.com/blkerby/z3-map-gen), which uses a small reinforcement-learning model. It places areas one at a time, ensuring that each placement is compatible with previous placements. It visits grid cells in a random order, skipping occupied cells and considering all compatible placements that cover the next empty cell. Two adjacent areas are compatible when each pair of touching edge segments has at least one variant in common, even if the only shared variant is `closed`. The randomizer chooses the actual edge variants and checks connectivity later, during seed generation.

For each candidate placement, the model predicts where each remaining area will end up, whether it will be placed at all, which cells will be filled, and which edges will meet. These predictions contribute to a score for each candidate. The score includes balance terms that discourage placing certain areas disproportionately often in particular locations or next to particular neighbors. The generator samples a candidate at random, giving higher-scoring candidates more weight.

Map generation runs offline to build a pool of layouts. To improve balance further, the exporter can optimize the probability of including each layout in the final pool. The pool's format is documented in z3-map-gen's `docs/map_pool.md`. The randomizer reads it from `maps/map_pool.bin` (see [map randomization](../reference/map_randomization.md)).

## Retiling

A main goal of the project is to create randomized overworlds that feel seamlessly connected just as in the vanilla game. It is inspired by Super Metroid Map Rando, which did something similar with Super Metroid. In Super Metroid, the vanilla rooms already fit together modularly, and the screen mostly fades to black while transitioning between rooms, which avoids visible discontinuities. On the other hand, the overworld areas in Link to the Past are organic, and during a scrolling transition both areas remain visible. Every area's edge has a unique profile, so rearranging the areas in their vanilla form would result in abrupt seams where they meet.

We solve this by modifying the edges of each area while retaining the area's central features and functionality. The standardized edges let different areas connect seamlessly. Most areas have several edge variants, so boundaries vary enough to keep the world feeling organic.

Normalizing area edges requires attention to two main things: 1) ensuring that the tile positions of the openings exactly line up: solid matches with solid, walkable matches with walkable, and swimmable matches with swimmable, and 2) ensuring that the thematic materials at the edges match: rock walls match with rock walls of the same height, trees match with trees with the same alignment, etc. The retiling project models these as two separate dimensions: area retilings are grouped by theme, with edge variations layered on top within each theme. Currently, Desert is the only complete, supported theme. Other themes are in progress, and eventually cross-theme transitions will be supported as part of the edge variations.

The retiling work happens in the [ALTTPRetiling](https://github.com/kjbranch/ALTTPRetiling) repo, which is connected as a submodule to this repo. The retiling is done using the [Z3OverworldEditor](../../crates/editor), which was created for this project. The unique thing about the editor is its abstract palette and tile model: artists are able to create arbitrary palettes and 8x8 graphics; areas can be tiled granularly using 8x8 tiles; and collision is a separate attribute independent of graphics. The randomizer then takes responsibility for allocating palettes and tiles to concrete slots and arranging for their seamless loading across scrolling transitions.

## Logic

For each room in the game, including overworld areas, dungeons, houses, and caves, logic data defines nodes and states within the room, along with what the player needs to move between nodes (e.g., item, tech, and resource requirements). The logic data is in the [z3-json-data](https://github.com/vg-json-data/z3-json-data) repo. The data is intended to be reusable for other projects; its baseline is to model the vanilla game behavior, with hooks ("helpers") where randomizer-specific behavior can be injected. The logic uses fine-grained tech requirements, which makes it possible for players to customize exactly what tricks they can be expected to do.

## ASM patches

The ASM patches contain seed-independent code and hooks needed to support the randomizer. They are assembled offline from patch sources without reading a ROM. To make this work, we use a modified version of the Asar assembler (modifications by PJBoy) to directly produce IPS files without needing a ROM input. Assembly produces IPS patches and a symbol manifest, which the Rust patcher looks at for addresses of where to write seed-specific data. Shared ASM symbols are defined in `patches/src/symbols.inc`; `%export_symbol` marks those consumed by the Rust patcher, and `symbols.asm` exports them through Asar's symbol output. The builder checks exact correspondence with the fields of `PatchSymbols`, which makes sure that this Rust struct is a complete representation of all exported symbols. Some patches are optional; the patcher code decides which ones to apply based on player settings.

The IPS patches and their exported symbols are collected at build time into an artifact called the "patch catalog", which is bundled into the released CLI binary and distributed as an asset for the in-browser patching process. This way an assembler is not needed at runtime.

Many of the ASM patches modify the game's engine to support the more flexible overworld tiling model. They let the engine keep more graphics tiles loaded at once, load tiles and palettes more flexibly across screen transitions, and handle collision separately from graphics. They also support an expanded set of Map16 tiles that the Rust patcher constructs at patching time. The engine changes are summarized in [engine modifications](../reference/engine/README.md).

## Catalog builders

The catalog builders run offline, and each one produces an artifact under `build/`:

1. **Retiling builder:** This consumes the [ALTTPRetiling](https://github.com/kjbranch/ALTTPRetiling) JSON data which contains tile graphics and area layouts, including rethemed areas and edge variants of areas. It emits a binary file (the "retiling catalog") collecting this data in a compact, internal format.
2. **Logic builder:** This consumes `z3-json-data` and emits a compact binary file (the "logic catalog"). See [the logic catalog](../reference/generation/logic.md).
3. **Patch builder:** As described above, this bundles IPS patches and their symbol manifest. It also includes game data (in-game IDs, addresses, etc.) relating to items, dungeons, and locked doors, extracted from `z3-json-data`. See [the patches doc](../reference/engine/patches.md).
4. **Preset builder:** This prepares the built-in settings presets from the preset files under `data/presets`. It derives the skill presets with the help of the difficulty classifications in `data/tech_data.json` and `data/notable_data.json`.
5. **Link sprite builder:** This collects the community-made sprites in the [z3-sprites](https://github.com/blkerby/z3-sprites) repo, which is connected as a submodule, into a catalog for the CLI, and prepares separate files and a preview image for the frontend. See [Link sprites](../reference/link_sprites.md).

DELETE: The catalog builders can be manually invoked using the `catalog_builder` crate. DELETE: Normally this is unnecessary, because the Rust `build.rs` scripts take care of caching and rebuilding them, based on the configuration in `catalog-build.toml`. DELETE: This uses SHA-256 fingerprints of source code, configuration, and data inputs to invalidate stale catalogs. DRAFT: Bazel runs the catalog builders as needed when their code or data inputs change. DRAFT: To build only the catalogs, run `bazelisk build //tools/catalogs:all`. The catalogs use a binary format consisting of a small header and a Zstd-compressed `bincode-next` payload. Catalog consumers should always be using the same version of the catalog type as when it was built; built catalogs are not persisted beyond the local `build/` artifact directory. Therefore, their formats require no stability and may change at any time. 

### Vanilla tile mapping

The retiling catalog includes all the data from `ALTTPRetiling` needed by the randomizer and patcher. It includes custom palettes, custom 8x8 graphics, and area screen data for themes and edge variants.

A specific process is used to ensure that the retiling catalog builder can run without a ROM input, while avoiding embedding vanilla assets into the retiling catalog. It recognizes vanilla graphics, including recolored tiles, through a checked-in JSON fingerprint index (`tile_fingerprints.json`), built using the `build_tile_fingerprints` tool, which generates that index from a vanilla ROM; this only needed to be done once since the vanilla tiles never change. Each entry contains a SHA-256 hash of a tile's canonical form, organized by graphics sheet and tile offset. A tile is canonicalized as follows:

1. Consider the unflipped, horizontally flipped, vertically flipped, and both flipped orientations, in that order.
2. For each orientation, scan pixels from left to right, top to bottom. Assign consecutive canonical color indexes starting at zero as each distinct source color index first appears. Record the mapping from canonical indexes to source indexes for that orientation.
3. Choose the lexicographically smallest normalized 64-index array. Break ties using the orientation order above. Its mapping and flip flags belong to the chosen canonical form.

For every tile in `ALTTPRetiling`, the retiling catalog builder hashes the 64 canonical color-index bytes and looks up the SHA-256 digest in the fingerprint index. A match becomes a vanilla reference to a graphics sheet and tile offset, along with a mapping from canonical indexes to concrete palette indexes `$0-$F`, and the flips from the canonical orientation to the intended orientation. Any tile that does not match is represented with custom pixel data.

## Generator

The generator is a Rust library for creating a randomized game ("seed"). It takes a settings structure (parsed/resolved from settings JSON) as input, which allows the player to adjust many aspects of how the seed will be generated: the skills assumed of the player, how many copies of each items are placed, what items the player starts with, etc. 

When map randomization is enabled, the generator selects a layout from the map pool and chooses edge variants. If the resulting map fails the connectivity checks, the generator draws another layout. With the vanilla layout, the generator keeps the original area positions and connections. In either case, it places items to make the game beatable at the selected level of difficulty.

The generator shuffles dungeon prizes (pendants and crystals) and places keys before ordinary item placement. Each Small Key door requires a specific key, and the settings can restrict where each key may be placed. Placing keys early leaves the most freedom to satisfy these constraints. The generator also selects Great Fairy upgrades and places Maps and Compasses before the first wave.

The generator places the remaining items in waves. In each wave, it samples items from the remaining pool to fill the reachable empty locations. It accepts the sample if it makes at least one more item location reachable or if all locations are already reachable. Otherwise, it draws another sample. If it reaches the limit on attempted samples, the generator restarts placement with a new layout.

Placement is complete once every location is filled and reachable. The generator can then [adjust the placement](../reference/generation/placement.md#adjustment) to delay progression or drop unneeded items. Dropping an item can make locations that depend on it unreachable.

After any adjustments, a [progression analysis](../reference/generation/progression.md) identifies the items needed to reach the goal and the latest step at which each can be collected without blocking progression. This analysis forms the basis for the fortune-teller hints.

When seed generation succeeds, the end product is a seed JSON file, which records the generation settings, details of the randomized map (area placement coordinates, selected themes, and edge variants), item placements, and progression analysis.

### Generation settings

Within the randomizer, generation settings are one of the data structures most likely to evolve across versions. This creates a challenge because generation settings need to persist and be compatible across versions. This is the case because 1) generation settings may be saved in the browser in the form of custom presets, and 2) generation settings are persisted as part of the generated seed data, allowing users of the website to view the settings that a particular seed was generated with.

The randomizer [migrates settings](../reference/data-formats/settings.md#versioning-and-migration) to the latest representation. Tests check that changes to the settings have the required migrations. For saved seeds, migration preserves historical behavior as closely as possible. Custom presets saved in the browser inherit updated defaults while keeping the player's explicit choices.

## Patcher

The patcher is a Rust library for transforming a user-provided vanilla ROM into a randomized ROM. It runs in the browser (via WebAssembly) or natively through the CLI. Its core is a pure function that takes the vanilla ROM, seed data, retiling and patch catalogs, customization settings, and optionally a sprite to replace Link, and returns a randomized ROM. It has no filesystem, network, or system clock dependencies. It derives random choices deterministically from the seed metadata, so ROM construction is reproducible for a given build and inputs.

For browser patching, the backend filters the retiling catalog to include only the data needed for the selected seed. The CLI normally uses the full catalog. Both use the current build's retiling and patch catalogs, even when patching an older seed. As a result, the appearance of the tiling or the behavior of the game may change between builds, even though migration aims to preserve historical behavior.

To use the patcher, the user must supply their own copy of the vanilla ROM, and throughout the patching process this ROM does not leave their browser/machine.

## User interfaces

### CLI

The CLI is a native Rust binary that invokes the generator, patcher, or both according to its arguments. Each randomizer release comes with release builds of the CLI for various architectures, published as part of the GitHub release. The CLI is a self-contained executable that includes a bundled copy of the map pool and catalogs, so no installation is needed.

### Web backend

The web backend is a Rust service built on the Rust library. It loads the map pool and catalogs, connects to an object store for seed storage, and exposes an HTTP JSON API for generating and fetching seeds. It also serves the frontend as static data.

### Web frontend

The web frontend is the site served at [z3.maprando.com](https://z3.maprando.com). It is a SvelteKit application that lets players generate and share seeds, patch their ROMs, and explore interactive spoilers. It also includes general information about the randomizer and detailed information about its logic. The frontend bundles the patch and logic catalogs and uses the WebAssembly `browser` package to patch ROMs and compute spoiler routes interactively. It downloads a Link sprite only when a ROM is saved with it; a sprite file supplied by the player stays in their browser, like their ROM.

## Crate boundaries

This project intentionally uses many small internal crates to keep dependencies specific to each part of the project. For example, changes to a catalog builder's dependencies can invalidate its cache and trigger a rebuild, so we keep those dependencies to a minimum.
