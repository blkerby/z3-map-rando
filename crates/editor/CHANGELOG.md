# Changelog

## Unreleased

- DRAFT: Builds for macOS are no longer provided.

## [0.6.0](https://github.com/blkerby/z3-map-rando/releases/tag/editor-v0.6.0) (2026-12-29)

- Cutscene scripts are shared across themes by default, and can specify optional `fast_frames` values.
- Fix issue that caused enemies to be invulnerable when launching emulator.

## [0.5.1](https://github.com/blkerby/z3-map-rando/releases/tag/editor-v0.5.1) (2026-12-29)

- Add a `validate` command, used like `z3-overworld-editor validate <PROJECT_DIRECTORY>`, to check a project's data.

## [0.5.0](https://github.com/blkerby/z3-map-rando/releases/tag/editor-v0.5.0) (2026-12-28)

- Fix spurious "File changes detected on disk" dialogues caused by Git activity.
- Add support for viewing and editing secrets and sprites, as layer-level overrides.
- Fix emulator launch, which failed with "no item placed".
- Show empty cells with a checkered pattern.
- Prevent deleting a palette or a row of tiles that is still in use.
- Prevent erasing tiles from the base BG2 layer.

## [0.4.1](https://github.com/blkerby/z3-map-rando/releases/tag/editor-v0.4.1) (2026-12-21)

- Bugfix: Fix regression where dashed lines showing a rectangular selection were invisible.

## [0.4.0](https://github.com/blkerby/z3-map-rando/releases/tag/editor-v0.4.0) (2026-12-18)

- Add support for launching an emulator with Link starting a given location.
- Add support for moving entrances, as layer-level overrides.

## [0.3.1](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.3.1) (2026-11-18)

- Restore shared hover between two area panels

## [0.3.0](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.3.0) (2026-11-05)

- Add support for map editing.

## [0.2.1](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.2.1) (2026-11-02)

## [0.2.0](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.2.0) (2026-11-02)

- Add support for annotating layers with edge variant conditions.

## [0.1.3](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.1.3) (2026-10-10)

- Better encoding and compression for smaller PNG sizes

## [0.1.2](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.1.2) (2026-10-08)

- Add 'W' keyboard shortcut to toggle between light and dark world.

## [0.1.1](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.1.1) (2026-08-09)

- Add support for Hyrule Castle gate dynamic tiles

## [0.1.0](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.1.0) (2026-08-08)

- Support is added for multiple layers per themed area.
    - ROM import now includes background/overlay data, represented as layers.
    - Controls are added for background scrolling and color math behavior.
    - This includes breaking changes to the JSON data format.

## [0.0.12](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.0.12) (2026-08-06)

- Add support for dynamic tiles (cut grass/bushes, lifted rocks, etc.)

## [0.0.11](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.0.11) (2026-08-04)

- Add basic support for animated tiles

## [0.0.10](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.0.10) (2025-05-25)

- Fix issues with BG colors on vanilla-type import from ROM.
- Show theme correctly in side panel.
- Make area tile hovering work consistently across both main and side panels.

## [0.0.9](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.0.9) (2025-05-22)

- Include tile IDs in palettes.
- Automatically clean up old PNGs when rebuilding with Ctrl-R.
- Fix a crash that could happen when undoing palette changes.
- Include a bit more horizontal space in the side panel, to fit palette names better.

## [0.0.8](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.0.8) (2025-05-21)

- Fix issue with initial project setup.
- Improve debugging info shown when errors occur.
- Fix some quirks with how the hovered tile appears.
- When brushing tiles across palettes, map unavailable colors to color 15.

## [0.0.7](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.0.7) (2025-05-21)

- Press "p" to toggle on/off snapping to 16x16 tile grid.
- The hovered tile (8x8 or 16x16) is indicated.

## [0.0.6](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.0.6) (2025-05-20)

- Fix crash when undoing out-of-bounds area brush.
- When brushing tiles from one palette to another, if the color for a given pixel is available on the destination palette, then the color index will be remapped in order to keep the same color as the source.
    - This behavior can be overridden by holding Shift while brushing, causing all color indexes to get copied directly over.

## [0.0.5](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.0.5) (2025-05-19)

- Hold shift to brush palette change only.

## [0.0.4](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.0.4) (2025-05-19)

- Add toggleable/adjustable 16x16 tile grid.

## [0.0.3](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.0.3) (2025-05-18)

- Allow right-clicking to select tiles while in brush mode.
- More robustly handle the case where project folder selection fails.

## [0.0.2](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.0.2) (2025-05-17)

- Detect external filesystem changes and prompt to sync with them.
- Bugfixes:
  - Fix crash that could happen when renaming/deleting areas/themes.
  - Fix crash when applying the brush tool near the bottom of an area.

## [0.0.1](https://github.com/blkerby/Z3OverworldEditor/releases/tag/v0.0.1) (2025-05-17)
