# Door-specific keys

Each Small Key opens one lock in its own dungeon. With the **Key pickup message box** customization (on by default), every Small Key pickup names its lock in a message box; with it off, Small Keys show no message, as in vanilla. Touching a lock without its key displays “This door needs the <color> key.” once per approach, naming the color of the key’s HUD slot. In dungeons, the HUD replaces the vanilla key counter with an 8-slot grid (3×3 minus the bottom-right cell) ordered by each dungeon’s list in `paired_keys.json`: blank for unused slots, a white 2×2 dot for uncollected keys, a color-coded key icon for collected unused keys (yellow, orange, gray, tan, red, blue, dark gray, green, by slot), and a white checkmark for spent keys.

## Placement

The **Keys** generation setting controls where keys can appear and which doors the Small Keys open.

- **Simple** keeps vanilla key locations with curated door pairings, including keys for optional rooms and shortcuts. Main placement checks reachability with those pairings on the selected map.
- **Semi-random** shuffles Big and Small Keys within their dungeon, with a limited subset of locations for certain Small Keys. For example, in Ganon’s Tower, basement Small Keys can appear on their own side or at the shared entrance, and upstairs Small Keys stay upstairs.
- **Random** shuffles Big and Small Keys within their dungeon.

**Randomize loose keys** (off by default) turns the loose-key locations into ordinary dungeon locations in Semi-random and Random. These are the 36 keys not found in chests: pot and block keys, enemy drops (including the Big Key dropped by Zelda’s prison guard), the two torch keys, and the Tower of Hera basement cage key. Their keys join the dungeon’s movable keys, so the item pool and the count of ordinary locations are unchanged. With Simple the setting has no effect, and the frontend shows a warning. When it is off, loose keys stay in place and each loose Small Key still gets a door pairing.

### Paired key table

In [paired_keys.json](../../data/paired_keys.json), each `door_id` refers to an upstream `lockedDoors[].id`. The `simple_item_id` refers to the upstream `items[].id` where that door’s key appears in Simple.

In Semi-random, the optional `placement_sub_areas` list limits a door’s key to chests and loose Small Key pickups whose upstream item has a matching `subArea`.

### Generation

Semi-random and Random assign keys one dungeon at a time before main item placement. The generator computes a baseline traversal closure with full non-key inventory from the configured pool and prizes. Each dungeon starts from that baseline with the other dungeons’ locks unlocked. Its own keys must be collected normally under the configured player settings.

The generator first samples key locations, resampling them if the doors cannot all be paired with distinct eligible locations. It then pairs collectible Small Keys with remaining doors in batches. Each batch candidate pairs every remaining door with a remaining key location and keeps only the pairs at collectible locations, so the other doors can still be paired later. It accepts a batch if it exposes another key or makes every dungeon item location collectible. A failed dungeon attempt retries only that dungeon, with up to 1,000 attempts per dungeon. The batch method tries up to 100 candidates per batch.

Main placement starts with the assigned keys, shuffled prizes, and empty ordinary and Great Fairy slots. It prioritizes dungeon Maps and Compasses, then samples the full remaining ordinary pool for collectible slots, using normal traversal to check progression. Rejected candidates leave committed placements intact. A failed complete attempt in Semi-random or Random resamples all keys before retrying main placement. The generator allows 100 candidates per wave and 1,000 complete attempts. Generation succeeds when the accepted traversal closure has collected every placement, including fixed key pickups, prizes, and fairy exchanges.

## Logic and game representation

The [logic catalog](logic.md) retains stable authored door identities and lock types. `Item::SmallKey(DoorId)` stores the assigned source room and door ID directly in each saved placement. Collecting a key grants persistent access to that door. Big Keys remain scoped to their pickup’s dungeon. Save and quit retains inventory and permanent door access.

Normal traversal also tracks route-local resources, followers, and obstacles. Both preliminary key assignment and ordinary item placement share this interpreter and retain their own global state, local-state reducers, and placements.

All modes use the upstream `lockedDoors[].shortName` for door names. The pickup message displays “THIS KEY OPENS” on the first row and the uppercase door name on the second, with room for up to 19 letters and spaces. The remaining blank row is reserved for the dungeon name, which will be used in cross-dungeon randomization.

The patcher takes each key’s destination from the saved placement. The patcher writes the receipt byte at each chest, boss drop, or loose carrier. A Small Key also gets a door index, stored by chest record offset for chests or by supertile for loose carriers and boss drops. Each `lockedDoors[].faces` entry supplies the `supertile` and `doorIndex` for a native door record. All faces of a lock share the same key, receipt text, ownership bit, and spent bit. The six Small Key faces on the backs of Big Key doors use the dungeon Big Key. Vanilla handles opening animations, open-door flags, and staircases, while `paired_keys.asm` draws the per-dungeon HUD key grid from a generated slot table and shifts the surrounding HUD elements to make room.

### Loose carriers

Every loose location is carried by one of two native sprites, and each supertile has at most one, so the patcher describes them all with two tables indexed by supertile: the assigned receipt ID and, for a Small Key, its door. The ROM reads these tables in every key mode. A Small Key at a loose carrier is collected natively, with the key pickup sound and no receipt, then records its door and optionally shows its message. Every other item, including a Big Key, is granted through the item receipt.

- The absorbable key sprites `$E4` and `$E5` carry standing keys, pot and block keys, and enemy drops. Both share one main routine, which despawns the sprite once the room’s key flag is set or when its item is empty, draws the assigned item as a single 16x16 OBJ, and collects it on contact before setting the native room flag.
- The torch keys are the key subtype of the bonk-item sprite. Its draw and grant hooks do the same.

Loose items draw from the dynamic item slot that item receipts also use. Unlike other pickups in that slot, a loose item can be on screen during another item’s receipt, such as a chest in the same room. While a receipt ancilla is active, loose items therefore stay hidden and still, and they reload their artwork when they reappear.
