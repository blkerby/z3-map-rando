# Door-specific keys

Each Small Key opens one lock in its own dungeon. A Small Key picked up outside its dungeon always names its lock and dungeon in a message box. Within its dungeon, it does so only with the **Key pickup message box** customization (on by default); with it off, it shows no message, as in vanilla. Touching a lock without its key displays “This door needs the <color> key.” once per approach, naming the color of the key’s HUD slot. In dungeons, the HUD replaces the vanilla key counter with an 8-slot grid (3×3 minus the bottom-right cell) ordered by each dungeon’s list in `paired_keys.json`: blank for unused slots, a white 2×2 dot for uncollected keys, a color-coded key icon for collected unused keys (yellow, orange, gray, tan, red, blue, dark gray, green, by slot), and a white checkmark for spent keys.

## Placement

The **Keys** generation setting controls where keys can appear and which doors the Small Keys open.

- **Simple** keeps vanilla key locations with curated door pairings, including keys for optional rooms and shortcuts. Main placement checks reachability with those pairings on the selected map.
- **Semi-random** shuffles Big and Small Keys within their dungeon, with a limited subset of locations for certain Small Keys. For example, in Ganon’s Tower, basement Small Keys can appear on their own side or at the shared entrance, and upstairs Small Keys stay upstairs.
- **Random** shuffles Big and Small Keys within their dungeon.
- **Cross Dungeon** places Big and Small Keys, Maps, and Compasses at any ordinary location, including in other dungeons and the overworld.

**Randomize loose keys** (off by default) turns the loose-key locations into ordinary locations in Semi-random, Random, and Cross Dungeon. These are the 36 keys not found in chests: pot and block keys, enemy drops (including the Big Key dropped by Zelda’s prison guard), the two torch keys, and the Tower of Hera basement cage key. Their keys join the movable keys, so the item pool and the count of ordinary locations are unchanged. With Simple the setting has no effect, and the frontend shows a warning. When it is off, loose keys stay in place and each loose Small Key still gets a door pairing in its own dungeon.

### Paired key table

In [paired_keys.json](../../data/paired_keys.json), each `door_id` refers to an upstream `lockedDoors[].id`. The `simple_item_id` refers to the upstream `items[].id` where that door’s key appears in Simple.

In Semi-random, the optional `placement_sub_areas` list limits a door’s key to chests and loose Small Key pickups whose upstream item has a matching `subArea`.

### Generation

Semi-random and Random assign keys one dungeon at a time before main item placement. The generator computes a baseline traversal closure with full non-key inventory from the configured pool and prizes. Each dungeon starts from that baseline with the other dungeons’ locks unlocked. Its own keys must be collected normally under the configured player settings.

The generator first samples key locations, resampling them if the doors cannot all be paired with distinct eligible locations. It then pairs collectible Small Keys with remaining doors in batches. Each batch candidate pairs every remaining door with a remaining key location and keeps only the pairs at collectible locations, so the other doors can still be paired later. It accepts a batch if it exposes another key or makes every dungeon item location collectible. A failed dungeon attempt retries only that dungeon, with up to 1,000 attempts per dungeon. The batch method tries up to 100 candidates per batch.

Cross Dungeon assigns all keys together, one at a time, starting from the same baseline without any keys, except that prizes are not owned from the start: each complete attempt shuffles the prizes first, and key assignment collects them at their boss locations like other placed items. Otherwise a key could land at a prize-gated location, such as Sahasrahla’s reward, that depends on the key’s own dungeon. Each step collects the keys placed so far, then places a random unplaced key at a random collectible empty ordinary location. A Small Key may only be placed for a door that is already open or whose locked side has been reached, judged by whether any edge that depends on the door starts from a reached vertex, so each key advances its dungeon from the current frontier. A door that no edge depends on, such as Turtle Rock’s Door to Nowhere, gates nothing in logic, so its key may be placed at any time. A fixed loose Small Key location takes a random Small Key of its own dungeon once it becomes collectible, from those whose door qualifies, or from all of that dungeon’s unplaced keys if none does. Until then, each dungeon holds back as many of its Small Keys as it has empty fixed loose locations. An attempt fails when keys remain but none can be placed; up to 1,000 attempts are tried.

Main placement starts with the assigned keys, the attempt’s shuffled prizes, and empty ordinary and Great Fairy slots. Outside Cross Dungeon, it prioritizes dungeon Maps and Compasses within their dungeon; in Cross Dungeon they are ordinary pool items. It then samples the remaining ordinary pool for the remaining collectible slots, using normal traversal to check progression. Rejected candidates leave committed placements intact. A failed complete attempt in Semi-random, Random, or Cross Dungeon resamples all keys before retrying main placement. The generator allows 100 candidates per wave and 1,000 complete attempts. Generation succeeds when the accepted traversal closure has collected every placement, including fixed key pickups, prizes, and fairy exchanges.

## Logic and game representation

The [logic catalog](logic.md) retains stable authored door identities and lock types. `Item::SmallKey(DoorId)` stores the assigned source room and door ID directly in each saved placement. Collecting a key grants persistent access to that door. Each Big Key, Map, and Compass belongs to the dungeon named in its item, wherever it is collected. Save and quit retains inventory and permanent door access.

Normal traversal also tracks route-local resources, followers, and obstacles. Both preliminary key assignment and ordinary item placement share this interpreter and retain their own global state, local-state reducers, and placements.

All modes use the upstream `lockedDoors[].shortName` for door names. The pickup message displays “THIS KEY OPENS” on the first row, the uppercase door name on the second, and the uppercase dungeon name on the third, each with room for up to 19 letters and spaces. Big Key, Map, and Compass messages name their dungeon in the same way, such as “THE BIG KEY OF” followed by “EASTERN PALACE”.

The patcher takes each key’s destination from the saved placement and writes its receipt ID at the location, as for any other item. Each Small Key has its own receipt ID, `$6B` plus its door index, and each dungeon has its own Compass, Big Key, and Map receipt IDs from `$BA`, `$C8`, and `$D6`, plus its row (`$040C / 2`; Hyrule Castle uses the Sewers row and both rows’ bits). Collecting one of these receipts records the door’s ownership bit or sets the dungeon’s bit in `$7EF364`, `$7EF366`, or `$7EF368`, wherever it is picked up. They reuse the vanilla key, Big Key, Map, and Compass artwork, and their messages are generated per receipt ID. Chests accept every receipt ID, including those from `$80`. Each `lockedDoors[].faces` entry supplies the `supertile` and `doorIndex` for a native door record. All faces of a lock share the same key, receipt text, ownership bit, and spent bit. The six Small Key faces on the backs of Big Key doors use the dungeon Big Key. Vanilla handles opening animations, open-door flags, and staircases, while `paired_keys.asm` draws the per-dungeon HUD key grid from a generated slot table and shifts the surrounding HUD elements to make room. The vanilla key counter is no longer maintained; the grid is hidden outdoors and outside dungeons.

### Loose carriers

Every loose location is carried by one of two native sprites, and each supertile has at most one, so the patcher describes them all with a table of assigned receipt IDs indexed by supertile. The ROM reads this table in every key mode. A Small Key at a loose carrier is collected natively, with the key pickup sound and no receipt, then records its door and shows its message under the same rule as other Small Keys. Every other item, including a Big Key, is granted through the item receipt.

- The absorbable key sprites `$E4` and `$E5` carry standing keys, pot and block keys, and enemy drops. Both share one main routine, which despawns the sprite once the room’s key flag is set or when its item is empty, draws the assigned item as a single 16x16 OBJ, and collects it on contact before setting the native room flag.
- The torch keys are the key subtype of the bonk-item sprite. Its draw and grant hooks do the same.

Loose items draw from the dynamic item slot that item receipts also use. Unlike other pickups in that slot, a loose item can be on screen during another item’s receipt, such as a chest in the same room. While a receipt ancilla is active, loose items therefore stay hidden and still, and they reload their artwork when they reappear.
