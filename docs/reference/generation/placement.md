# Item placement

The generator places every item logically, using normal traversal under the player's tech, proficiency, and notable settings. It is implemented in [`generator`](../../../crates/generator/src/lib.rs); see [logic](logic.md) for the catalog it reads, [traversal](traversal.md) for how reachability is computed, [door-specific keys](keys.md) for Small Key assignment, and [Great Fairy upgrades](fairies.md) for the fairy locations.

## Guarantees

- Every catalog item location is collectible, by executing its collection action rather than merely reaching its vertex, unless unneeded items are [dropped](#adjustment). Fixed events, such as flute activation, are not item locations.
- Save and quit is always available. It returns to the starting vertex at Link's House with collected inventory and persistent progress, restores full health, resets room-local obstacles, loses every follower, and keeps magic, bomb, arrow, and bottle-use counters. No escape route is required from a pickup.
- Rupee costs are free, and traversal tracks no rupee balance.

## Items

Placed items are `common_types::Item` values (see [item mapping](item_mapping.md)). Sword, Shield, Glove, Mail, Boomerang, and Bow are progressive: each collected copy advances that equipment by one level, up to its maximum, regardless of collection order. The Bow progresses to Silver Arrows. `Item::Ocarina` is the unactivated flute; activation is a permanent upgrade granted by the bird event. Bee and Gold Bee bottle contents have no logical use, though their items and locations remain. One-time refill items grant no logical refill or preparation; permanent capacity upgrades and bottle ownership take effect normally.

## Location classes

- Fixed keeps vanilla Small and Big Key locations. Dungeon places movable keys among chests and boss drops in their own dungeon. Subdungeon excludes Big Chests for all Small Keys and adds subarea restrictions for configured Small Keys. World allows movable keys within their dungeon’s Light or Dark World. Anywhere places movable keys at any ordinary location. Loose key pickups stay in place unless loose keys are randomized, in which case they are ordinary locations. Each Small Key is assigned one door in its dungeon before main placement (see [door-specific keys](keys.md#generation)).
- Pendants and crystals are shuffled among the prize locations.
- The two Great Fairy upgrade locations receive a class upgrade or nothing, as described in [Great Fairy upgrades](fairies.md#placement).
- All other locations are ordinary.

## Main placement

Each complete attempt shuffles the prizes, then starts with the selected Small and Big Key placements, those prizes, and empty ordinary and fairy locations. It then places each dungeon's Map and Compass, followed by each world's overworld Map and Compass, uniformly among the empty ordinary locations allowed by the **Map/Compass placement** setting, skipping those that Link starts with. Dungeon keeps a dungeon Map or Compass in its own dungeon and an overworld one outside dungeons in its own world. World allows any ordinary location in the item's world, including in dungeons, and Anywhere allows any ordinary location. Interior locations take the world of their entrances. The complete attempt fails if one is left no location, which is possible when keys can leave their dungeon but Maps and Compasses cannot. They grant nothing traversal reads, so placing them before any reachability check cannot block progression. Placement then proceeds in waves. In each wave, the generator takes the ordinary locations that have become collectible and samples them from the entire remaining ordinary pool. Each draw chooses one remaining item, without replacement, with probability proportional to its kind's weight from the `item_progression` [settings](../data-formats/settings.md); raising the weights of equipment, for example, tends to place it in earlier waves. There is no separate progression fill followed by junk fill.

The first wave starts by placing one copy of each of the `first_step_items` at random locations of the wave, taking them from the pool before the weighted draws. An item the pool has no copy of is skipped. If the wave has fewer locations than items to place, the complete attempt fails, so that a random layout is replaced by another. Great Fairies leave a copy of each such item in the pool.

A candidate is accepted when its traversal closure exposes at least one more item location, or when every location is reachable. A rejected candidate leaves the committed state unchanged; there is no backtracking. Completion uses the accepted closure's collected-location bits once every slot is filled, including key pickups, prizes, and fairy upgrades, so no separate solve is needed.

## Adjustment

The `item_progression` [settings](../data-formats/settings.md) can then adjust the complete placement, using a [progression analysis](progression.md) in which health items and keys are moved like any other item. This analysis is separate from the one for hints, which runs on the adjusted placement.

**Drop all unneeded items** replaces every item the analysis does not need with Nothing, except prizes, Maps, Compasses, and the [first-step items](#main-placement) placed in the first wave. Locations reachable only with a dropped item are then no longer collectible, including any that hold a Map or Compass.

**Delay progression** then swaps items to later locations. Each ordinary location has a level: the first step at whose start it is reachable, collecting only the needed items of earlier steps. Locations reachable only once every needed item is collected have the level after the last step; locations not reachable even then take no part. A needed item targets its step's level, and every other item the last level. Non-junk items are taken highest target level first, then highest [tier](item_mapping.md#item-records) first, with Nothing counting as junk. Each takes the latest level that is at most its target and later than its current location's level, and that has an item of strictly lower tier which the placement settings allow at the vacated location, as the item itself must be allowed at the new one. Small Keys, Big Keys, Maps, and Compasses keep the scopes of [key placement](keys.md#generation) and [main placement](#main-placement), and fixed loose key locations and those of the first-step items take no part. The item swaps with a random item of the lowest such tier at that level. A lower-tier item can thus be moved earlier, but more important items get the later locations.

The swaps leave the inventory at the start of each step unchanged, so the analysis's progression stays valid: a needed item is still reachable by its step, and its partner only moves earlier. Swaps stay among reached locations, so every location that was collectible remains so. After dropping, every unneeded item other than Maps, Compasses, and first-step items is Nothing, so with both settings the result is logically minimal apart from the first-step items: every other remaining item except prizes, Maps, and Compasses is needed, as late as the analysis allows.

## Retry budgets

| Budget | Limit | On exhaustion |
| --- | ---: | --- |
| Key assignment attempts | 1000 | Reject a random map, consuming one complete attempt; fail generation for the vanilla layout |
| Placement candidates per wave | 100 | Restart the complete attempt |
| Complete generation attempts | 1000 | Report generation failure |

A failed key assignment attempt restarts the assignment of all keys; every new complete attempt also reassigns all keys. A placement step reports a brief failure reason distinguishing a rejected sample and no collectible empty slots. A failed randomized attempt does not prove that a layout has no solution.
