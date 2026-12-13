# Instant pause menu and overworld character allocation

Give the HUD and item menu separate screens in a 32×64 BG3 tilemap. Keep 896 overworld BG1/BG2 character slots so future themes have room to grow. First support opening and closing the menu without scrolling. Design the display path so a later mode can keep gameplay running while the inventory is open.

## 1. Allocate static characters independently

Start in [allocation.rs](../../crates/patcher/src/retiling/allocation.rs). Keep stable slots for each palette and tile pair across the seed. Keep animated groups aligned to 16-character rows so the existing animation transfers remain usable. Reserve character `$037F` for transparency in the proposed layout.

1. Build a conflict graph using bitsets. Give every character in an area a distinct slot. Start with full coexistence across connected areas as a baseline. Allocate animated rows first, then use deterministic descending-degree greedy coloring for static tiles.
2. For ordinary BG2 placements, record each tile's minimum distance from each edge of its area. Derive the shared edge from actual room positions and sizes in each world. Keep full coexistence for BG1, rain, overlays, cutscenes, dynamic tile dependencies, animations and transitions without a known shared edge. If a tile also has an unrestricted use in the area, that use takes precedence.
3. For each connected pair, add a conflict if the gap between the nearest tile edges across the border is less than the viewport extent plus 128 pixels. Measure edge to edge, including partially visible tiles. This gives thresholds of 384 pixels horizontally and 352 vertically. Use the union of conflicts across all occurrences and connections.
4. Recheck slot counts and patching time on saved and newly generated layouts. Compare with full coexistence on the same inputs. Keep the existing ROM output path until the transfer code can handle different characters sharing a row.

In a temporary benchmark of 482 randomized layouts, the peak with animated rows preserved fell from 663 slots under full coexistence to 522 with a 128-pixel margin. The 30 vanilla layouts used 435 slots with that margin. The native release prototype took about 5.3 ms per allocation versus 33.3 ms for the current allocator across 100 random seeds. These measurements exclude transfer planning and browser execution. Repeat the measurements as themes are added.

## 2. Schedule character transfers during scrolling

Prove the transfers fit before relying on visibility-based slot reuse. The [asset bundle](../../crates/patcher/src/asset_bundle.rs) currently uploads entire 512-byte rows. Uploading an incoming row could overwrite unrelated outgoing tiles that are still visible.

1. Build a schedule for each directed crossing using the source and destination slot contents. Check whether a destination and direction identify the source unambiguously, especially along multi-screen edges. Where several sources share an entry, use a schedule safe for all of them or distinguish the crossing at runtime.
2. Skip unchanged characters. For each write, find the first safe VBlank after the outgoing tile's last visible frame and the last safe VBlank before the incoming tile appears. Use the actual camera positions and NMI order for both directions of the 32-frame horizontal and 28-frame vertical scrolls. Include the first visible frame and the handoff to ordinary movement. A tile needed later in the destination must still be loaded by the handoff.
3. Schedule all transfers within the existing scrolling frames whenever possible. Pre-scroll and post-scroll batches add lag, so use them only if no scrolling-only schedule can meet the visibility windows within the per-frame transfer budget. Minimize the number of added frames in those cases.
   - Try eligible writes in earliest-deadline order. If that fails, check whether reordering or splitting batches can meet the deadlines before adding frames. A missed deadline in the first attempt alone does not establish that lag is unavoidable.
   - Coalesce adjacent slots when their transfer windows overlap and their ROM data is contiguous within a bank. Extend the VRAM descriptors and their ASM readers to support variable destinations and lengths. Preserve full reloads, sprite graphics, palettes and animation initialization. Check ROM usage as payloads and schedules are interned.
4. Measure per-frame cost including descriptor setup, OAM, palette work and concurrent BG map streaming. The current 128-unit batch limit assumes row transfers. Verify it against Mesen timings for fragmented transfers. Report the crossing and frame of any missed deadline during evaluation. Resolve the cause before enabling slot reuse.
5. If fragmentation is costly, try permuting slots after coloring. Group slots with similar sets of directional uploads, keeping animation rows intact. Compare actual descriptor counts, worst-frame time, ROM usage and patching time before adopting the extra optimization.

Retire `--transition-asset-phase` when the scheduler takes over transfer timing. Forcing every transfer into one phase can violate visibility windows. Remove the CLI flag, both `TransitionAssetPhase` enums and the corresponding `PatchSettings` field. Update the browser and seed corpus callers, the [CLI reference](../reference/cli.md) and the [asset loading reference](../reference/engine/overworld_assets.md).

## 3. Expand BG3 to 32×64

Use the following VRAM word addresses. Keep the existing overworld BG1/BG2 tilemaps, OBJ graphics and BG3 character graphics in place. See the [gameplay VRAM layout](../reference/engine/vram.md).

| Layout | HUD screen | Menu screen | BG3SC |
| --- | --- | --- | --- |
| Overworld | `$3800–$3BFF` | `$3C00–$3FFF` | `$3A` |
| Dungeon | `$6000–$63FF` | `$6400–$67FF` | `$62` |

1. Limit overworld character uploads and clears to `$0000–$37FF` (56 rows). Update the transparent tile in both the patcher and ASM, including BG1 fills. Verify full reloads leave both BG3 screens intact.
2. Update [overworld_vram.asm](../../patches/src/overworld_vram.asm) and [bg3_tilemap.asm](../../patches/src/bg3_tilemap.asm) together. Route HUD and menu writes to their respective screens. Replace the gameplay BG3 row streamer with native vertical scrolling for the animated option. Check the separate file-select, map, message, intro and credits paths before removing any shared code or RAM reservations.
3. Verify the original scrolling menu first. Check transitions between layouts, mirror and portal travel, dungeon maps, rain, overlays, animated tiles and rapid backtracking. Update the ROM and RAM maps alongside the hooks.

## 4. Make the main menu instant

1. Prepare the menu offscreen and switch BG3 to the final open or closed scroll position in one VBlank. Preserve the existing screen alignment, item selection, sounds, shared-slot toggles and HUD refresh. Leave the bottle submenu's own animation unchanged pending a separate decision.
2. Keep the menu image current without rebuilding it on Start. Give it storage independent of the gameplay stripe and DMA lists at `$1000` and `$1100`. Populate it during loading and update changed inventory, equipment, progress and cursor regions. Check item collection immediately followed by Start, and returning to gameplay with a newly equipped item.
3. Measure Start-to-display latency, input readiness, VBlank completion and missed gameplay frames separately. Compare with the same gameplay inputs without opening the menu. A 2 KiB upload took about 12.8 of 37 VBlank scanlines in Mesen, while a busy overworld frame left only 6.9. Clearing and drawing the menu also consumed about 99 scanlines of CPU time. Avoid both costs on the switching frame.
4. Once the behavior is verified, expose the option as a ROM customization, proposed off by default. Follow the [settings migration rules](../reference/data-formats/settings.md#versioning-and-migration), update the customization UI and presets, and add the player-facing changelog entry. Document the final layout and [asset loading](../reference/engine/overworld_assets.md) in the engine reference.

## Later work

Continuing gameplay with the inventory open requires a separate decision about controller input, item activation, damage and transitions that take over BG3. Keep the normal pause behavior for the instant-menu option. Reuse the independent display and update paths when those gameplay rules are settled.
