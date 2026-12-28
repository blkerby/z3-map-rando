# ASM patches

Each patch `.asm` file is assembled into an independent IPS patch; `symbols.asm` is the separate symbol-export entry point. Keeping the patches independent preserves conflict detection when they are applied on the Rust side. `fastrom_base.ips` is exceptional as a base transformation which is applied first; other patches may overwrite its changes without triggering conflicts.

`symbols.inc` defines common symbols and interfaces shared by otherwise independent patches.

## ROM map

[The ROM map](../../../patches/rom_map/) records allocations in `bank_XX.json`, one entry per line in ascending order. Use inclusive six-digit SNES addresses in the upper half of banks `$80` through `$FF`. Split allocations at bank boundaries. Each entry has `start`, `end`, `writers` and an optional `description`. An empty writer list marks free space. Gaps are unaccounted for. Neither permits writes.

Writers are top-level ASM filenames (including for code in included files) or Rust patch context names. A range can authorize several writers. A write can cross adjacent ranges if every range authorizes the writer. Allocations may reserve unused capacity. The patcher's separate overlap check still rejects conflicting writes within one build. The FastROM base is exempt, and zero-filling the expanded ROM initializes the output buffer.

Query from the repository root with any of the following commands. Sizes are hexadecimal byte counts.

```sh
scripts/rom-map.py --bank A0 --free --min-size 0x100
scripts/rom-map.py --address A0A650
scripts/rom-map.py --range A0A600-A0A700
scripts/rom-map.py --file overworld_assets.asm
scripts/rom-map.py --writer "grid navigation"
```

The opt-in `check-rom-map` feature compiles the JSON into a sorted table of file offsets and writers. Run `cargo run --locked -p catalog_builder --features check-rom-map -- patches` to check all assembled IPS files without a vanilla ROM, including cached and optional patches. CI performs this check when building all catalogs. Run `scripts/check-seed-corpus.sh <vanilla-rom>` to also check Rust writes exercised by the seed corpus. The default browser build omits the table and checks.

## Patch catalog

`catalog_builder patches` bundles the individual IPS patches into `build/patch_catalog.bin`, together with the matching symbol manifest and item/location patching data extracted directly from `z3-json-data`. `all` includes this operation alongside logic and retiling catalog builds. Individual patches remain separate inside the catalog to preserve conflict detection and support optional patches and the initial `fastrom_base` transformation.

Application order, phases, and optional patch selection belong in patcher code, not catalog records. The patch builder reads `rooms/` and the grouped item sections in `items.json` directly to extract stable `(room_id, item_id)` location mappings, optional ROM addresses, and item receipt IDs. The randomizer's item records (`items` in `catalog-build.toml`) select which of these encodings the catalog keeps, keyed by `common_types::Item`, with vanilla receipt IDs for ordinary pickups (see [item mapping](../generation/item_mapping.md)). Prize encodings are derived from prize identity using the lookup below, and prize addresses are derived from the room's `dungeonId`. It does not consume the logic catalog. Builder modules share source-deserialization types and file readers in `catalog_builder::z3_json_data`. Omitted receipt-ID addresses produce empty offset lists unless this project's patch supplies an address, as it does for dungeon prizes and the Catfish/Zora gifts. Loose-key carriers receive their item in a table indexed by supertile. Small Keys, Big Keys, Maps, and Compasses do not use the per-kind encodings: each door, dungeon, and world has its own receipt ID (see [door-specific keys](../generation/keys.md#logic-and-game-representation)). The fixed flute-activation event is not a placement location. Specific capacity-upgrade receipts, the progressive boomerang, and the Triforce receipt are defined locally because they are not individual shared-data records.

`PatchCatalog.patches` is a plain `PatchIps` struct, with one `Ips` field per patch named after its ASM filename stem. Each `Ips` stores its diagnostic filename and complete payload bytes. During building, Serde deserializes the named patches into this struct through an in-memory JSON value. Required fields and `deny_unknown_fields` reject missing or extra patches. Adding or renaming a patch requires updating the struct; optional application stays in patcher code.

The runtime `patch_catalog` crate provides streaming writer and reader APIs using the [catalog envelope](../../overview/architecture.md#catalog-builders) and Zstd-compressed bincode payload. Packaging writes the catalog directly after invalidating its cache fingerprint. IPS bytes and symbols are read under the assembly cache lock so the catalog receives a consistent snapshot. The main CLI consumes this catalog for both saved-seed patching and combined generation/patching, using bundled bytes or `--patch-catalog`. IPS files are generated under `build/patches/`; neither IPS files nor separate Python builders are tracked in source control. The browser will obtain the artifact alongside the matching current WebAssembly patcher.

Always patch saved seeds with the latest patcher and its matching patch catalog, so bug fixes and new patch-time customization options apply to old seeds too. Saved seeds describe game content using stable identities, not patch addresses or symbols, and do not require a particular patch catalog version. See [seed data](../data-formats/seed-data.md#versioning-and-migration) for seed compatibility.

### Dungeon prize encodings

`z3-json-data` prize records supply `name`, `itemReceiptId`, and optional notes. The prize identity determines its pendant/crystal category and crystal number; ownership masks, falling-object subtypes, and map graphics are implementation details maintained in this project. The labels in the tables below describe derived values, not fields in the shared data.

| Prize name | Inventory mask | Map properties | Map tile | Number tile | Falling-prize ID |
|---|---|---|---|---|---|
| `PendantOfCourage` | `$04` | `$38` | `$60` | — | `$01` |
| `PendantOfWisdom` | `$01` | `$32` | `$60` | — | `$03` |
| `PendantOfPower` | `$02` | `$34` | `$60` | — | `$02` |
| `Crystal1` | `$02` | `$34` | `$64` | `$7F` | `$06` |
| `Crystal2` | `$10` | `$34` | `$64` | `$79` | `$06` |
| `Crystal3` | `$40` | `$34` | `$64` | `$6C` | `$06` |
| `Crystal4` | `$20` | `$34` | `$64` | `$6D` | `$06` |
| `Crystal5` | `$04` | `$34` | `$64` | `$6E` | `$06` |
| `Crystal6` | `$01` | `$34` | `$64` | `$6F` | `$06` |
| `Crystal7` | `$08` | `$34` | `$64` | `$7C` | `$06` |

These are vanilla Japanese 1.0 values. Inventory masks identify ownership bits in saved RAM `$7EF374` for pendants or `$7EF37A` for crystals; their order is not numerical crystal order. Map properties are the packed OBJ attribute byte, including palette, priority, flips, and graphics page. The map tile starts a 16x16 icon using tiles `n`, `n + 1`, `n + $10`, and `n + $11`. Number tiles contain the numerals displayed while crystal icons blink; pendants have no number tile. Falling-prize IDs index the vanilla spawning tables at SNES `$098B7C` and are distinct from item receipt IDs: `$01` selects receipt `$37`, `$03` selects `$38`, `$02` selects `$39`, and `$06` selects the shared crystal receipt `$20`.

### Dungeon prize address derivation

`z3-json-data` supplies each prize dungeon's raw vanilla `dungeonId` and the prize identity. It does not prescribe ROM table addresses or custom ASM layouts. This project derives the address of each dungeon's entry from its dungeon identity. All ROM offsets below refer to an unheadered Japanese 1.0 ROM; SNES addresses identify the original vanilla tables, whose FastROM mirrors have the same file offsets.

The dungeon ID is the even value stored in `$040C`, distinct from the logical room ID in `z3-json-data`. Let `i = dungeonId / 2`.

| Dungeon ID | Index `i` | Vanilla dungeon |
|---|---|---|
| `$00` | `$00` | Sewers |
| `$02` | `$01` | Hyrule Castle |
| `$04` | `$02` | Eastern Palace |
| `$06` | `$03` | Desert Palace |
| `$08` | `$04` | Agahnim's Tower |
| `$0A` | `$05` | Swamp Palace |
| `$0C` | `$06` | Palace of Darkness |
| `$0E` | `$07` | Misery Mire |
| `$10` | `$08` | Skull Woods |
| `$12` | `$09` | Ice Palace |
| `$14` | `$0A` | Tower of Hera |
| `$16` | `$0B` | Thieves' Town |
| `$18` | `$0C` | Turtle Rock |
| `$1A` | `$0D` | Ganon's Tower |

`$FF` denotes a cave rather than another dungeon ID. The vanilla prize-mask table at SNES `$02A09B` and falling-prize table at `$01C6FC` each have 13 entries, ending at Turtle Rock; neither contains an entry for Ganon's Tower. The Sewers, Hyrule Castle, and Agahnim's Tower entries do not award pendants or crystals. The ten prize locations therefore use these offsets:

| Prize value | ROM offset |
|---|---|
| `inventoryMask` | `0x1209B + i` |
| `fallingPrizeId` | `0xC6FC + i` |

Map marker order differs from dungeon-ID order. Let `s` be the marker slot in this table, and let `p` be the vanilla marker phase in `$7EF3C7`: `3` for the original Light World dungeon markers or `7` for the original Dark World dungeon markers. These refer to the dungeon's vanilla marker, independently of its randomized prize category.

| Marker slot `s` | Light World dungeon (`p = 3`) | Dark World dungeon (`p = 7`) |
|---|---|---|
| 0 | Eastern Palace | Palace of Darkness |
| 1 | Tower of Hera | Skull Woods |
| 2 | Desert Palace | Turtle Rock |
| 3 | — | Thieves' Town |
| 4 | — | Misery Mire |
| 5 | — | Ice Palace |
| 6 | — | Swamp Palace |

The vanilla icon tables begin at SNES `$0ABEF2`, with nine pairs of properties/tile bytes per marker slot. Vanilla's crystal-number table is at `$0AC527-$0AC52D`, ordered in reverse of the Dark World marker slots.

| Prize value | ROM offset |
|---|---|
| `mapIconProperties` | `0x53EF2 + 0x12 * s + 2 * p` |
| `mapIconTile` | `0x53EF3 + 0x12 * s + 2 * p` |
| `mapNumberTile` for an original crystal dungeon | `0x5452D - s` |

There is no independent vanilla crystal-number entry for each Light World dungeon, and no vanilla per-dungeon prize-type table. Vanilla checks choose pendant RAM `$7EF374` or crystal RAM `$7EF37A` from the current world. Arbitrary prize shuffling therefore also needs ASM hooks for category-dependent inventory checks, map marker collection checks, and crystal-number lookup; writing the vanilla table entries alone is insufficient.

#### Historical ALTTPR/SMZ3 layout

The former six-address prize lists in `z3-json-data` used this order: inventory mask, map properties, map tile, custom prize type, custom map-number tile, and falling-prize ID. The first three and last entries use the vanilla formulas above. The two custom entries use these expanded-ROM offsets in the earlier ALTTPR/SMZ3 layout:

| Custom value | ROM offset | Encoding |
|---|---|---|
| Prize type | `0x180050 + i` | `$00` for pendant, `$40` for crystal |
| Map-number tile | `0x18007C - 2 * s + w` | Assigned crystal's numeral tile; `w = 0` for an original Light World dungeon and `w = 1` for an original Dark World dungeon |

The world map uses the category and inventory mask for the assigned prize to hide collected prizes, and reads the interleaved number table for crystal markers. Pendant entries in that table contain unused `$69` placeholders. These are patch implementation details, not required shared-data conventions. Newer ALTTPR ASM reorganizes the marker and number tables, so its layouts must not be mixed with these formulas.

The vanilla encoding lookup above uses green pendant tile `$60` and crystal properties `$34`. ALTTPR/SMZ3's green pendant tile `$62` requires replacement map artwork with an asterisk; vanilla `$62` is the Master Sword image. Their red Crystals 5 and 6 use properties `$32`. Adopting either visual change belongs in this project's patching code and assets.

Crystal cutscene backdrop setup also needs all ten prize boss rooms. Vanilla searches only the seven original crystal rooms without an exit for an unmatched room, so crystals in Eastern, Desert, or Hera otherwise freeze before the maiden appears. `item_placements.asm` replaces this lookup, retaining the seven vanilla backdrop offsets and adding Eastern `$1658`, Desert `$1618`, and Hera `$0EBA`. Hera's offset accounts for its prize falling at the center of the full room rather than a quadrant center. The maiden's opening speech comes from a table indexed by the current dungeon ID divided by two. Each of the ten prize dungeons has its own speech.

Post-boss victory sequences also follow the assigned prize type rather than the vanilla boss-room group. This ensures crystals in Light World dungeons run the crystal sequence's palette-layout cleanup before returning outdoors; otherwise `$0ABD` remains set and the shield uses the wrong palette row. Pendants use the pendant sequence, and Agahnim's special exits branch before this selection.

### Symbol manifest

`patches/src/symbols.inc` defines the shared ASM interface. Use `%export_symbol(InternalName, exported_name, $Value)` for symbols consumed by Rust; this defines both `!InternalName` for ASM and the assigned label `export_exported_name` for Asar's symbol output. The exported name matches its Rust field directly, for example `%export_symbol(Map16TopLeft, map16_top_left, $A18000)`. Symbols shared only between ASM files retain ordinary `!Name = $Value` definitions. Routine labels and their address anchors need no extra export labels.

`patches/src/symbols.asm` includes the interface and is assembled independently with `--symbols=nocash`. It produces `build/patches/symbols.sym`, not an IPS patch. `catalog_builder patches` caches this file with the same dependency and assembler fingerprints as the patches, selects `export_` labels, and removes their prefix before importing them. Asar's symbol output retains 24 bits, so this interface is for addresses and small constants.

`PatchCatalog.symbols` is a plain `PatchSymbols` struct with Serde's `Deserialize` derive. The builder deserializes the unprefixed export map directly through an in-memory map adapter. Required fields reject missing exports, and `deny_unknown_fields` rejects unconsumed exports, establishing exact correspondence between the ASM exports and the serialized fields. Rust needs no separate name mappings or constructor macro. Exports cover Map16 graphical/property tables, flat-map data and pointer tables, background colors, area-record and event pointer tables, and asset storage addresses.

The builder packages the typed manifest alongside the assembled IPS bytes. The shared patcher uses these fields to place runtime data and construct pointers, and reads IPS payloads directly from `PatchIps`.


## Patch overview

### ROM and execution

- `rom_size.asm` declares the expanded 4 MiB ROM in the header.
- `fastrom_base.asm` mechanically converts vanilla ROM accesses to their FastROM mirrors
- `fastrom_extra.asm` enables FastROM and contains the related startup, NMI, title-screen timing, processor-bank, processor-flag, and credits-loading fixes that are not mechanical address conversions.

### Item receipts and graphics

The unified item receipt tables reserve 256 entries per property in bank `$B1`, starting at the exported `ItemReceiptTables` address `$B1A000`. The patcher copies the eight vanilla table prefixes from the verified input ROM, and ASM writes the Half Magic (`$4E`), capacity upgrade (`$51`, `$53`), bottle refill (`$B8`, `$B9`), and Nothing (`$5A`) entries. The initializer uses the receipt-table bank and reads mirrors of the vanilla dungeon-mask and bottle lookup data at matching bank-local offsets. Other constructors and receipt animation use their native data banks and access the expanded tables through long addresses.

Item graphics use a fixed 128-byte 4bpp ROM array at the exported `ItemGraphics` address `$B1AA00`, indexed by graphics ID. The patcher converts vanilla graphics IDs `$00-$38` from the input ROM, and ASM supplies custom artwork: Half Magic at `$39`, and bomb and arrow capacity upgrades at `$3A` and `$3B`, followed by transparent Nothing graphics at `$3C`. Both native item-loading entry points use the shared array loader, including animated rupee frames.

`Item::Nothing` encodes an empty ordinary location as receipt `$5A`, which chests accept. The shared grant hook returns without granting inventory or starting an item-receipt pose. Freestanding carriers suppress empty rewards; boss-heart suppression also sets the completion flag needed to release the dungeon prize. Empty Zora/Catfish gifts record their collection flags, and empty Grove/tablet rewards retain their source event flags.

The patcher encodes starting equipment, resources, shared-slot ownership, and ability flags in the 80-byte `$7EF340-$7EF38F` inventory image at `StartingState`, followed by the initial game-state byte (always 2, Zelda rescued). New-save initialization copies the inventory into the selected SRAM slot before its checksum is calculated, preserving the player name and unrelated save data. Uncle and Zelda progress updates advance the story stage monotonically.

### Ammo capacity

`capacity_upgrades.asm` follows ALTTPR's format, which trackers may read: `$7EF370`/`$7EF371` hold the bomb and arrow capacities directly instead of indexes into the vanilla `CapacityUpgrades` tables. New saves start with the settings' starting capacities, which the patcher encodes in the exported `StartingState` inventory block. The HUD refill, the bomb shop, and the shopkeeper's ammo items use these bytes directly. When the HUD refill raises the bomb count from zero, it refreshes the item icon so that bombs become equipped if no other Y item is, as every bomb source goes through the refill queue. Receipts `$51`/`$53` call `UpgradeCapacity`, which reads the seed-specific bomb or arrow amount from `CapacityUpgradeSizes`, adds it to capacity (capped at 99), and queues the same ammunition amount.

### Messages and Great Fairy ponds

The patch catalog compiles the [English script](../../../data/english_messages.json) into message bytes. For each missing rewrite it records the range to copy from the player's Japanese ROM. The patcher writes the stream in vanilla ID order at `$1C8000` and its 16-bit address table at `$AA9F40`. The game reads these addresses directly from ROM, so loading a save state from before an interaction uses the current script. The final table entry points just past the last message. The patcher replaces the text of the signs in `DIRECTION_SIGNS`, whose script entries are placeholders, with rows that each hold an arrow and a destination: Kakariko Village, Hyrule Castle, and Lake Hylia in the Light World, and Skull Woods, Turtle Rock, and Hype Cave in the Dark World. A sign omits the area it is in. Each arrow is the nearest of eight directions from the center of the sign's screen to the center of the destination's area in the seed's layout. The four heart-piece receipts use the script and its two-cell heart diagrams. [Message codes and layout](message_codes.md)

Dialogue uses eight-pixel cells and fits 19 characters per row. The patcher shifts the native digits, capitals, and small credits glyphs left one pixel and repacks the glyph data and masks with the [English font tiles](../../../data/english_font.2bpp). The patcher writes each glyph’s 16-bit offset from `$8E8000` into a 512-entry table at `$AA9B40`. The renderer reads the offsets directly from ROM so they match the font even after loading an older save state. The BG3 font built by `DecompressFontGFX` (credits, file select, name entry, and the Game Over menu) uses the same eight-pixel tiles unchanged. The font stores two stacked SNES 2bpp tiles per glyph. The glyphs in `ENGLISH_GLYPHS` are followed by the two halves of the 16-pixel wanted poster portrait (`$D2–$D3`), the Hylian symbols (`$DD–$DF`), the choice arrow (`$E4`), and the direction arrows (`$E0–$E3` and `$1F0–$1F3`). The question mark (`$C6`) and hyphen (`$C9`) retain their codes with eight-pixel artwork. The first 30 glyphs replace the Japanese glyphs of the first six hiragana rows of the name-entry grid (`$00–$04`, `$08–$0C`, `$10–$14`, `$18–$1C`, `$20–$24`, and `$28–$2C`), so every English character is a single byte, and the name-entry grid shows `a–z` followed by `+`, `:`, `;`, and `.` in order. Japanese text, including the messages still copied from the Japanese ROM and kana in player names, shows these letters in place of the replaced kana. [Vanilla message encoding and fonts](../vanilla/messages.md)

`messages.asm` resolves the destination-dependent start menus at `$0182–$0183` and the randomizer's custom IDs from `$0200` in bank `$AA`, including the generated wrong-key and dungeon item receipt messages, which the patcher writes with their own pointer table at `$AAA400`. File select and other labels drawn directly from menu graphics use their own tilemaps. The lower two-row choice uses the vanilla arrow messages, so its option labels start in column 4 (counting from zero).

`fairy_ponds.asm` replaces the Lake Hylia fairy's states with a free bottle exchange (see [fairies.md](../generation/fairies.md)). Its refill receipts `$B8` (fairy) and `$B9` (golden bee) fill the first empty bottle through the vanilla refill loop, which reads a relocated list including the golden bee. The Waterfall and Pyramid fairies each grant the upgrade placed in `FairyItems` once, recording it in `!EventFlags` bits `$08` and `$10`; the patcher writes their placed receipts like other item locations. Receipt `$5A` selects the closed message `$0223` and ends the interaction immediately.

The progressive bow receipt `$64`, matching ALTTPR, resolves to the Bow (`$0B`) or, with any bow owned, to the silver bow (`$3B`).

The progressive shield receipt `$5F` resolves from the ALTTPR-compatible `!HighestShield` (`$7EF422`), the highest shield level from non-shop sources, and raises it by one when granted. New saves set it to the starting shield. Shop purchases and Pikit thefts change only the held shield level (`$7EF35A`), so they never shift the progressive sequence. `item_inventory.asm` keeps shield receipts and a Pikit's returned shield from lowering the held shield, so a progressive shield below a bought one shows its own tier but leaves the bought shield in place.

### Overworld map and gameplay

- `great_fairy_magic.asm` makes the healing Great Fairies also refill magic.
- `mothula_sword.asm` gives L4 the same damage as L3 against Mothula: 8 HP for slashes/dashes, 4 HP for pokes, and zero for spins.
- `chest_game.asm` hides the Village of Outcasts chest game's item in one chest, saves opened chests in `$7EF488`, draws them open on later visits, offers another round when credits run out, and suppresses the winning item's receipt fanfare. The south exit checks the credits and item flag before showing a reminder once per payment or opened chest. The patcher picks the chest at random.
- `digging_game.asm` buries the Dark World digging game's item in one cell of the 16x8 field, spawning it when that cell is dug during a game, and selects the host's quadrant hint and post-win offer. An empty item is marked collected when its cell is dug. Until the item is collected, the field's other cells dug during a game are saved in `$7EF478`, one word per row, and the area's map load redraws them with the dynamic-tile dig replacement. The patcher picks the cell at random among those whose four quadrants all have the diggable property `$48` in the seed's themed Map16 data.
- `remove_talking_trees.asm` clears all nine Dark World talking-tree sprite placements. The room tiles supply the scenery and terrain collision at those positions.
- `shared_link_palette.asm` moves other sprites that share Link's OBJ palette to other palettes, so that [a custom sprite](../link_sprites.md) does not recolor them.
- `overworld_map_data.asm` replaces Map32 with flat, four-quadrant Map16 screen and overlay maps in WRAM.
- `overworld_map16_graphics.asm` expands Map16 graphical definitions to four banks and makes map construction, stripe generation, dynamic changes, and animated doors use them.
- `overworld_map16_properties.asm` gives each Map16 quadrant an independent property used by collision, terrain, hammer, and liftable-tile behavior.
- `overworld_dynamic_tiles.asm` resolves terrain, secret, door, and grave replacements from generated Map16 tables and draws arbitrary footprints. It also looks up secrets in each area's generated list.
- `overworld_entrances.asm` resolves ordinary entrances, pits, and special-area transitions from the current area's generated coordinate lists while preserving vanilla follower and Houlihan behavior, and opens generated wooden doors at those entrances. Ordinary entrances require Link to face up, except the Tavern back door, which requires him to face down.

Random choices made while patching, such as the chest game's chest and the digging game's cell, each request their own RNG from `PatchRandomness` under a unique key and use it only for that choice. The RNG is ChaCha8, seeded from the SHA-256 of the key joined with the seed's `generated_at` timestamp, so every build patches a seed alike, and adding a new choice leaves the others unchanged.

### Rendering and VRAM

- `bg3_tilemap.asm` uses a 32-by-32 gameplay BG3 tilemap and handles the file select exception, menu and HUD row streaming, and credits wrapping.
- `quickswap.asm` implements Classic shoulder cycling. The alternative `grid_quickswap.asm` routes face buttons to a separate cursor before gameplay dispatch, testing each direction and the activating shoulders with button masks the patcher writes from the button bindings, and uploads [the live item grid](vram.md) during NMI. If NMI closes Grid, it queues the selected slot for the next main-loop dispatch so the HUD refresh runs outside NMI. Both use the shared-slot checks in `item_menu_toggle.asm`.
- `instant_pause_menu.asm` optionally skips scrolling between the HUD and item menu and shortens the menu opening and closing sounds (SFX3.11 and SFX3.12, also used by the bomb shop guy).
- `instant_bottle_submenu.asm` optionally draws or restores the bottle panel in the same frame that the item menu requests it. It wraps the item menu state dispatcher inside the hook of `instant_pause_menu.asm`, so the two patches combine.
- `cycle_through_bottles.asm` routes bottle submenu movement through the item grid and uses Y to advance through owned bottles.
- `allow_diagonal_movement.asm` lets the cursor respond to a new direction while another is held and processes simultaneous presses vertically first, then horizontally. The Allow diagonal movement setting controls this patch independently of Instant pause menu.
- `navigate_empty_slots.asm` remembers an empty selection in `$7ECCA0` while gameplay sees zero in both the menu slot `$0202` and equipped item ID `$0303`. This keeps direct slot checks such as the Desert Palace Book check from treating an empty slot as an equipped item. Inventory refreshes remember the equipped slot when its item is used up, and equip the remembered slot once it is owned. It shares two 20-byte horizontal destination tables with Grid quickswap. The patcher rotates the slot numbers by one in each direction, either across all 20 slots or within each row of five for Straight horizontal wrap.
- `overworld_bg_tilemaps.asm` owns the 64-by-32 BG1 and BG2 tilemaps, including bulk rendering, scrolling edges, dynamic Map16 writes, overlays, rain, credits, and transition rendering. Mirror, whirlpool, and transition margins remain here because they are part of streamed tilemap ownership.
- `mirror_bg1_hdma.asm` supplies the mirror-warp BG1 HDMA table that preserves parallax through the wave and dewave phases.
- `nmi_optimize.asm` contains NMI PPU and joypad optimizations, arbitrary DMA, unsafe-HUD suppression, and one-shot OAM suppression.
- `overworld_vram.asm` owns VRAM layouts: overworld selection and clearing, BG register setup, HUD relocation, module-15 layout switching, legacy upload rebasing, interior restoration, and credits and Triforce tilemap setup.
- `overworld_bg_color.asm` selects generated overworld backdrop colors during normal loading, cached restoration, and scrolling transitions.
- `overworld_lightning.asm` disables vanilla Dark Mountain lightning, including its thunder and Ganon's Tower and Turtle Rock palette effects.
- `reduced_rain_noise.asm` optionally lowers the volume of the rain ambience, its thunder, and earthquake rumbles.

### Generated overworld assets

- `overworld_assets.asm` resolves area records and owns palette and graphics loading, forced-blank batches, active-display queues, NMI character lists, generated palette ownership, area-dependent sprites, source-specific transition schedules, special-effect asset phases, and sprite-cache seeding.
- `overworld_animations.asm` activates generated animation tracks and manages their frames, phases, hold times, descriptors, and NMI scheduling. Vanilla dungeon animation remains unchanged.
