# Overworld sprite palettes

Deferred investigation. Incoming sprites should scroll into view already visible with correct graphics and colors. Keep outgoing sprites visible as long as their art remains valid. If the two requirements conflict, an outgoing sprite may disappear early. The [palette inventory](overworld_sprite_inventory.md) records the underlying colors, users, evidence and remaining gaps.

## Option 1. Hide only conflicting outgoing sprites

Try this first if an occasional early disappearance is acceptable. Keep the current tile and palette assignments. For example, if an incoming enemy needs a different sheet halfway through a scroll, let the outgoing enemy draw normally until the first displayed frame using the replacement tiles. From that frame onward, omit the outgoing enemy, including its shadow and weapon. Leave unrelated sprites alone. If it has already scrolled out of view, there is no visible change.

- **Identify the source objects.** At the start of the crossing, before the first conflicting write, record the occupied source sprite slots. In phase $04, [ReloadOverworldSprites](../../jpdasm/bank_09.asm#L13963) skips the call to DisableAllEntities and activates nearby destination sprites. Clear the source mark whenever a slot is freed or reassigned, including [destination activation](../../jpdasm/bank_09.asm#L14568) and dynamic spawns. A slot number or sprite type alone cannot distinguish two instances. Check spawned children separately.
- **Choose the cutoff.** For each directed crossing, compare the tiles and palette entries a source object can draw with what each upload will change. A conservative first pass can use the union of its animation frames. Identical replacements are safe. Hide the whole object on the first frame a changed tile or color would make it draw incorrectly, whichever comes first. Match the OAM submission to the VRAM and displayed CGRAM updates in the same VBlank. Keep it hidden until normal removal so it cannot flash back during ease-off.
- **Limit the change to drawing.** Suppress the object's OAM output while preserving normal updates, cleanup, slot allocation and spawn bookkeeping. Verify that an invisible enemy cannot hurt or block Link when control resumes. Exclude Link, followers, carried objects and persistent effects from the ordinary enemy rule. Check them separately before applying this approach to a crossing.
- **Meet the incoming deadline.** Destination graphics and colors must be resident by the first frame any part of the sprite enters the viewport. The [current scheduler](../../crates/patcher/src/asset_bundle.rs#L440) fits sprite rows into space left after background transfers and checks completion by the end of scrolling. That alone does not guarantee first visibility. Check near-edge spawns first and prioritize their rows if needed. Hiding the source cannot fix a late destination upload. Flag any missed deadline for separate handling.

Measure how often an outgoing object actually disappears on camera, how many frames it loses and how close it is to Link. Test both directions, immediate edge spawns, a reused slot of the same type, multi-part enemies and phase $07 cleanup. Require zero missing or corrupt incoming frames. The capacity counts below assume every potential outgoing user must coexist with the destination. They cannot predict visible disappearances. If early disappearances are rare and unobtrusive, stop here. Otherwise target the most noticeable cases with delayed writes or a small remap.

## Option 2. Share colors with one fixed remap

Try a fixed assignment for a few species before considering a general allocator. Keep the four graphics slots, OAM tile numbers, shared art and upload order intact. Leave a tile alone if another user needs incompatible indices. Count the unresolved crossings again before doing more work.

OBJ graphics already occupy 32 bytes per 8×8 character. [The importer](../../crates/patcher/src/import.rs#L1079) expands vanilla 3bpp indices into either 1–7 or 9–15. Only zero is transparent. The [background encoder](../../crates/patcher/src/retiling/graphics.rs#L73) shows how to substitute indices before encoding. A fixed 4bpp remap has no extra per-tile VRAM or transfer cost. Distinct encoded variants could still increase ROM size and scheduled uploads if they lose row sharing.

The five lower halves P0–P4 have 25 distinct colors in the Light World and 26 in the Dark World across 35 entries. Most rows include white $7FFF and gray $14A5. P3 and P4 also share $1596 and $369E at positions 3 and 4. The patched Hoarder body uses only 1, 3, 4 and 5. Rain and color math can still distinguish P3 and P4. One OBJ selects one row, so sharing across rows alone saves no space.

### Fit auxiliary palette $03 into P3

P3 already has three of the seven colors in both worlds. Its upper seven entries are all $14A5. The bomb fuse flashes through all rows using 9, B, C and D. Keep those four gray and every lower entry unchanged. The [bomb draw code](../../jpdasm/bank_08.asm#L6350) selects the palette and [the explosion renderer](../../jpdasm/bank_08.asm#L8187) applies it.

| Old pixel index | 1 | 2 | 3 | 4 | 5 | 6 | 7 |
|---|---|---|---|---|---|---|---|
| Color in $03 | 7FFF | 237E | 1175 | 369E | 14A5 | 1B71 | 1E60 |
| New P3 index | 1 | 8 | A | 4 | 5 | E | F |
| Source | existing | new | new | existing | existing | new | new |

Use this one mapping throughout the overworld. Install the four new colors after the main sprite palette load and restore them on paths which rebuild or swap P3. Change the OAM palette only for the relevant parts of a sprite. A shadow, weapon or projectile can select a different row. Preserve $1175 exactly despite its resemblance to $1596.

1. Start with Crab on sheet $0C. Its sampled body tiles $18E–$18F, $19E–$19F, $1AE–$1AF and $1BE–$1BF did not overlap a different palette user in the placement samples. Check every pose before changing the sheet. Buzzblob on sheet $11 needs just 1, 5, E and F in its normal form, but its electric flash and Cukeman transformation use the same art with other rows. Defer Buzzblob if preserving those effects would complicate the change.
2. Skip green Zirro. In $73 and $75, green and blue Zirros share 24 sampled body tiles on sheet $1B, using all seven indices on P5 and P4 respectively. Leave mixed guard sheets alone initially. Blue and green guards both reference tiles in $140–$17F. Changing a shared tile for green guards can break blue or red guards. Only extend the remap to a sheet if all users agree, including the guard emerging from a bush. A fixed per-sheet exception is easier to check than per-crossing tile variants.
3. Re-evaluate the pressure on P5 and P6. If useful, try swapping whole lower halves with corresponding OAM changes per area and progress state. Keep the assignment stable regardless of entry edge. Preserve retained slots and special effects. A palette that no longer has any consumers need not be overwritten while scrolling.
4. For residual conflicts, investigate delaying individual destination loads until the outgoing users are gone. P0 is another possibility in selected areas. Its ordinary users include the lumberjack tree, boulders, desert statues, talking trees, tablets and Flute Boy's statue. Do not assume P0 is available based only on the enemy list.

A joint graphics and palette allocator would only be worth revisiting if simpler measures leave a material problem. The estimates below do not require one to be built.

## Capacity estimates

The sample used vanilla and five saved layouts, QM6D99R9H, TPVTVN9Yv, ZnfL6zyFj, pwCxZVFXM and sKcs88cD9. Count each direction and each of Light World after rescue, Light World after Agahnim and Dark World separately. Exclude pre-rescue rain and special maps. Assume every source enemy can be visible. Include destination spawns within 256 horizontal or 224 vertical pixels of the entering edge plus 32 pixels, anywhere along that edge. This ignores the precise entrance, movement, activation, camera easing and late spawns.

The original enemy model has 266 vanilla directions with no demand above two groups. The randomized sample has 1,634 directions. After accounting for the existing [Hoarder patch](../../patches/src/shared_link_palette.asm#L39), 387 need zero groups, 627 need one, 522 need two, 90 need three and 8 need four. The earlier vanilla Hoarder assumption gave 105 over capacity instead of 98.

### With no allocator

Keep every remaining P5/P6 user in its existing row and at its current pixel indices. Count a conflict only when both sides require different colors at the same position in the same row. This assumes writes to entries that only the source needs can be deferred. These are simultaneous color requirements, not a count of glitches in the current build.

| Fixed change | Enemy model conflicts | Expanded sample conflicts |
|---|---:|---:|
| None | 164 | 218 |
| Crab only | 152 | 206 |
| Crab and normal Buzzblob | 109 | 165 |
| Also green Zirro, hypothetical | 109 | 165 |

The Zirro remap offers no further gain here even before accounting for tile sharing. The Crab-only change addresses 12 cases. Compare that small gain against the cost of hooking the draw path and maintaining the palette across reloads.

### If remaining groups can change rows

| Assumption | Enemy model over capacity | Expanded sample over capacity |
|---|---:|---:|
| Two lower halves, original pixel indices | 98 | 139 |
| Fixed P3 mapping for Crab only | 84 | 120 |
| Fixed P3 mapping for Crab and normal Buzzblob | 54 | 91 |
| Fixed P3 mapping for Buzzblob, Crab and green Zirro only | 36 | 73 |
| Also move green guards and green bush guard bodies | 18 | 41 |
| Also move lumberjacks, Light World Flute Boy and Kakariko kid | 18 | 27 |
| Previous row plus free reindexing within P5 and P6 lower halves | 6 | 15 |
| Repack P5 and P6 alone, seven entries each | 79 | 113 |
| Repack P5 and P6 with index 8, eight entries each | 59 | 94 |
| Eight each plus P3 lower colors and three new entries | 41 | 63 |
| Eight each plus P3 lower colors and four new entries | 5 | 12 |
| Eight each plus P3 lower colors and five new entries | 2 | 4 |
| Eight each plus P3 lower colors and seven new entries | 0 | 0 |

The last six rows are independent packing experiments. They do not assume the fixed $03 assignment. The five misses in the original four-entry experiment all belong to QM6D99R9H, on $00 ↔ $1E and $30 ↔ $34. The expanded sample shows why these two edges alone would be an insufficient test.

### How to interpret the counts

For each side, union the colors required by the selected sprites on each auxiliary half separately. Keep each resulting group in one row. For original indices, two groups can share a row if every index in common has the same word. For reindexing, count the distinct words still needed after subtracting colors already in that row. Try all row assignments for the at most four groups. P5 equipment and P6 environment remain reserved, with exact matches in the P6 environment allowed. Fixed-remap cases remove only the chosen P5 users from the groups. Only the second table allows a fresh assignment of remaining groups per direction. They measure capacity, without proving a consistent assignment over the map, safe timing or compatibility of shared tiles.

The original P5 list was 01, 0D, 27, 42, 47, 51, 58, A8. P6 used 08, 0A, 0F, 19, 46, 47, 4C, 51, AA, C4, CF, D0. All masks were 1234567 except 0D at 1567, 08/0A/0F at 12345, 46 at 125 and 4C at 12567. The exposed bush guard archer accounts for the second use of 47. The trial conservatively charged its entire P6 group even though the sampled bow only used 125. For FF the trial assumed $03 for inherited green guard colors. Actual contents depend on load history.

The expanded sensitivity check changes Dark World 08 to 234567 and charges full groups for additional users. P5 gains 2C, Light World 2E, 3C, B9, C0 and D5. P6 gains 34, 36, C5 spawning a Poe and D5. Changing only the Octorok mask takes the three-entry result from 41 to 43. The expanded sample includes conditional NPCs even if their event never occurs. Neither model counts every transient user in the inventory. In particular, Octorok stones and Octoballoon children can add indices 6 and 7 to a parent mask. Recheck the counts with active children before relying on a sparse mask.

### Checks before implementation

- Trace which frames still draw outgoing sprites and when incoming objects first enter OAM through the scroll and ease-off. Verify that palette writes, including the copy to the displayed mirror, respect both lifetimes. See [transition phases](../reference/vanilla/game_modules.md#L143) and [asset scheduling](../reference/engine/overworld_assets.md#L79).
- Check all uses of P3 indices 8, A, E and F, including flashes of other objects and selection of other rows by remapped objects. Preserving the bomb alone does not prove visual equivalence. Test damage, Armos, the Super Bomb, rain, grove fades, medallions, mirror travel, items, maps and dungeon return.
- Compare emitted OAM, resident tile pixels and displayed CGRAM frame by frame. Include inherited slots, both directions, all progress states and custom Link sprites. Decide separately whether any changed flash colors would be acceptable. No color approximation or extra tile copies are assumed.
