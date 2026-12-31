# Door-specific keys

Each Small Key opens one lock in its own dungeon. A Small Key picked up outside its dungeon always names its lock and dungeon in a message box. Within its dungeon, it does so only with the **Small Key message boxes** customization (on by default); with it off, it shows no message, as in vanilla. Each Small Key is numbered by its HUD slot, from 1. Touching a lock without its key displays “This door needs key <#>.” once per approach, with “key <#>” drawn in the color of the key’s HUD icon. In dungeons, the HUD replaces the vanilla key counter with an 8-slot grid (3×3 minus the bottom-right cell) ordered by each dungeon’s list in `paired_keys.json`: blank for unused slots, a white 2×2 dot for uncollected keys, a color-coded key icon for collected unused keys (yellow, orange, gray, tan, red, blue, dark gray, green, by slot), and a white checkmark for spent keys.

## Placement

The **Dungeon items** scope sets placement independently for Small Keys, Big Keys, and [Maps and Compasses](placement.md#main-placement).

- **Dungeon** allows any eligible location in the key's dungeon.
- **Overworld** allows the key's own dungeon and non-dungeon locations in the same Light or Dark World. Caves and houses take the world of their entrances. The rewards for rescuing the dwarf and delivering the purple chest count as Dark World locations, since those quests begin there.
- **World** also allows other dungeons in that world.
- **Anywhere** allows eligible locations in either world.

**Key drops** controls 32 Small Keys from pots, blocks and enemies and the Hyrule Castle Big Key dropped by Zelda's prison guard. The freestanding key in the Tower of Hera basement and the torch keys in Desert Palace and Ganon's Tower always shuffle like chest keys.

- **Fixed** keeps all 33 drops in place. Each dropped Small Key opens the same door in every seed, and the guard keeps the Big Key.
- **Shuffled** applies **Small keys** to all 61 Small Keys and **Big keys** to all 12 Big Keys. Drop locations become ordinary locations that can hold other items.

**Key restriction** applies to Small Keys and Big Keys placed in their own dungeon, even when their placement setting allows other locations.

- **Friendly** applies the Moderate restrictions, keeps Small Keys out of the dungeon's Big Chest and limits each key to its friendly subareas when specified.
- **Moderate** excludes each Small Key’s bad subareas and leaves Big Keys unrestricted. In Ganon's Tower, keys for the upper doors cannot appear below, and keys for the lower doors cannot appear at the top. Big Chests are allowed.
- **Unconstrained** imposes no further location restrictions.

All four presets shuffle key drops. **Friendly** is the default. **Varied** uses Moderate restrictions while keeping dungeon items in their own dungeons. **Overworld** also allows dungeon items in the same world's overworld. In these three presets, Overworld Maps and Compasses stay outside dungeons in their own world. **Chaos** allows keys, Maps and Compasses anywhere in either world and is the only preset that allows placements in bad subareas.

| Preset | Small keys | Key drops | Key restriction | Big keys | Maps | Compasses |
| --- | --- | --- | --- | --- | --- | --- |
| Friendly | Dungeon | Shuffled | Friendly | Dungeon | Dungeon | Dungeon |
| Varied | Dungeon | Shuffled | Moderate | Dungeon | Dungeon | Dungeon |
| Overworld | Overworld | Shuffled | Moderate | Overworld | Overworld | Overworld |
| Chaos | Anywhere | Shuffled | Unconstrained | Anywhere | Anywhere | Anywhere |

### Paired key table

In [paired_keys.json](../../../data/paired_keys.json), each `door_id` refers to an upstream `lockedDoors[].id`. The `simple_item_id` refers to the upstream `items[].id` of the original Small Key pickup paired with that door. Only key drops use these pairings, and only with **Key drops** set to Fixed.

Each door can specify two disjoint lists of upstream `subArea` names. Both Friendly and Moderate exclude locations in `bad_sub_areas`. Under Friendly, `friendly_sub_areas` further limits placement to chests and loose pickups in the listed subareas. Omitting `friendly_sub_areas` allows every subarea except those in `bad_sub_areas`.

Each dungeon can specify `big_key_friendly_sub_areas` alongside `keys`, using the same upstream `subArea` names. For example, `"big_key_friendly_sub_areas": ["First Section"]` limits the dungeon’s Big Key to chests and loose pickups in First Section when placed in its own dungeon under Friendly. Omit the field to allow any subarea. Fixed drops ignore this list.

### Generation

Each complete attempt shuffles the prizes first. Key assignment starts from a traversal closure with full non-key inventory from the configured pool, with fixed keys and prizes collected at their locations, so that no key lands at a prize-gated location, such as Sahasrahla’s reward, that depends on the key’s own dungeon. It then works in two phases, keeping throughout a matching that gives every movable key a distinct allowed location.

The first phase chooses the order in which keys are collected, under the configured player settings. Each step collects a random key, granting it directly rather than at a location:

- A Small Key may only be collected for a door that is already open or whose locked side has been reached, judged by whether any edge that depends on the door starts from a reached vertex, so each key advances its dungeon from the current frontier. A door that no edge depends on, such as Turtle Rock’s Door to Nowhere, gates nothing in logic, so its key may be collected at any time.
- A collected key must be matched to a location that was reachable before its step, while keys not yet collected may be matched to any allowed location. When a key is collected, the matching is repaired by moving keys along an augmenting path; if no path exists, another key is tried. Because the phase never commits a key to a location, an unrestricted key in a restricted subarea can still be moved aside later.

The second phase chooses the final locations among the matchings that respect the collection order. Starting from the first phase’s matching, it takes 200 random steps per key: each moves a random key to a random location allowed for it at its step, swapping with the key already there if that key may take the vacated location. The proposals are symmetric, so the result approaches a uniform choice among those matchings.

An attempt fails when keys remain but none can be collected, such as when the reachable allowed locations are already all needed by collected keys; up to 1,000 attempts are tried. Because each key must be placed where it is collectible at its step, locations near a dungeon’s entrance hold keys more often than deep ones.

Main placement starts with the assigned keys, the attempt’s shuffled prizes, and empty ordinary and Great Fairy slots. Dungeon and overworld Maps and Compasses are then placed uniformly among the remaining ordinary slots that their [individual settings](placement.md#main-placement) allow. It then samples the remaining ordinary pool for the remaining collectible slots, using normal traversal to check progression. Rejected candidates leave committed placements intact. A failed complete attempt reassigns all movable keys before retrying main placement. The generator allows 100 candidates per wave and 1,000 complete attempts. Generation succeeds when the accepted traversal closure has collected every placement, including fixed key pickups, prizes, and fairy exchanges.

## Logic and game representation

The [logic catalog](logic.md) retains stable authored door identities and lock types. `Item::SmallKey(DoorId)` stores the assigned source room and door ID directly in each saved placement. Collecting a key grants persistent access to that door. Each Big Key and dungeon Map or Compass belongs to the dungeon named in its item, and each overworld Map or Compass to the world named in its item, wherever it is collected. Save and quit retains inventory and permanent door access.

Normal traversal also tracks route-local resources, followers, and obstacles. Both preliminary key assignment and ordinary item placement share this interpreter and retain their own global state, local-state reducers, and placements.

All modes use the upstream `lockedDoors[].shortName` for door names. The Small Key pickup message displays “You got key <#> to” on the first row, with “key <#>” in its HUD color, the dungeon name on the second, and the door name on the third. Elsewhere, such as in fortune-teller hints and the spoiler, a Small Key is named “<dungeon> key <#> to <door>”. Each row fits up to 19 characters. An exclamation point follows the door name when space allows. Door and dungeon names use their original capitalization. Dungeon Map pickups display “You got the Map of” followed by the dungeon name, such as “Eastern Palace!”. Big Key pickups display “You got the” on the first row, “Big Key of” on the second, and the dungeon name with an exclamation point on the third. Overworld Map pickups display “You got the”, “Map of the”, and “Light World!” or “Dark World!”.

The patcher takes each key’s destination from the saved placement and writes its receipt ID at the location, as for any other item. Each Small Key has its own receipt ID, `$6B` plus its door index, each dungeon has its own Compass, Big Key, and dungeon Map receipt IDs from `$BA`, `$C8`, and `$D6`, plus its row (`$040C / 2`; Hyrule Castle uses the Sewers row and both rows’ bits), the Light and Dark World Maps are `$E4` and `$E5`, and the Light and Dark World Compasses are `$E6` and `$E7`. Collecting one of these receipts records the door’s ownership bit, sets the dungeon’s bit in `$7EF364` (Compasses), `$7EF366` (Big Keys), or `$7EF368` (Maps), or sets bit 1 (Light World) or bit 0 (Dark World) of `$7EF364` or `$7EF368`, which no dungeon row uses, wherever it is picked up. They reuse the vanilla key, Compass, Big Key, and Map artwork, and their messages are generated per receipt ID. Chests accept every receipt ID, including those from `$80`. Each `lockedDoors[].faces` entry supplies the `supertile` and `doorIndex` for a native door record. All faces of a lock share the same key, receipt text, ownership bit, and spent bit. The six Small Key faces on the backs of Big Key doors use the dungeon Big Key. Vanilla handles opening animations, open-door flags, and staircases, while `paired_keys.asm` draws the per-dungeon HUD key grid from a generated slot table and shifts the surrounding HUD elements to make room. The vanilla key counter is no longer maintained; the grid is hidden outdoors and outside dungeons.

### Loose carriers

Every loose location is carried by one of two native sprites, and each supertile has at most one, so the patcher describes them all with a table of assigned receipt IDs indexed by supertile. The ROM reads this table in every key mode. A Small Key at a loose carrier is collected natively, with the key pickup sound and no receipt, then records its door and shows its message under the same rule as other Small Keys. Every other item, including a Big Key, is granted through the item receipt.

- The absorbable key sprites `$E4` and `$E5` carry standing keys, pot and block keys, and enemy drops. Both share one main routine, which despawns the sprite once the room’s key flag is set or when its item is empty, draws the assigned item as a single 16x16 OBJ, and collects it on contact before setting the native room flag.
- The torch keys are the key subtype of the bonk-item sprite. Its draw and grant hooks do the same.

Loose items use the [dedicated pickup graphics slot](../engine/vram.md#randomized-pickup-graphics) so they remain visible while Link receives another item, such as a chest reward. Loose Small and Big Key sprites pause movement and collection during the receipt.
