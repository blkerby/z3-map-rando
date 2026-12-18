# Dungeon map

The vanilla dungeon map is interface submodule `$03` (module `$0E`), opened with X in a dungeon except Ganon's room. Its stages in `$0200` are: darken and save (`$00`), draw (`$01`, with its own steps in `$020D`), brighten (`$02`), input (`$03`), then the restore stages `$05`-`$08`, which rebuild the room. Addresses below are in the JP 1.0 disassembly in `jpdasm/`.

## Dungeons and floors

`$040C` is the current dungeon's row times two, or `$FF` outside dungeons. Rows index the map tables, the HUD key slots, and the saved dungeon item bits:

| Row | Dungeon | Row | Dungeon |
| --- | --- | --- | --- |
| 0 | Sewers | 7 | Misery Mire |
| 1 | Hyrule Castle | 8 | Skull Woods |
| 2 | Eastern Palace | 9 | Ice Palace |
| 3 | Desert Palace | 10 | Tower of Hera |
| 4 | Agahnim's Tower | 11 | Thieves' Town |
| 5 | Swamp Palace | 12 | Turtle Rock |
| 6 | Palace of Darkness | 13 | Ganon's Tower |

Sewers and Hyrule Castle are separate maps. Their grids overlap on B1 and 1F, and the Sewers include the Sanctuary.

`$A4` is Link's floor: 0 for 1F, 1 for 2F, −1 for B1. Each entrance sets it from `EntranceData_floor` (`$02D16A`, one byte per entrance), and stairs change it. Some dungeons are entered above 1F: Tower of Hera, Agahnim's Tower, and Ganon's Tower on 2F. Agahnim's Tower's 1F has no rooms.

## Tables

- `DungeonMapFloorCountData` (`$0AF5E9`): two bytes per row. The first holds the number of floors above ground in its high nibble and of basements in its low nibble. The second selects the backdrop behind the floor list: bit 0 a mountain, bit 1 the ocean instead of ground.
- `DungeonMapRoomPointers` (`$0AF615`): per row, a pointer in bank `$0A` to its floors, lowest first. Each floor is a 5×5 grid of room IDs, rows top to bottom, 25 bytes (`DungeonMapFloorToDataOffset`, `$0AF605`). `$0F` is an empty cell. A floor's index in this list is the row's basement count plus `$A4`.
- `DungeonMapRoomOrderPointers` (`$0AFBF4`): per row, one byte per nonempty cell in grid order across all floors, selecting the room's entry in `DungeonMap_RoomTemplates` (`$0AF019`).
- `DungeonMap_RoomTemplates`: eight bytes per room, the BG tilemap words of its NW, NE, SW, and SE 8×8 cells, so each room is 16×16 pixels. `$0B00` is a blank cell.
- `DungeonMapBossRooms` (`$0AE817`): the boss room of each row, `$000F` for none, and `DungeonMap_BossRoomFloor` its floor.

## Drawing rooms

A room's quadrant is visited when its bit in the low nibble of the room's saved data (`$7EF000 + 2 * room`) is set: `$08` NW, `$04` NE, `$02` SW, `$01` SE. Each template cell is drawn as follows:

- Visited: the template word as is.
- Not visited, with the dungeon's Map (`$7EF368`): the template word in palette 3 if its palette has bit `$1000` set, and otherwise one palette higher. This dims the cell.
- Not visited, without the Map: blank.

## Graphics and colors

The draw stage sets the sprite graphics set to `$80 | row`, whose four sheets go to characters `$300`-`$3FF`. These characters are shared by BG, at character base `$2000`, and by OBJ's second name table, at VRAM `$5000`. Slot 0 is sprite sheet `$61` for every row, holding:

- `$26`/`$27`: the floor box's left edge and middle. A 32×16 box is `$26`, `$27`, and their horizontal mirrors on top, with the same row vertically flipped below. It uses BG palette 3.
- `$1C`, `$1D`, `$1E`-`$25`: the floor label glyphs "B", "F", and "1" to "8", drawn as OBJ in palette 6, 8 and 5 pixels from the box's top-left.
- `$37`/`$38`: the highlight. It is laid out like the box over the current floor's box, in OBJ palette 6, and blinks every 16 frames. Its color 0 leaves the box's outer edge.

Slots 1-3 hold the room graphics at characters `$340`-`$3FF`. They differ by dungeon, for example sheets `$56` and `$57` for Ganon's Tower.

`PaletteLoad_DungeonMapBG` loads BG palettes 2-7 from `$1BE544`, so palette 3 starts at `$1BE564`. `PaletteLoad_DungeonMapSprite` loads colors 1-7 of OBJ palettes 4-6 from `$1BD70A`, so palette 6 starts at `$1BD726`.

Link's head beside his floor is OBJ character `$000`, from his gameplay graphics. It is 16×16, with attributes `$3E` (priority 3, palette 7), or `$30` while `$0ABD` is set.
