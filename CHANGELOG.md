# Changelog

## Unreleased

- DRAFT: Progress screens are added, forming a cycle with the overworld map: press L or R to move between them.
  - DRAFT: The dungeon progress screen shows each dungeon's Small Keys, Big Key, and item locations.
  - DRAFT: The overworld progress screen shows the item locations outside dungeons, grouped by area.
  - DRAFT: Each location shows the tier of its item once revealed: when collected, or for a dungeon location, when its dungeon's Map is held.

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
