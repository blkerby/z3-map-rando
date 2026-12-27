# Link sprites

Let players replace Link's sprite, choosing from a curated set of community sprites or a ZSPR file of their own. A sprite is a customization setting: it applies when saving a ROM and never affects the seed. A local sprite file stays in the player's browser and is never sent to the server.

## Sprite repository

The curated sprites live in a separate repository, [z3-sprites](https://github.com/blkerby/z3-sprites), included as a submodule at `z3-sprites`. Their art is not covered by this project's MIT license, and a separate repository keeps a later removal out of this project's history. It holds the original `.zspr` files and a metadata file `sprites.json` giving each sprite's ID, name, author, upstream version, and any usage note. The names and authors in the JSON take precedence over any embedded in the `.zspr` files. 

## Patching

All of the listed files use the same ZSPR layout: version 1, sprite type 1, `$7000` bytes of graphics, and `$7C` bytes of palettes. The reader accepts only this layout. The patcher receives an optional sprite already read into graphics and palettes, so it does not depend on the catalog. Without one, it leaves the vanilla data alone. The sprite itself replaces these ranges:

| Range | Contents |
| --- | --- |
| `$90:8000-$90:EFFF` | Graphics |
| `$9B:D308-$9B:D37F` | Green, blue, and red mail and bunny palettes, 15 colors each |
| `$9B:EDF5-$9B:EDF8` | Power Glove and Titan's Mitt colors |

The map screens draw Link's head from the same tiles as gameplay, so they show the sprite's head and palette.

The graphics include the electrocution frames, but ZSPR has no palette for them. They alternate between the current mail palette and a fixed one at `$9B:D380`, which stays vanilla. SpriteSomething likewise previews the frames with the vanilla colors and leaves that palette alone when patching a ROM. Reduced flashing shows them only in the mail palette.

### Other uses of Link's palette

In vanilla, some other objects are drawn with Link's palette and so would take on a custom sprite's colors: the sweeping woman, the running man's jacket, a hoarder under a stone, the friendly thief, Blind's maiden, a pendant at the Master Sword pedestal, Cukeman's lips, and several objects in the ending. SpriteSomething and ALTTPR move them to other palettes by changing 43 bytes, which includes the pedestal pendants' speed tables, since a pendant's palette selects its direction. Those bytes are vanilla in the Japanese ROM, and the ROM map has no other writers for them.

Include this fix as a base patch, applied whatever the sprite, which keeps it independent of the setting. It slightly changes how these objects look with default Link too: for example, the thief turns red, the pedestal pendants change colors, and a Buzzblob replaces Cukeman in an ending scene. The last takes a different value from theirs, `$FF` rather than `$00`, which only makes another Buzzblob appear as Cukeman.

## Catalog

The catalog builder reads the sprite repository and produces:

- A catalog of all the sprites, bundled in the CLI. It adds roughly 5 MB.
- For the frontend, an index of IDs, names, and authors, one atlas image with every preview, and one compressed file per sprite, about 11 KB each.
- The list of valid IDs, in the preset catalog, for processing settings.

A preview is 16x24 pixels in the green mail palette: the 16x16 body at graphics offset `$4C0`, drawn 8 pixels down, then the 16x16 head at offset `$40` over it. This matches the upstream previews apart from their shadow. The same code renders the preview of a local sprite in the browser.

The frontend serves these files as hashed static assets. It loads the atlas when the player opens the sprite list, or with the page if a curated sprite is selected, and loads a sprite's own file when saving a ROM.

## Setting

`link_sprite` is a string at the root of the customization settings: `default`, a curated sprite's ID, or `custom` for a local sprite. Its historical value is `default`. The schema accepts any string, and settings processing checks the ID against the preset catalog, so curated IDs are not listed in the seed vocabulary. An ID must never be reused for another sprite. A stored setting naming a removed sprite falls back to its preset's value with a notice.

The browser remembers one local sprite, in IndexedDB beside the ROM, and choosing another file replaces it. Customization presets and exported settings record only `custom`, not the file. If `custom` is selected and no file is stored, the page explains this and does not save a ROM until the player chooses a file or another sprite.

The CLI accepts a curated ID in its customization settings, and `--link-sprite <file>` for a local file, which `custom` requires.

## Interface

"Link sprite" is the first customization option. It is a combo box showing the selected sprite's preview, name, and author. Typing in it filters the list by name or author. Two options stay at the top of the list: default Link, and "Choose my own from file", which opens the browser's native file picker. Canceling the picker or choosing an invalid file keeps the previous selection, with an error shown for an invalid file. After a valid file is chosen, the combo box shows its preview and the name and author embedded in it.

## Steps

1. Create the sprite repository with the import script and initial import, and add the submodule.
2. Add ZSPR reading and preview rendering, patching, the shared palette patch, ROM map entries, and the CLI's `--link-sprite`. Run the seed corpus and check several sprites in an emulator, including the bunny, each mail and glove, swimming, the file select screen, the map screens, and the ending.
3. Add the catalog builder step, and bundle its outputs in the CLI, the Docker build, and CI.
4. Add the setting: schema, Rust type, default preset, migration, ID check, and CLI lookup.
5. Add the combo box, local file selection, and storage.
6. Move the lasting design into the overview and reference docs, credit the sprite authors, add the changelog entry, and remove this plan.
