# Door-specific keys

Each Small Key opens one lock in its own dungeon. A Small Key picked up outside its dungeon always names its lock and dungeon in a message box. Within its dungeon, it does so only with the **Small Key message boxes** customization (on by default); with it off, it shows no message, as in vanilla. Each Small Key is numbered by its HUD slot, from 1. Touching a lock without its key displays “This door needs key <#>.” once per approach, with “key <#>” drawn in the color of the key’s HUD icon. In dungeons, the HUD replaces the vanilla key counter with an 8-slot grid (3×3 minus the bottom-right cell) ordered by each dungeon’s list in `paired_keys.json`: blank for unused slots, a white 2×2 dot for uncollected keys, a color-coded key icon for collected unused keys (yellow, orange, gray, tan, red, blue, dark gray, green, by slot), and a white checkmark for spent keys.

## Placement

The **Key placement** generation setting controls where keys can appear and which doors the Small Keys open.

- **Fixed** keeps vanilla key locations with curated door pairings, including keys for optional rooms and shortcuts. Main placement checks reachability with those pairings on the selected map.
- **Subdungeon** shuffles Big and Small Keys within their dungeon and excludes Big Chests for all Small Keys. Certain Small Keys also stay within specific subareas. For example, in Ganon’s Tower, basement Small Keys can appear on their own side or at the shared entrance, and upstairs Small Keys stay upstairs.
- **Dungeon** shuffles Big and Small Keys within their dungeon.
- **World** allows Big Keys, Small Keys, and Maps in any ordinary location in their dungeon’s Light or Dark World, including the overworld. Interior locations take the world of their entrances.
- **Anywhere** places Big and Small Keys and dungeon and overworld Maps at any ordinary location, including in other dungeons and the overworld.

Each world's overworld Map is placed within its world, interiors taking the world of their entrances, except with Anywhere.

**Randomize loose keys** (off by default) turns the loose-key locations into ordinary locations in Subdungeon, Dungeon, World, and Anywhere. These are the 36 keys not found in chests: pot and block keys, enemy drops (including the Big Key dropped by Zelda’s prison guard), the two torch keys, and the Tower of Hera basement cage key. Their keys join the movable keys, so the item pool and the count of ordinary locations are unchanged. With Fixed the setting has no effect, and the frontend shows a warning. When it is off, loose keys stay in place and each loose Small Key still gets a door pairing in its own dungeon.

### Paired key table

In [paired_keys.json](../../../data/paired_keys.json), each `door_id` refers to an upstream `lockedDoors[].id`. The `simple_item_id` refers to the upstream `items[].id` where that door’s key appears in Fixed.

In Subdungeon, the optional `placement_sub_areas` list limits a door’s key to chests and loose Small Key pickups whose upstream item has a matching `subArea`.

### Generation

Subdungeon, Dungeon, World, and Anywhere assign keys before main item placement, all with the same procedure; the modes differ only in where each key is allowed. Dungeon allows a key in the ordinary locations of its own dungeon, Subdungeon excludes Big Chests for every Small Key and limits restricted Small Keys to their `placement_sub_areas`, World allows ordinary locations in the same world, and Anywhere allows any ordinary location. A fixed loose Small Key location, when loose keys are not randomized, allows only Small Keys of its own dungeon. A movable Big Key is placed like a Small Key; a fixed one stays at its vanilla location.

Each complete attempt shuffles the prizes first. Key assignment starts from a traversal closure with full non-key inventory from the configured pool, with the prizes collected at their boss locations rather than owned, so that no key lands at a prize-gated location, such as Sahasrahla’s reward, that depends on the key’s own dungeon. It then works in two phases, keeping throughout a matching that gives every key a distinct allowed location and fills every fixed loose location.

The first phase chooses the order in which keys are collected, under the configured player settings. Each step collects a random key, granting it directly rather than at a location:

- A Small Key may only be collected for a door that is already open or whose locked side has been reached, judged by whether any edge that depends on the door starts from a reached vertex, so each key advances its dungeon from the current frontier. A door that no edge depends on, such as Turtle Rock’s Door to Nowhere, gates nothing in logic, so its key may be collected at any time.
- A collected key must be matched to a location that was reachable before its step, while keys not yet collected may be matched to any allowed location. When a key is collected, the matching is repaired by moving keys along an augmenting path; if no path exists, another key is tried. Because the phase never commits a key to a location, a key that could go to either a fixed loose location or an ordinary one, or an unrestricted key in a restricted subarea, can still be moved aside later.

The second phase chooses the final locations among the matchings that respect the collection order. Starting from the first phase’s matching, it takes 200 random steps per key: each moves a random key to a random location allowed for it at its step, swapping with the key already there if that key may take the vacated location, and never emptying a fixed loose location. The proposals are symmetric, so the result approaches a uniform choice among those matchings.

An attempt fails when keys remain but none can be collected, such as when the reachable allowed locations are already all needed by collected keys; up to 1,000 attempts are tried. Because each key must be placed where it is collectible at its step, locations near a dungeon’s entrance hold keys more often than deep ones.

Main placement starts with the assigned keys, the attempt’s shuffled prizes, and empty ordinary and Great Fairy slots. Dungeon Maps and the two overworld Maps are then placed uniformly among the remaining ordinary slots of their scope: for a dungeon Map, its dungeon's world in World, any ordinary slot in Anywhere, and its dungeon otherwise; for an overworld Map, any ordinary slot in Anywhere, and its world otherwise. It then samples the remaining ordinary pool for the remaining collectible slots, using normal traversal to check progression. Rejected candidates leave committed placements intact. A failed complete attempt in Subdungeon, Dungeon, World, or Anywhere reassigns all keys before retrying main placement. The generator allows 100 candidates per wave and 1,000 complete attempts. Generation succeeds when the accepted traversal closure has collected every placement, including fixed key pickups, prizes, and fairy exchanges.

## Logic and game representation

The [logic catalog](logic.md) retains stable authored door identities and lock types. `Item::SmallKey(DoorId)` stores the assigned source room and door ID directly in each saved placement. Collecting a key grants persistent access to that door. Each Big Key and dungeon Map belongs to the dungeon named in its item, and each overworld Map to the world named in its item, wherever it is collected. Save and quit retains inventory and permanent door access.

Normal traversal also tracks route-local resources, followers, and obstacles. Both preliminary key assignment and ordinary item placement share this interpreter and retain their own global state, local-state reducers, and placements.

All modes use the upstream `lockedDoors[].shortName` for door names. The Small Key pickup message displays “You got key <#> to” on the first row, with “key <#>” in its HUD color, the dungeon name on the second, and the door name on the third. Elsewhere, such as in fortune-teller hints and the spoiler, a Small Key is named “<dungeon> key <#> to <door>”. Each row fits up to 19 characters. An exclamation point follows the door name when space allows. Door and dungeon names use their original capitalization. Dungeon Map pickups display “You got the Map of” followed by the dungeon name, such as “Eastern Palace!”. Big Key pickups display “You got the” on the first row, “Big Key of” on the second, and the dungeon name with an exclamation point on the third. Overworld Map pickups display “You got the”, “Map of the”, and “Light World!” or “Dark World!”.

The patcher takes each key’s destination from the saved placement and writes its receipt ID at the location, as for any other item. Each Small Key has its own receipt ID, `$6B` plus its door index, each dungeon has its own Big Key and dungeon Map receipt IDs from `$C8` and `$D6`, plus its row (`$040C / 2`; Hyrule Castle uses the Sewers row and both rows’ bits), and the Light and Dark World Maps are `$BA` and `$BB`, leaving `$BC–$C7` unused. Collecting one of these receipts records the door’s ownership bit, sets the dungeon’s bit in `$7EF366` or `$7EF368`, or sets bit 1 (Light World) or bit 0 (Dark World) of `$7EF368`, which no dungeon row uses, wherever it is picked up. The vanilla Compass word `$7EF364` is unused. They reuse the vanilla key, Big Key, and Map artwork, and their messages are generated per receipt ID. Chests accept every receipt ID, including those from `$80`. Each `lockedDoors[].faces` entry supplies the `supertile` and `doorIndex` for a native door record. All faces of a lock share the same key, receipt text, ownership bit, and spent bit. The six Small Key faces on the backs of Big Key doors use the dungeon Big Key. Vanilla handles opening animations, open-door flags, and staircases, while `paired_keys.asm` draws the per-dungeon HUD key grid from a generated slot table and shifts the surrounding HUD elements to make room. The vanilla key counter is no longer maintained; the grid is hidden outdoors and outside dungeons.

### Loose carriers

Every loose location is carried by one of two native sprites, and each supertile has at most one, so the patcher describes them all with a table of assigned receipt IDs indexed by supertile. The ROM reads this table in every key mode. A Small Key at a loose carrier is collected natively, with the key pickup sound and no receipt, then records its door and shows its message under the same rule as other Small Keys. Every other item, including a Big Key, is granted through the item receipt.

- The absorbable key sprites `$E4` and `$E5` carry standing keys, pot and block keys, and enemy drops. Both share one main routine, which despawns the sprite once the room’s key flag is set or when its item is empty, draws the assigned item as a single 16x16 OBJ, and collects it on contact before setting the native room flag.
- The torch keys are the key subtype of the bonk-item sprite. Its draw and grant hooks do the same.

Loose items draw from the dynamic item slot that item receipts also use. Unlike other pickups in that slot, a loose item can be on screen during another item’s receipt, such as a chest in the same room. While a receipt ancilla is active, loose items therefore stay hidden and still, and they reload their artwork when they reappear.
