# Cross Dungeon keys

A fourth **Keys** generation setting, **Cross Dungeon**, makes every Small Key, Big Key, Map, and Compass an ordinary item that can be placed at any location, including other dungeons and the overworld. **Randomize loose keys** remains independent: with it off, each loose-key location still holds a key of its own dungeon.

The work has two parts. The first changes how the ROM identifies dungeon items, in every key mode. The second adds the Cross Dungeon mode on top of it.

## Part 1: One receipt ID per door and per dungeon item

Today a Small Key uses the vanilla receipt `$24`, and its door comes from a per-location table (`!ChestKeyDoors` by chest record offset, `!LooseKeyDoors` by supertile, which also covers boss drops), passed through `!KeyReceipt`. Other location types (NPCs, standing items, dig spots, and so on) have no door entry. Big Keys, Maps, and Compasses use the vanilla receipts `$32`, `$33`, and `$25`, which set the bit for the current dungeon (`$040C`), so they are only correct when collected inside their own dungeon.

Instead, give each modeled door its own Small Key receipt ID, and each dungeon its own Big Key, Map, and Compass receipt IDs. That is 61 door IDs plus 13 × 3 = 39 dungeon IDs, 100 in all. Receipt IDs currently in use end at `$61`, so the new IDs fit in `$62-$FF`. The receipt ID alone then identifies what the item is for, at any location.

### ROM

- A table indexed by receipt ID gives, for each new ID, its kind (Small Key, Big Key, Map, Compass) and its door index or dungeon. `GrantAssignedItem` handles these IDs itself: a Small Key sets its door's `!OwnedKeys` bit and redraws the HUD; a Big Key, Map, or Compass sets its dungeon's bit in `$7EF366`, `$7EF368`, or `$7EF364`. It then continues into the native receipt for the display, using the graphics of the corresponding vanilla item.
- The patcher fills the new entries of the receipt graphics and properties tables by copying the vanilla Small Key, Big Key, Map, and Compass entries. Check that the native receipt code reads no vanilla-sized table with the new IDs.
- Receipt messages are looked up by receipt ID. Each Small Key message names its door on the second row and its dungeon on the third row, which is already reserved for it. Each dungeon's Big Key, Map, and Compass gets a message naming the dungeon. A Small Key collected outside its dungeon (the current dungeon `$040C` differs from the key's, including outside any dungeon) always shows its message. Inside its dungeon, it shows the message only with **Key pickup message box** on. Big Keys, Maps, and Compasses always show theirs.
- A loose carrier recognizes a Small Key by its receipt ID range instead of `$24`, and still collects it natively (key sound, no receipt pose) through the same ownership routine.
- Removed: `!ChestKeyDoors`, `!LooseKeyDoors`, the `ReadChestItem` hook, the door-index use of `!KeyReceipt`, and the Small Key special case in `ReadReceiptMessage`. `!LooseItems` stays.
- The vanilla key counter `$7EF36F` is no longer maintained or read. Loose Small Keys stop incrementing it, and `DrawHUDKeys` decides whether to hide the grid from `$040C` alone. Check whether any other vanilla code still reads the counter, for example key blocks.

### Catalog and patcher

- The patch catalog maps each door (`DoorId`) to its Small Key receipt ID and each dungeon (`SourceRoomId`) to its Big Key, Map, and Compass receipt IDs. The patcher writes the receipt ID for these items from these maps instead of the per-kind encoding, and no longer writes door indices per location.
- Locations drop `key_door_address`.

## Part 2: Cross Dungeon generation

### Inputs

In Cross Dungeon, `prepare_inputs`:

- adds one `Item::SmallKey` per Small Key door, and every dungeon's `Item::BigKey`, `Item::Map`, and `Item::Compass`, to the ordinary pool;
- makes every non-fixed key location an ordinary location, as Semi-random and Random already do;
- leaves the fixed loose Small Key locations (Randomize loose keys off) outside the ordinary locations, recording them per dungeon;
- places the dungeon's Big Key directly at its fixed loose location (Zelda's prison guard) when that location is fixed, and removes it from the pool.

The pool and the location count still balance: the extra items are exactly the movable keys, the Maps and Compasses, and one Small Key per fixed loose location.

### Placement

`generate_items` skips `assign_keys` in Cross Dungeon; `PlacementState::initialize` receives only the fixed Big Keys. Main placement then places keys like other progression items.

- **Fixed loose Small Key locations** take the role that Map/Compass priority has in the other modes: once one becomes reachable, it is filled from its dungeon's Small Keys still in the pool, which also chooses its door. Choosing the door only at that point avoids assigning a loose key to the door that blocks it.
- **Reservation:** ordinary sampling never draws a dungeon's Small Key when that would leave fewer of its Small Keys in the pool than it has unfilled fixed loose locations.
- Maps and Compasses have no priority in Cross Dungeon; they are ordinary pool items.

Measure generation time and failure rate on a batch of seeds with Randomize loose keys both on and off, on vanilla and random maps, before deciding whether placement needs anything smarter.

### Spoiler

Check that the spoiler names the dungeon of keys, Maps, and Compasses found outside it.

## Settings, frontend, and documentation

- `KeySetting::CrossDungeon` (`cross_dungeon`) in `Settings`, the generation schema, the settings migration, the generation settings UI, and the summary panel.
- Describe **Key pickup message box** as applying to Small Keys collected in their own dungeon, in the customization schema and settings UI.
- Update `docs/generation/keys.md`, `placement.md`, `gameplay.md`, `docs/data-formats/settings.md`, `docs/engine/patches.md`, and the ROM map.

## Points to verify in game

- A Small Key, Big Key, Map, and Compass for another dungeon, collected from a chest, a loose carrier, a boss drop, an NPC, a standing item, and an overworld location: ownership, HUD, message, and graphics.
- Big chests, the dungeon map screen, and the compass count still read the right dungeon bits.
- Hyrule Castle and the Sewers share one dungeon's items.
