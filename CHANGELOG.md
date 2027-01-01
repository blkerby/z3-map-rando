# Changelog

## [10.0](https://github.com/blkerby/z3-map-rando/releases/tag/v10.0) (2026-12-31)

- Rescuing the Old Man unlocks the Mountain spawn (as does entering the front of Old Man's House).
- Dungeon pendant/crystal markings are replaced by "?" initially.
  - They are revealed by obtaining the overworld map item, talking to Sahasrahla with a Pendant (for Light World), or defeating Agahnim (for Dark World).
- The Rescue Dwarf and Purple Chest items are treated as Dark World checks:
  - This affects the overworld progress screens; e.g. Dark World Compass reveals them.
  - It also affects item placement constraints; e.g. they may hold a Dark World Compass.
- By default, bomb capacity upgrades increment bomb capacity by 5 (up from 3), for a maximum of 30.
- Placement settings for keys and maps/compasses are expanded and reorganized.
  - The default now enables key drop shuffle while ensuring more friendly placements.
  - New "Overworld" option: dungeon items are randomized within their own dungeon or overworld (not including other dungeons).
- New generation setting "Map connectedness".
- New customization setting "Fast cutscenes", under "Message boxes and cutscenes".
- New customization setting "Shared world exploration".
  - When enabled, exploring Light World also clears clouds in Dark World and vice versa.
- Tech added:
  - [canTrickyAncillaOverloadFakeFlippers](/logic/tech/24) (Expert).

## [9.0](https://github.com/blkerby/z3-map-rando/releases/tag/v9.0) (2026-12-27)

- MSU-1 support is added, for custom music.
- New "Link sprite" customization setting.
- Sanctuary and Mountain spawns no longer unlock based on reaching overworld areas:
  - The Sanctuary spawn unlocks when entering the Sanctuary interior.
  - The Mountain spawn unlocks when entering the front room of the Old Man's House.
- Going out-of-bounds of the loaded overworld area triggers death.
  - This avoids the risk of hard lock with fake flippers.

## [8.0](https://github.com/blkerby/z3-map-rando/releases/tag/v8.0) (2026-12-26)

- Overworld map and progress screen navigation is improved.
- Whirlpools, portals to the Dark World are marked on the map.
- Caves are more consistently marked on the map.
- Entering the Sanctuary overworld area unlocks the Sanctuary spawn.
- Switching between Red and Blue Boomerang is now possible.
- After giving the Mushroom to the Witch, a grayed-out Mushroom remains equippable.
- Using the Book at a tablet or at the Grove pedestal reveals the item there.
- New "Item progression" setting "First step items": 
  - One of each selected item is placed at a location that can be reached at the start of the game.
  - By default, 300 Rupees is a first-step item.
- Item progression presets are adjusted to place Pegasus Boots and Ocarina earlier on average.
- New "Heart beep" customization setting.
- New "Menu speed" customization section:
  - New setting "Fast map screen": the maps and progress screens fade in and out more quickly.
  - Existing settings "Instant pause menu", "Instant bottle submenu", and "Fast text" are moved here.
- Tech added:
  - [canFakePowder](/logic/tech/23) (Hard).


## [7.0](https://github.com/blkerby/z3-map-rando/releases/tag/v7.0) (2026-12-24)

- Great Fairies that heal Link now also refill magic.
- Tech added:
  - [canUseSuperBombAsBomb](/logic/tech/21) (Hard).
  - [canDungeonBunnyRevival](/logic/tech/13) (Hard).
  - [canSuperbunny](/logic/tech/12) (Hard).
  - [canRecoilSuperbunny](/logic/tech/18) (Very Hard).
  - [canMirrorSuperbunny](/logic/tech/19) (Very Hard).
  - [canFakeFlute](/logic/tech/20) (Expert).
  - [canSuperbunnyTreePull](/logic/tech/22) (Expert).
- Tech moved to a different difficulty level:
  - [canBreakDashableWall](/logic/tech/8) is moved from Hard to Medium.
  - [canCrossRoomOverheadPickups](/logic/tech/10) is moved from Very Hard to Hard.

## [6.0](https://github.com/blkerby/z3-map-rando/releases/tag/v6.0) (2026-12-22)

- Clouds cover the unexplored parts of the overworld map.
- Signs give directions to specific locations, including Kakariko Village.
- Compasses are added back to the game, and Maps are changed:
  - Overworld Maps remove the clouds from their world's map.
  - Overworld Compasses reveal item symbols on the overworld progress screen.
  - Dungeon Maps show unexplored rooms on the dungeon map. By default these are starting items.
  - Dungeon Compasses reveal item symbols on the dungeon map and the dungeon progress screen.
- New item pool setting "Scale consumables to fit pool" (on by default).
- New generation setting "Map/Compass placement" (Dungeon, World, and Anywhere).
  - This controls the extent of Map and Compass randomization, independently of keys.
- Default bomb and arrow capacities are reduced:
  - Bombs start at 5, with 5 upgrades of 3 each, for a maximum of 20.
  - Arrows start at 10, with 8 upgrades of 5 each, for a maximum of 50.
- Tech added:
  - [canFakeFlippers](/logic/tech/16) (Hard).
  - [canAncillaOverloadFakeFlippers](/logic/tech/17) (Very Hard)

## [5.0](https://github.com/blkerby/z3-map-rando/releases/tag/v5.0) (2026-12-20)

- Progress screens are added, marking items that have been collected or revealed:
  - Access the progress screens by pressing L/R from the overworld map.
  - Collecting a dungeon map reveals items in the respective dungeon.
  - Collecting an overworld map reveals items in houses, caves, and outdoors.
  - Revealed items have a symbol indicating their tier.
- Dungeon map screens are revamped: they show locked doors and item markings.
- Compasses are removed from the game.
- New customization setting "Music", for turning off background music while keeping sound effects.
- New customization setting "Reduced rain noise".
- Opening Desert Palace with the Book of Mudora ends the rain.
- The Digging Game keeps previously-dug holes, until the game is won.
- The Pyramid spawn no longer activates when entering the disconnected bottom part of the Pyramid area.
- Bugfix: Message boxes are no longer skipped for items in Paradox Cave.

## [4.0](https://github.com/blkerby/z3-map-rando/releases/tag/v4.0) (2026-12-16)

- Improved overworld map renderer.
  - Press Y to switch between Light and Dark World.
- When "Navigate empty slots" is enabled, equipping an empty slot is allowed.
- When Grid quickswap is interrupted by a transition or hit, it still equips the selected item.
- A new button binding setting "Grid quickswap: activate" is added:
  - This allows selecting a specific shoulder button (L or R) to open the quickswap menu.

## [3.0](https://github.com/blkerby/z3-map-rando/releases/tag/v3.0) (2026-12-14)

- Messages about Small Keys use their number and color.
- The Pyramid spawn activates when visiting the Pyramid, instead of requiring defeating Agahnim.
- The Hyrule Castle gate opens when the rain ends.
- When Grid quickswap is open, any held face buttons remain held while the grid is open.
- A "Button bindings" customization section is added for customizing Grid quickswap controls.

## [2.1](https://github.com/blkerby/z3-map-rando/releases/tag/v2.1) (2026-12-14)

- Item pick-ups in dark rooms are now consistently visible.
- A couple logic bugs are fixed, in Misery Mire and Ganon's Tower.

## [2.0](https://github.com/blkerby/z3-map-rando/releases/tag/v2.0) (2026-12-13)

- The Chest Game can be retried without leaving the room.
- New customization setting "Quickswap", for changing the equipped item without pausing:
  - "Classic" quickswap: press L/R to equip the previous/next item.
  - "Grid" quickswap: hold L/R to show the item grid; use face buttons to move the cursor.
- Additional "Item selection" customization settings, and new presets:
  - "Default" preset:
    - "Instant bottle submenu": open/close the bottle submenu without an animation.
    - "Cycle through bottles": use Y to cycle through bottles the same as with Shovel/Flute; this prevents the bottle submenu from interfering with Up/Down movement to other items.
  - "Fast" preset (building on the "Default" preset):
    - "Instant pause menu": open/close the pause menu without a scrolling animation.
    - "Allow diagonal movement": when two D-pad presses in the menu overlap, both register.
  - "Clean" preset (building on the "Fast" preset):
    - "Navigate empty slots": the cursor moves through empty slots instead of skipping them.
    - "Straight horizontal wrap": moving left/right wraps to the other end of the same row.
- New "Message boxes" customization settings:
  - "Other item message boxes": disable to skip item collection message boxes.
  - "Crystal cutscenes": disable to skip the maiden cutscene after collecting a crystal.
  - "Fast text": enable to allow quickly skipping through text.

## [1.0](https://github.com/blkerby/z3-map-rando/releases/tag/v1.0) (2026-12-11)

- Initial release.
