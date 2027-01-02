# Link sprites

Players can replace Link's sprite with one from a curated set of community sprites or with a ZSPR file of their own. The sprite is a [customization setting](data-formats/settings.md#customization-presets): it applies when patching a ROM and never affects the seed.

## Sprite repository

The curated sprites live in a separate repository, [z3-sprites](https://github.com/blkerby/z3-sprites), included as a submodule at `z3-sprites`. They belong to their authors and are not covered by this project's MIT license, and a separate repository keeps the removal of a sprite out of this project's history. It holds the original `.zspr` files, and `sprites.json` giving each sprite's name, author, upstream version, tags, and any usage note, by ID. These names and authors take precedence over those embedded in the files.

## Patching

The `link_sprite` crate reads ZSPR files, accepting only the layout that all of the curated sprites use, and renders previews. The patcher receives an optional sprite already read into graphics and palettes, so it does not depend on the sprite catalog. Without one, it keeps the vanilla data. A sprite replaces these ranges:

| Range | Contents |
| --- | --- |
| `$90:8000-$90:EFFF` | Graphics |
| `$9B:D308-$9B:D37F` | Green, blue, and red mail and bunny palettes, 15 colors each |
| `$9B:EDF5-$9B:EDF8` | Power Glove and Titan's Mitt colors |

The overworld map uses the sprite's map icon at `$10:E1C0` both indoors and outdoors. The dungeon map uses its floor indicator at `$10:A9C0`.

The graphics include the electrocution frames, but ZSPR has no palette for them. They alternate between the current mail palette and a fixed one at `$9B:D380`, which stays vanilla, as it does in SpriteSomething. Reduced flashing shows them only in the mail palette.

In vanilla, several other objects use Link's palette and would take on a custom sprite's colors, such as the running man's jacket and the pendants raised at the Master Sword pedestal. `shared_link_palette.asm` moves them to other palettes. It applies whatever the sprite, which keeps it independent of the setting, so these objects also look slightly different with the vanilla sprite.

## Catalog

The catalog target `//tools/catalogs:link_sprite_catalog` produces two forms of the curated sprites:

- `link_sprite_catalog.bin` holds all of them, for the CLI.
- `link_sprites/` holds the frontend's files: `index.json` with the IDs, names, authors, and tags, `previews.png` with every preview, and each sprite's ZSPR file compressed separately.

The [preset builder](data-formats/settings-data.md) records the valid IDs for settings processing.

A preview is a row of eight 16x26 frames in the green mail palette, facing down: standing, then the seven distinct poses of the walk. Each draws a 16x16 body, mirrored in some poses, and then the 16x16 head at graphics offset `$40` over it, raised by up to 2 pixels. `PREVIEW_FRAMES` in the `link_sprite` crate lists the bodies. The frontend's `link_preview.png` is the same image for the vanilla sprite.

## Website

"Link sprite" is a button showing the current sprite (`src/lib/customization/LinkSpriteSetting.svelte`). It opens a modal (`LinkSpriteDialog.svelte`) with a grid of the curated sprites, which can be searched by name and author and filtered by one tag. The vanilla sprite comes first while there is no search or tag. A button below the grid opens the browser's file picker. Canceling the picker or choosing an invalid file keeps the previous selection and leaves the modal open.

A sprite walks while the mouse is over its button, with the poses of the game's walk at half its speed, for clarity. In the game, the walk repeats every 17 frames. `SpritePreview.svelte` does this in CSS by moving through the frames of the preview. Scrolling the grid turns off the walk and the hover highlight until the mouse next moves, so that sprites passing under a still mouse don't react.

The page loads `previews.png` when the modal opens, or right away if a curated sprite is selected. It loads a sprite's own file only when saving a ROM.

The browser remembers one local sprite file, in IndexedDB beside the ROM, and choosing another replaces it. The file is never sent to the server. Presets and exported settings record only `custom`, so if it is selected and no file is stored, the page explains this and disables Save ROM.

## CLI

The CLI uses the sprite selected in its customization settings, or a file given with `--link-sprite`, which `custom` requires. See [bundled assets](cli.md#bundled-assets-and-builds) for the sprite catalog it reads.
