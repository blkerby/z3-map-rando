# Grid quickswap

Make Quickswap a choice under Item selection. Off disables quickswap, Classic preserves the existing controls, and Grid shows the item menu while either shoulder is held. The last shoulder release hides it. Gameplay continues throughout. Start retains the regular pause menu and its independent speed setting.

Use the full inventory artwork first. Defer the transparent background and removal of the other windows. The opaque menu will obscure Link and nearby hazards while the world is active, so test how usable it is early.

## 1. Prove instant display during gameplay

- Prototype the display path in a separate Grid patch. Measure the cost of drawing and clearing just the grid below the HUD on the [shared 32×32 BG3 tilemap](../reference/engine/vram.md) in both gameplay layouts.
- Keep a separate menu image in WRAM. Audit the drawing routines for writes to gameplay stripe buffers, scratch RAM, equipment and interface state. Reuse drawing logic where safe. Leave the paused interface dispatcher and the normal gameplay graphics uploads alone.
- Check how loading, the ordinary pause menu, messages and other BG3 users affect the shared tilemap. Keep the HUD current and make the grid available on the first eligible input frame.
- Measure a static overlay first, then updates for the cursor, shared items and bottle panel. Upload only changed regions during gameplay. The measured dungeon frame used about 25 of 37 VBlank lines. Adding a full 2 KiB menu upload would cost about 13 more, even before occasional palette and stripe transfers. Check main-thread time as well as NMI time. If the full menu cannot fit, evaluate bringing the smaller grid forward before adding scheduling complexity.

## 2. Route controls and select items

- Use normal dungeon and overworld control eligibility. Read held shoulders for visibility and new presses for the shared-slot action. Pressing the second shoulder switches Mushroom/Powder or Shovel/Flute once on the highlighted slot. Reuse the ownership and digging checks in `ToggleSharedItem`. Releasing just one shoulder keeps Grid open.
- Map X up, B down, Y left and A right. Route both held and newly pressed face inputs before gameplay consumes them. Keep D-pad movement intact. Check the opening and release frames for leaked actions, including buttons held across either boundary.
- Keep a separate cursor and pending selection. Audit uses of the equipped slot, active item and inventory selectors during ongoing actions. Avoid temporarily exposing a blank slot or a different item to gameplay. Recheck ownership at commit if an item was consumed or replaced while the menu was open. Refresh the HUD using the normal equip path.
- Reuse the normal cursor movement rules where possible, including bottle navigation. Replace the Y hint on shared slots in Grid since Y moves left. Keep the normal pause menu unchanged.
- Check loss of control on damage, room changes, messages, death, cutscenes and Start. Return BG3 and input to the owning mode before it runs. Avoid restoring stale inventory over gameplay changes.

### Proposed behavior to confirm

- Equip on last shoulder release. Preview shared-item and bottle changes locally until then. Releasing on an empty slot keeps the original equipment. Cancel pending changes on a forced interruption.
- Follow Navigate empty slots and Allow diagonal movement. Use the bottle submenu for bottle selection. Reserve the shoulder chord for the two shared slots.
- Count pressing both shoulders on the same frame as one toggle. Suppress face buttons still held on exit until released to prevent accidental item use, sword swings or dashes. Test the effect on actions already in progress.

## 3. Integrate settings and patch selection

- Keep the `quickswap` key and use `off`, `classic` and `grid` in the schema, Rust settings and default preset. Keep Off as the default. Append a [value migration](../reference/data-formats/settings.md#versioning-and-migration) mapping false to Off and true to Classic after the historical missing-value rule. Verify sparse documents, resolved customization files and browser imports.
- Register Grid in the patch catalog. Apply exactly one quickswap patch for Classic or Grid and neither for Off. Record ROM and WRAM allocations in the ROM map.
- Update the choice control, Item selection help, gameplay reference and Unreleased changelog. Mark player-facing and hand-maintained edits for review.

## 4. Verify before shipping

- In Mesen, compare identical dungeon and overworld scenes with Grid off, hidden, opening, moving and closing. Verify the first eligible frame after loads and pause, same-frame response to input, continued movement and world simulation, no missed frames, no late PPU writes and no lost gameplay transfers. Include busy frames with animation, palettes and tile changes.
- Exercise shoulder handoffs and repeated taps, simultaneous inputs, held face buttons, all navigation option combinations, empty inventories, missing bottles, shared slots and item changes while moving or using an item. Check fake flute and fake powder behavior against existing gameplay. Verify interruption and recovery with a shoulder still held.
- Check Off and Classic against existing behavior, including Classic bottle cycling. Run the seed corpus and frontend checks. Remove temporary verification scripts and move lasting implementation details into the relevant reference docs or patch comments.
