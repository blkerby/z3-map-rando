# Randomize loose keys

A boolean generation setting, **Randomize loose keys** (default off), turns the 36 loose-key locations into ordinary dungeon locations. Their keys join the movable keys of their dungeon, so the ordinary location count and item pool are unchanged. Under Simple the setting has no effect, and the frontend shows a warning when both are selected.

## Vanilla carriers

Every loose key is carried by one of two sprites, and both record collection in room flag `$0403` bit `$40` or `$20`, selected by a per-room key index (`$0CBA`, assigned from the counter `$0B9B`). Each supertile has at most one loose key, so the existing per-supertile tables suffice.

- **Absorbable key sprites `$E4` (Small Key) and `$E5` (Big Key).** Standing keys (Hera basement cage) are listed in the room's sprite data. Pot and block keys come from underworld secrets through `SpawnSecret`, which runs `SpritePrep_SmallKey`. Enemy drops are flagged by a `$FE`/`$FD` marker in the sprite list that sets the preceding enemy's `$0CBA` to 1 or 2; on death, `PrepareEnemyDrop` turns the enemy into `$E4` or `$E5` (this covers Zelda's prison guard). Both types share one main routine, `Sprite_E4_SmallKey` at `$06D03A`, which despawns the sprite if its room flag is set, then draws with `SpriteDraw_Absorbable` and runs the shared `Absorbable` physics. `GetAbsorbedAsItem` dispatches to `Absorb_SmallKey` (increment key count) or `Absorb_BigKey` (receipt `$32`), and both finish in `Absorb_FlagKey`, which sets the room flag and the sprite's death flag.
- **Bonk keys (Desert and Ganon's Tower torches).** Subtype 1 of the bonk-item sprite, beside the Book of Mudora. `BonkKey` draws with `SpriteDraw_ThinAndTall_long` at `$05FC04`, and `BonkKey_GrantKey` at `$05FC7E` increments the key count, sets the room flag, and plays the key sound.

Today the two key-count increments are hooked by `CollectLooseKey` in `paired_keys.asm` to record the door from `!LooseKeyDoors[supertile]` and show the key message without a receipt pose.

## ROM design

One table of assigned receipt IDs, `!LooseItems`, indexed by supertile, describes every loose location in every key mode. The patcher always fills it, so the ROM does not know the setting. Keys use the same receipts as chest keys: `$24` with the door index from `!LooseKeyDoors` passed through `!KeyReceipt`, or `$32` for the Big Key. All loose carriers grant through the receipt path (`$87999D`, which `GrantAssignedItem` already routes for keys, progressive items, and `Nothing`), so loose keys now show the receipt pose like chest keys.

- **Absorbable sprites.** Rewrite the 24 bytes of `Sprite_E4_SmallKey` (`$06D03A-$06D051`) in place: a long call that sets carry when the room flag is set or the assigned item is `Nothing` (despawn and return), then the native ripple and `SpriteDraw_Absorbable`, then a long call that replaces the body OBJ with the assigned artwork using the existing `DrawSharedPickup` (dynamic item slot `$24`), then `BRA Absorbable`. Change the `$E4` entry of the absorbable shape table (`$06D221`) from 8x16 to 16x16 so both key types produce the single 16x16 OBJ that `WritePickupBody` expects. Route both `Absorb_SmallKey` and `Absorb_BigKey` through one long call that loads the assigned item, sets `!KeyReceipt` when it is a Small Key, and grants it, then continues into `Absorb_FlagKey`.
- **Bonk keys.** Hook the draw call at `$05FC04` like `DrawBookItem`: despawn on `Nothing`, otherwise draw a single 16x16 OBJ and apply `DrawSharedPickup`. Replace the key-count increment in `BonkKey_GrantKey` with the same grant call; the native room-flag write remains.
- **Shared artwork slot.** Loose carriers draw from the dynamic item slot `$24`, which item receipts also use. Unlike the vanilla pickups this slot serves, a loose item can be on screen during another item's receipt (a chest in the same room, or an enemy drop left on the floor). Drawing it then would reload its artwork into the slot and replace the receipt's image. Both loose drawers therefore skip drawing while an item receipt is in progress, so the item disappears briefly and reloads its artwork when it reappears. Vanilla's 8x16 Small Key tiles (`$6B/$7B`) are too narrow for most items, and their neighbors hold other absorbables; a dedicated 16x16 slot, like the heart-piece slot `$E0/$F0`, would need characters free in every loose-carrier room's sprite sets.
- **Removed:** `CollectLooseKey` and its two hooks in `paired_keys.asm`. `LoadBigKeyGraphics` can stay; its graphics load already invalidates the pickup preview cache.

`!LooseItems` takes 256 bytes of free space in bank `$B0` beside `!LooseKeyDoors`. The catalog builder's patch data gives each loose location the address `!LooseItems + supertile` instead of clearing its ROM addresses, replacing the ALTTPR addresses `$180160-$180162` recorded for the torch and cage keys.

### Points to verify in game

- Horizontal alignment of the 16x16 image where vanilla drew an 8x16 key (standing key, pot keys, torch keys); a 4-pixel offset may be needed.
- Which state reliably marks an item receipt in progress, for hiding loose items. Link's general freeze flag also covers dialogs; an active receipt ancilla (`$22`) is a more specific candidate.
- The key pickup sound (`Absorbable_SFX3`) still plays before the receipt fanfare; keep it unless it sounds wrong.
- Each carrier with a non-key item and with `Nothing`: Hyrule Castle guards (including Zelda's prison guard), Baris on the Ice Palace and Misery Mire conveyors, Swamp Palace floodable and river pots, the Ice Palace block key, Turtle Rock Pokeys, and both torches. Saved state after save and quit, and no respawn on room re-entry.

## Generator

- `Settings` gains `randomize_loose_keys: bool`, with schema, presets, frontend toggle, Simple warning, and seed vocabulary updates.
- `prepare_inputs`: when the setting is on (and Keys is not Simple), loose-key locations are classified like chest-key locations, joining `ordinary_locations` instead of the fixed loose-key list, and the dungeon's Big Key is marked movable. `assign_keys` then reads which keys are fixed from the inputs instead of checking `loose_key` itself. Semi-random eligibility already accepts loose locations within the configured subareas.
- `count_ordinary_item_locations` needs no change: it already excludes every location whose vanilla item is a key.

## Documentation

Update `keys.md`, `placement.md`, `gameplay.md`, `cli.md`, `architecture.md`, the `loose_key` comment in `logic_catalog`, the "loose keys have no receipt byte" comment in `patch_catalog`, and the ROM map.
