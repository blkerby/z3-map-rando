# Overworld OBJ palette inventory

Companion to the [deferred remapping plan](overworld_sprite_palettes.md). Use this as a checklist for overworld gameplay, especially the interval in which two areas can contribute OAM. Dungeon rooms, endings, file select and unrelated menus have separate graphics lifetimes. The shared effect dispatch tables include their IDs to make exclusions visible.

## Coverage and evidence

- **Tables.** The color words, area selections, 96 distinct placement IDs, 67 nonzero ancilla slots, 22 garnish slots, follower blocks and native receipt IDs 00–4B come from the Japanese 1.0 ROM and local disassembly. Include the randomizer's item and shared Link overrides where noted. Rows are numbered from zero, separately from sprite sheet slots and auxiliary palette IDs.
- **Pixel masks.** For placed sprites and effects, isolated Mesen probes exercised preparation and active handlers over sampled positions, directions, timers and world flags. Decode OAM attributes as row (attribute >> 1) & 7 and tile high bit attribute & 1. Expand large objects into tile offsets 0, 1, 16 and 17. Union the nonzero pixels of those tiles across the associated graphics sets. The [common loader](../../jpdasm/bank_00.asm#L12977) places sheets 01/0B at 40–7F using upper colors and 06 at 80–FF using lower colors. [Sheet 00](../../jpdasm/bank_00.asm#L12138) supplies the static part below 40. Link, equipment, pickups, followers and effects overwrite specific tiles. Area tiles 100–1FF use the [progress-dependent sheets](../../crates/patcher/src/import.rs#L948). An omitted sheet retains previous graphics.
- **Limits.** Masks from probes are observations, with additional entries from draw tables, without guaranteed coverage of every reachable animation. A combined mask can include an impossible pose or sheet combination. A trailing asterisk marks a conservative reservation. A dash on a trigger refers to its own drawing only. Scripts can spawn other objects. Unresolved dynamic paths must remain protected. The ID lists cover the named tables exhaustively. Complete runtime coverage remains unverified.

## Palette contents

Each digit in brackets is one hexadecimal pixel index. P3[9BCD] means row 3 entries 9, 11, 12 and 13. The words below are the unfiltered 15-bit SNES colors, ordered by increasing index. Only index 0 is transparent. A dash means a variable source, or no mask established in a usage table. It never authorizes reuse.

| World | OBJ | 1–7 | 9–F |
|---|---|---|---|
| LW | P0 | 7FFF 0D66 2D58 463D 14A5 3290 1DEB | 14A5 14A5 158D 2211 3234 4AEF 3A0A |
| LW | P1 | 7FFF 08D9 1E07 4ACA 14A5 133F 19DF | 7FFF 1979 14B6 39DC 14A5 66F7 45EF |
| LW | P2 | 7FFF 6949 62EC 6FF4 14A5 7F51 7E4F | 7FFF 5A1F 55AA 76B2 14A5 2ADF 1597 |
| LW | P3 | 7FFF 1AF6 1596 369E 14A5 41FE 2517 | 14A5 14A5 14A5 14A5 14A5 14A5 14A5 |
| LW | P4 | 7FFF 319B 1596 369E 14A5 7E56 65CA | 7FFF 0CD9 1A49 3B53 14A5 1F5F 1237 |
| LW | P5 | Aux 1 | Sword and shield |
| LW | P6 | Aux 2 | 14A5 3A0A 1DE5 2669 3234 5FB6 4AEF |
| LW | P7 | Link | Link |
| DW | P0 | 3676 04EA 12A0 2F80 14A5 21D1 114D | 0C63 08C4 196E 29F2 29F2 366E 21C9 |
| DW | P1 | 7FFF 08D9 1A2F 32F5 14A5 133F 19DF | 7FFF 1979 14B6 39DC 14A5 66F7 45EF |
| DW | P2 | 7FFF 2DC4 66CF 7FD5 14A5 5F50 468A | 7FFF 5A1F 55AA 76B2 14A5 2ADF 1597 |
| DW | P3 | 7FFF 0EFB 1596 369E 14A5 41FE 2517 | 14A5 14A5 14A5 14A5 14A5 14A5 14A5 |
| DW | P4 | 7FFF 319B 1596 369E 14A5 7E56 65CA | 7FFF 0CD9 1A49 3B53 14A5 1F5F 1237 |
| DW | P5 | Aux 1 | Sword and shield |
| DW | P6 | Aux 2 | 08C4 21C9 4DB1 72D3 12B7 4F34 366E |
| DW | P7 | Link | Link |

P1–P4 load zero into index 8. P0, P5 and P6 load their halves separately and skip 8 on the ordinary path. Neither case gives 8 a reliable new value. A remap must install one. P7 includes 8 in the player artwork. The vanilla loaders are in [bank 1B](../../jpdasm/bank_1B.asm#L17568) and [bank 02](../../jpdasm/bank_02.asm#L12870).

### Equipment, player and temporary colors

These are the vanilla word values before custom sprite replacement. Unarmed and unshielded loaders use the Fighter tables. [Gloves](../../jpdasm/bank_1B.asm#L17850) override P7[D] with 52F6 or 0376. The three spell rows are temporary replacements for P6 upper.

| Source | Range | Colors |
|---|---|---|
| Fighter Sword | P5[9AB] | 7FFF 27FF 5E2D |
| Master Sword | P5[9AB] | 7E4E 6FF4 1CF5 |
| Tempered Sword | P5[9AB] | 093B 169F 7E8D |
| Golden Sword | P5[9AB] | 033F 67FF 2640 |
| Fighter Shield | P5[CDEF] | 7FFF 1CE7 7A10 64A5 |
| Fire Shield | P5[CDEF] | 4F5F 1CE7 2E9C 14B6 |
| Mirror Shield | P5[CDEF] | 7399 1CE7 02F9 0233 |
| Green Mail | P7[1–F] | 7FFF 237E 11B7 369E 14A5 01FF 1078 599D 3647 3B68 0A4A 12EF 2A5C 1571 7A18 |
| Blue Mail | P7[1–F] | 7FFF 237E 11B7 369E 14A5 01FF 1078 599D 6980 7691 26B8 437F 2A5C 1199 7A18 |
| Red Mail | P7[1–F] | 7FFF 237E 11B7 369E 14A5 01FF 1078 599D 1057 457E 6DF3 7EB9 2A5C 2227 7A18 |
| Bunny | P7[1–F] | 7FFF 237E 11DA 369E 14A5 01FF 1078 3D97 3647 3B68 0A4A 12EF 567E 1872 7A18 |
| Zap | P7[1–F] | 0000 0EFA 7DD1 0000 7F1A 0000 7F1A 716E 7DD1 40A7 7DD1 40A7 48E9 50CF 7FFF |
| Quake | P6[9–F] | 14C4 2D6B 612E 5DB4 7AD9 77BD 5294 |
| Ether | P6[9–F] | 14C4 2D6B 4DE8 66AE 7F74 77BD 5294 |
| Bombos | P6[9–F] | 14C4 2D6B 011F 01FF 03DF 77BD 5294 |

## Area selections

Each cell lists the P5/P6 lower palette IDs. Area IDs are hexadecimal vanilla parents. Read the Dark World column at parent + $40. FF retains the previous selector, which can depend on the route. The [loader](../../jpdasm/bank_0C.asm#L16043) still reloads both selected halves. The [special map table](../../jpdasm/bank_02.asm#L17798) selects 03/0A for index 80 and 0B/0C for index 81. The ID table includes both.

| Parent | Before rescue | After rescue | After Agahnim | Dark World |
|---|---|---|---|---|
| 00 | 03/0A | 03/0E | 03/0E | 03/05 |
| 02 | 03/0A | 03/02 | 03/02 | 0F/02 |
| 03 | 03/0A | 11/01 | 11/01 | 09/0B |
| 05 | 03/0A | 11/01 | 11/01 | 09/0B |
| 07 | 03/0A | 11/01 | 11/01 | 09/0B |
| 0A | 03/0A | 03/02 | 03/02 | 0F/02 |
| 0F | 03/0A | 03/01 | 03/01 | 07/05 |
| 10 | 03/0A | 03/0A | 03/0A | 0F/02 |
| 11 | 03/0A | 03/0A | 03/0A | 0F/02 |
| 12 | 03/0A | FF/FF | FF/FF | FF/FF |
| 13 | 03/0A | 03/06 | 03/06 | 03/05 |
| 14 | 03/0A | 03/06 | 03/06 | 03/05 |
| 15 | 03/0A | FF/FF | FF/FF | FF/FF |
| 16 | 03/0A | 03/02 | 03/02 | 0F/05 |
| 17 | 03/0A | 03/01 | 03/01 | 07/05 |
| 18 | 03/0A | 03/0A | 03/0A | 0F/02 |
| 1A | 03/0A | 03/0A | 03/0A | 0F/02 |
| 1B | 03/0A | 03/01 | 03/0A | 03/05 |
| 1D | 03/0A | 03/01 | 03/01 | 03/05 |
| 1E | 03/0A | 13/01 | 13/01 | 0F/05 |
| 22 | 03/0A | 03/0A | 03/0A | 0F/02 |
| 25 | 03/0A | 03/01 | 03/01 | 03/05 |
| 28 | 03/0A | 03/0A | 03/0A | 05/01 |
| 29 | 03/0A | FF/FF | FF/FF | FF/FF |
| 2A | 03/0A | 03/0A | 03/0A | 11/00 |
| 2B | 03/0A | FF/FF | FF/FF | 03/05 |
| 2C | 03/0A | FF/FF | FF/FF | 03/05 |
| 2D | 03/0A | 03/01 | 03/01 | 03/05 |
| 2E | 03/0A | 03/01 | 03/01 | 03/05 |
| 2F | 03/0A | 13/01 | 13/01 | 0F/05 |
| 30 | 03/0A | 00/02 | 00/02 | 03/07 |
| 32 | 03/0A | FF/FF | FF/FF | FF/FF |
| 33 | 03/0A | 03/01 | 03/01 | 03/05 |
| 34 | 03/0A | 03/01 | 03/01 | 03/05 |
| 35 | 03/0A | 03/01 | 03/01 | 03/05 |
| 37 | 03/0A | 03/01 | 03/01 | 03/05 |
| 3A | 03/0A | FF/FF | FF/FF | FF/FF |
| 3B | 03/0A | 03/01 | 03/01 | 03/05 |
| 3C | 03/0A | 03/01 | 03/01 | 03/05 |
| 3F | 03/0A | 03/01 | 03/01 | 03/05 |

| ID | 1–7 |
|---|---|
| 00 | 7FFF 7B14 5C92 791A 14A5 02BF 11BD |
| 01 | 7FFF 32DB 00B6 263E 14A5 5694 39AD |
| 02 | 7FFF 0551 5D8D 7272 14A5 0EFD 0DF6 |
| 03 | 7FFF 237E 1175 369E 14A5 1B71 1E60 |
| 05 | 7FFF 0975 34D2 51B9 14A5 2EDF 11FC |
| 06 | 77BD 08FC 09D4 12DC 14A5 4ED8 29D1 |
| 07 | 7FFF 1966 0D9C 02BB 14A5 4B0A 2E28 |
| 09 | 7FFF 5A3C 626E 7F34 0000 7F3F 6E9E |
| 0A | 7FFF 08D9 1175 369E 14A5 231A 0E33 |
| 0B | 7FFF 0914 1665 5F6E 14A5 267F 15B9 |
| 0C | 7FFF 5929 117B 22BF 14A5 7EB5 75CF |
| 0E | 7FFF 4118 1636 3B1D 14A5 1F52 120D |
| 0F | 7FFF 369B 228B 3F72 14A5 35BC 2115 |
| 11 | 7FFF 5E5F 0972 2638 14A5 7636 512F |
| 13 | 7FFF 5A94 08D7 219D 14A5 1698 0591 |

## Placed sprites

The list covers every distinct ID in the 40 ordinary parent lists across the four states, plus the pedestal and Zora lists at $09CA01. Areas are the union of placements across states. An ID can name a controller or an object which becomes a different sprite. The mask includes secondary objects such as the shadow. A mask combined over multiple graphics sets can overstate the colors needed at any single placement. See [overworld sprite lists](../../jpdasm/bank_09.asm#L14722) and [active handlers](../../jpdasm/bank_06.asm#L4199).

| ID | Object | Areas | Indices | Notes |
|---|---|---|---|---|
| 00 | Raven | 00 0A 0F 34 35 37 3A 3B 3C 4A 5E 6F 70 | P4[123456D] |  |
| 01 | Vulture | 30 | P4[D] P5[1234567] |  |
| 08 | Octorok | 1E 25 2E 33 34 35 3B 3C 3F 57 75 77 7F | P4[D] P6[1234567] | LW P6[12345], DW P6[234567] in the sampled frames |
| 0A | Octorok 4Way | 0F 1E 2D 33 35 3B 3C 3F | P4[D] P6[12345] |  |
| 0B | Cucco | 11 18 22 50 58 62 | P4[1234567D] |  |
| 0D | Buzzblob | 00 02 0A 16 17 35 | P4[D] P5[1567] |  |
| 0E | Snapdragon | 40 42 53 5B 5D 5E 6C 6F | P4[1234567D] |  |
| 0F | Octoballoon | 3F | P4[D] P6[12345] |  |
| 11 | Hinox | 53 54 55 5A 5B 5D 5E 65 6C 6D 7A 7C | P2[9BCD] P3[1234567] P4[D] |  |
| 12 | Moblin | 42 4A 50 51 52 53 58 5A 5B 5D 5E 65 6B 6C 73 74 7B | P4[1234567D] |  |
| 14 | Thieves Town Grate | 58 | — | Grate interaction, no direct art seen |
| 17 | Bush Hoarder | 00 02 0A 3C | P3[1345] P4[9BC] P6[9BC] | Hoarder body moved to P3 by patch |
| 19 | Poe | 14 50 58 | P1[167] P4[D] P6[1234567] |  |
| 1A | Smithy | 69 | P4[1234567D] | Frog state |
| 1D | Flute Quest | 18 2A | — | Flute trigger, see effects 36–38 |
| 22 | Ropa | 40 4A 4F 53 54 55 56 5B 5E 6B 6C 6D 6E 72 75 7A 7B 7C | P1[234567] P4[D] |  |
| 25 | Talking Tree | 50 58 5A 5D 6B 72 | P0[1234567] | Eyes and mouth |
| 27 | Deadrock | 03 05 07 | P4[D] P5[123456] |  |
| 2A | Sweeping Lady | 18 | P3[1234567] P4[D] | Patched from P7 |
| 2B | Hobo | 80 | P4[1234567] |  |
| 2C | Lumberjacks | 02 | P4[13567] P5[1234567] |  |
| 2E | Flute Kid | 2A 6A | LW P5[1234567] / DW P0[134567] | P5 fade in the grove |
| 2F | Race Game Lady | 28 | P3[134567] P4[D] |  |
| 30 | Race Game Guy | 28 | P4[1234567D] |  |
| 33 | Rupee Pull | 00 0A 1B 1E 34 47 4A 5B 74 7C | — | Trigger, see drops D9–DB |
| 34 | Young Snitch | 18 | P4[D] P6[134567] |  |
| 36 | Witch | 16 | P4[123456] P6[23567] |  |
| 37 | Waterfall | 0F 43 | P0[1234567]* P2[1234567]* | Waterfall trigger, see effect 41. Bat crash has separate art |
| 39 | Locksmith | 3A | P3[1234567] P4[D] |  |
| 3B | Bonk Item | 02 | P0[257] | Lumberjack tree |
| 3C | Kid in Kakariko | 18 | P4[134567D] P5[134567] |  |
| 3D | Old Snitch | 18 | P4[134567D] |  |
| 3E | Rock Hoarder | 3A | P3[1345] P6[9AEF] | Hoarder body moved to P3 by patch |
| 3F | Tutorial Guard | 1B 2B 2C | P4[12567D] P6[1234567] |  |
| 40 | Lightning Gate | 1B | P1[1234567] |  |
| 41 | Blue Guard | 00 0A 10 11 12 13 14 15 18 1A 1B 1D 1E 25 28 29 2B 2C 2D 2E 2F 32 34 3B 3C 52 58 5D 6D 6E 72 75 7C | P4[1234567D] |  |
| 42 | Green Guard | 10 11 12 13 14 1A 1B 22 2B 2C 2D 32 | P4[1345D] P5[1234567] |  |
| 43 | Red Spear Guard | 15 18 1A 1B 1E | P3[1234567] P4[1345D] |  |
| 45 | Charging guard | 15 17 1A 1B 1D 1E 25 29 2D 2E 2F 35 3A 3C 51 | P3[1234567] P4[1345D] |  |
| 46 | Blue Archer | 1D 2D 33 34 35 3B | P4[12345679BDEF] P6[125] |  |
| 47 | Green Bush Guard | 33 34 3B 3C | P1[345] P4[9BDEF] P5[1234567] P6[125] | Includes exposed archer and arrow |
| 48 | Red Javelin Guard | 14 1B | P3[1234567] P4[125D] |  |
| 49 | Red Bush Guard | 1B | P1[345] P3[1234567] P4[125D] |  |
| 4A | Bomb Guard | 1B | P3[1234567] P4[9BCD] |  |
| 4B | Green Knife Guard | 1B | P4[D] P5[1234567] | Before rescue |
| 4C | Geldman | 30 | P6[12567] |  |
| 4D | Toppo | 34 3B | P1[345] P4[134567] |  |
| 51 | Armos Statue | 1E 2F | P0[134567] P1[134567] P2[134567] P3[134567] P4[134567D] P5[134567] P6[134567] P7[134567] | Includes waking flash through all rows |
| 52 | King Zora | 81 | P2[1234567] |  |
| 55 | Zora / Fireball | 0F 2D 2E 35 37 3F 4F 56 57 70 75 77 7F 81 | P1[1234567] P2[1234567] P3[167] | Includes attack frames, separate from walking Zora |
| 56 | Walking Zora | 81 | P2[1234567] |  |
| 57 | Desert Statue | 30 | P0[234567] |  |
| 58 | Crab | 0F 1D 35 37 3C | P4[D] P5[1234567] |  |
| 59 | Lost Woods Bird | 80 | P4[D] P5[12567] |  |
| 5A | Lost Woods Squirrel | 80 | P4[D] P6[1234567] |  |
| 62 | Mastersword | 80 | P4[124567] | Sword only, see pedestal event |
| 74 | Running Boy | 18 | P3[1234567] P4[D] | Patched body |
| 75 | Bottle Merchant | 18 | P4[1234567D] |  |
| 79 | Bee | 00 0A 13 18 1D 2E 55 56 6E | P3[124567] | Live bee after hive breaks |
| 9E | Haunted Grove Ostrich | 2A | P3[1234567] P4[D] |  |
| 9F | Haunted Grove Rabbit | 2A | P3[1567] P4[D] |  |
| A0 | Haunted Grove Bird | 2A | P4[1234567D] |  |
| A8 | Green Zirro | 73 74 75 7F | P4[D] P5[1234567] |  |
| A9 | Blue Zirro | 73 75 77 7B | P4[1234567D] |  |
| AA | Pikit | 40 73 74 75 7B 7F | P4[D] P6[1234567] |  |
| AC | Apple | 0A 10 13 15 1B 1D 6E 74 | P1[1234567] | Apple after release |
| B3 | Pedestal Plaque | 30 80 | — | Plaque interaction |
| B4 | Purple Chest | 62 | P4[12567D] |  |
| B6 | Kiki | 5E | P4[1234567D] | Follower cache |
| B9 | Bully / Pink Ball | 43 | P1[1] P4[D] P5[124567] |  |
| BA | Whirlpool | 0F 12 15 1B 33 35 3F 55 7F | P2[12567] |  |
| C0 | Catfish | 4F | P5[1234567] |  |
| C4 | Thief | 00 58 | P4[D] P6[1234567] |  |
| C5 | Medusa | 14 | — | Grave trigger becomes 19 outside |
| C9 | Tektite / Firebat | 03 05 | P3[134567] P4[134567D] |  |
| CF | Swamola | 70 | P6[1234567] |  |
| D0 | Lynel | 45 | P4[D] P6[1234567] |  |
| D1 | Bunnybeam / Smoke | 22 | P2[167] | Chimney child uses $04 attributes at $1D85C4 |
| D2 | Flopping Fish | 3B | P2[9BCDE] |  |
| D3 | Stal | 4A 4F 51 52 53 55 57 5A 5D 65 6D 6F 75 77 7B 7C | P6[9AEF] |  |
| D4 | Landmine | 30 32 | P2[9BCD] |  |
| D5 | Digging Game Guy | 68 | P4[D] P5[1234567] P6[2567] |  |
| D8 | Heart | 1A 32 | P1[9BC] P4[D] |  |
| DA | Blue Rupee | 18 1A 55 6E | P2[9BCD] P4[D] |  |
| DB | Red Rupee | 18 2A 54 | P1[9BCD] P4[D] |  |
| DC | Bomb Refill 1 | 11 32 54 | P2[9BCD] P4[D] |  |
| DD | Bomb Refill 4 | 32 | P2[9BCD] P4[D] |  |
| DE | Bomb Refill 8 | 13 | P2[9BCD] P4[D] |  |
| E0 | Large Magic Decanter | 10 | P4[BCDEF] |  |
| E3 | Fairy | 05 12 15 18 1A 1E 2B 2E 32 34 42 51 54 5B 5E | P4[1234567D] |  |
| E7 | Mushroom | 00 | P4[ADEF] | Pickup artwork can change |
| E8 | Fake Master Sword | 00 | P4[124567] |  |
| EB | Heart Piece | 03 05 28 30 35 3B 4A 5B 81 | P1[1257] P4[D] | Vanilla only, see pickups |
| F2 | Medallion Tablet | 03 30 | P0[2567] |  |
| F3 | Overlord Marker | 03 18 | — | Position target at $09C01E, no direct OBJ |
| F4 | Boulder Spawner | 03 | — | Spawns C2 via $09B714 |

## Followers, equipment and recurring objects

Follower masks cover all 32 cached tiles, including unused poses. Cross-reference the [cache loader](../../jpdasm/bank_00.asm#L9714), [palette selectors](../../jpdasm/bank_09.asm#L8184) and [patch overrides](../../patches/src/shared_link_palette.asm).

| Follower | Character | Indices |
|---|---|---|
| 01 | Zelda | P4[1234567] |
| 02–04, 0B | Old man variants | P4[1234567] |
| 06 | Maiden | P7[1234567] vanilla, P5[1234567] patched, dungeon |
| 07, 08 | Frog and smith | P4[1234567] |
| 09 | Locksmith | P3[1234567] |
| 0A | Kiki | P4[1234567] |
| 0C | Purple chest | P4[124567] |
| 0D | Super Bomb | P4[1245], P0–P7[1245] on the countdown at $09AB0D |
| 00, 05 | Absent or telepathy | No ordinary follower body |

| User | Indices | Source or condition |
|---|---|---|
| Link, bunny, glove colors, electrocution and custom sprites | P7[123456789ABCDEF]* | Reserve the full row. See [Link graphics](../reference/link_sprites.md) |
| Sword and shield | P5[9AB] and P5[CDEF] | Equipment loaders at $1BED03 and $1BED29, including equipment changes |
| Link and enemy shadows | P4[D] | Common shadow $6C, small $28, falling $38. See $0D85CF |
| Grass and shallow water under Link | P1[345] P2[1267] | $0D85E3–$0D85ED |
| Death poof | P2[167] | Character and property tables at $06FAF0 and $06FB10 |
| C2 falling boulder | P0[2567] P4[D] | $09B738, parent 03 |
| 0C Octorok stone | P6[1567] | Spawned by 08/0A. Crumbling uses P6[567] at $06D68B |
| 10 small Octoballoon | P4[D] P6[134567] | Child of 0F |
| 0D electric Buzzblob | Body [1567] with row XOR 5, 1, 4, 1 | $06D89E–$06D8B3. With normal P5 this selects P0, P4, P1, P4. Changing the base changes the flash too. |
| 0D Cukeman | P4[15] eyes, P7[567] mouth, P6[1567] body before flashes | $1AFA61–$1AFA72 overrides both base attributes. Tiles $1F3 and $1E0 use separate selectors. The body shares normal Buzzblob tiles. |
| 45 charging guard | See 45 | Can be summoned by a snitch at $09C032. Guard probes at $05C15D are collision logic. |
| 4A enemy bomb | P0–P7[9BCD] fuse, P1[1267] explosion | Hinox, bomb guard and talking tree. See $06AD58, $05BF27 and $05C0F3. |
| 55 fireball | P3[167] or P2[167] | Tile 8D. Selectors at $0DDA38 and $1EDBD3. Tail uses garnish 08. |
| A5 Lynel projectile | P1[167] | $1D8758 spawns the projectile form at $1E92E7. Tiles C2, C3, D3 and D4 at $1E93C3. |
| A8 Zirro bomb | P1[567] falling and P1[167] explosion | Both Zirros spawn A8 with attributes 03 at $1E8FD9. Falling tile $1FF is separate from their shared bodies. |
| E6 stolen shield | P7[12567] in isolated sample | Verify the equipment-specific override when a Pikit actually drops a shield. |
| 1B arrow | P4[9BDEF] | Normal sample, guard bow can use P6[125] separately |
| 6C mirror portal | P2[9ACDEF] | Ordinary gameplay. Map markers have separate palettes |
| 79/B2 bees | P3[124567] | E4 and F4 on the fixed sheet, $0DB359 base attributes |
| D9, DA, DB rupees | P4[9BCD], P2[9BCD], P1[9BCD] plus P4[D] | Animated $60 tiles 0–2 and 16–18, $00D2D9 |
| DF small magic | P4[BCDEF] | See E0 for large magic |
| E1/E2 arrows | P2[9BCDE] P4[D] | Refills |
| EC lifted and thrown objects | P4[D] P6[9D] | Sample only. Also see garnish 16 and P0/P6 environment rows |
| Damage flash | P0–P7 at the affected tile’s own indices | Timer at $068488 XORed with OAM flags at $06E468. Reindexing changes flash colors too |
| Pedestal pendants | P2, P0, P3[1234567]* | Patched selectors at $858933–$85893D, special area 80 |
| Equipment in hand, net, cane, bow, book, shovel and rods | Dynamic upper indices 9–F* | See the cache inventory below. The same tile number displays different artwork over time |

## Ancillae

The [dispatch table](../../jpdasm/bank_08.asm#L743) includes dungeon effects and unused IDs for completeness. Dashes on such entries mean no overworld mask established. Spell sheets replace common tiles and load their own P6 environment colors via [LoadChrHalfSlot](../../jpdasm/bank_00.asm#L12352). Their masks cover the whole replacement sheet.

| ID | Effect | Indices or dependency |
|---|---|---|
| 01 | Somaria Bullet | P1[167] |
| 02 | Fire Rod Shot | P1[1267] |
| 03 | Unused | — |
| 04 | Beam Hit | P1[167] |
| 05 | Boomerang | P1[1267] P2[BCD] |
| 06 | Wall Hit | P1[1267] |
| 07 | Bomb | P0–P7[9BCD] fuse, P1[1267] explosion, P4[D] shadow |
| 08 | Door Debris | — |
| 09 | Arrow | P1[9BDEF] P2[1679BDEF] |
| 0A | Lodged Arrow | See 09 for arrow art |
| 0B | Ice Rod Shot | P2[167] |
| 0C | Sword Beam | P2[167] at $1CF70D, then 04 |
| 0D | Spin Attack Full Charge Spark | P1[16] |
| 0E | Blast Wall Explosion | — |
| 0F | Blast Wall Explosion | — |
| 10 | Blast Wall Explosion | — |
| 11 | Ice Rod Wall Hit | P2[1] |
| 12 | Blast Wall Explosion | — |
| 13 | Ice Rod Sparkle | P2[167] |
| 14 | Bad Pointer | — |
| 15 | Splash | P2[1267] |
| 16 | Hit Stars | P2[6] |
| 17 | Shovel Dirt | P2[EF] |
| 18 | Ether Spell | P6[9BCDE] |
| 19 | Bombos Spell | P6[9BCDE] |
| 1A | Powder Dust | P1[9BC] P2[9BC] P4[9BC] |
| 1B | Sword Wall Hit | P1[1267] |
| 1C | Quake Spell | P6[9BCD] |
| 1D | Screen Shake | Camera only |
| 1E | Dash Dust | P2[167] |
| 1F | Hookshot | P1[9BCDEF] |
| 20 | Blanket | — |
| 21 | Snore | — |
| 22 | Item Get | See receipts |
| 23 | Link Poof | P2[167] |
| 24 | Gravestone | P6[1567] in area 14, $08EE0B |
| 25 | Bad Pointer | — |
| 26 | Sword Swing Sparkle | P2[167] |
| 27 | Duck | P4[D] shadow, sheet 58 first half [124567]* |
| 28 | Wish Pond Item | P2[1267] P4[D] and item art |
| 29 | Milestone Item Get | See receipts and milestone palette override |
| 2A | Spin Attack Sparkle A | P1[1267] P2[167] |
| 2B | Spin Attack Sparkle B | P1[167] P2[167] |
| 2C | Somaria Block | P1[12567] |
| 2D | Somaria Block Fizz | P3[1267] across fizz tiles |
| 2E | Somaria Block Fission | P1[167] P3[167] |
| 2F | Lamp Flame | P1[1267] |
| 30 | Byrna Windup Spark | P1[1267] P2[167] |
| 31 | Byrna Spark | P1[167] P2[167] using 2B art |
| 32 | Blast Wall Fireball | P1[167] |
| 33 | Blast Wall Explosion | — |
| 34 | Skull Woods Fire | P1[1267] at $08EEF8 and $08F0BD |
| 35 | Master Sword Get | P2[4] in isolated sample, check the cutscene graphics |
| 36 | Flute | P2[9BCD] |
| 37 | Weathervane Explosion | P6[9D] for wood, $08D1AA |
| 38 | Cutscene Duck | P1[124567]* P4[D] |
| 39 | Somaria Platform Poof | — |
| 3A | Big Bomb Explosion | P1[12679BCD] in sample, also follower 0D |
| 3B | Sword Up Sparkle | P2[1267] |
| 3C | Spin Attack Charge Sparkle | P2[167] |
| 3D | Item Splash | P2[1267] |
| 3E | Rising Crystal | — |
| 3F | Bush Poof | P2[167] |
| 40 | Dwarf Poof | P2[167] |
| 41 | Waterfall Splash | P2[1267] at $08EC89 |
| 42 | Happiness Pond Rupees | Animated rupees, see drops |
| 43 | Ganon’s Tower Cutscene | P2[167] and P6[BCEF] crystal art, see receipt 20 |

## Garnishes

All entries in the [secondary effect dispatch table](../../jpdasm/bank_09.asm#L10016) are listed. Many are boss or dungeon effects. A parent can supply attributes or change the artwork. For those, the overworld study does not infer colors from a zeroed parent slot.

| ID | Effect | Indices or dependency |
|---|---|---|
| 01 | Fire Snake Tail | — |
| 02 | Mothula Beam Trail | — |
| 03 | Falling Tile | — |
| 04 | Laser Trail | — |
| 05 | Simple Sparkle | P2[16] |
| 06 | Zoro Trail | — |
| 07 | Babasu Flash | — |
| 08 | Kholdstare Trail | Also fireball tail at $09B035, [167] with parent-dependent row |
| 09 | Lightning Trail | Flash across P0–P7, depends on area sheet |
| 0A | Cannon Smoke | P2[167] P7[167] in sample |
| 0B | Water Trail | P2[167] |
| 0C | Trinexx Ice Breath | — |
| 0D | Null | — |
| 0E | Trinexx Fire Breath | — |
| 0F | Blind Laser Trail | — |
| 10 | Ganon Bat Flame | — |
| 11 | Withering Ganon Bat Flame | — |
| 12 | Sparkle | P2[167] |
| 13 | Pyramid Debris | P2[9ACDEF] on common sheet, check event sheet |
| 14 | Kakariko kid dash dust | P2[167] |
| 15 | Arrghus Splash | P2[1267] |
| 16 | Thrown Item Debris | P1[345] for E2/F2 at $09F1E3. Other fragments inherit attributes at $09F149, see below |

For garnish 16, tiles 48, 58, 59 and 4E each use 9ABCDEF across the two common sheets. The alternate F2 uses 345. The parent selects the row. Do not classify a synthetic parent value of zero as proof of a P0 consumer.

## Link's dynamic item graphics

Masks cover both rows of each cached frame group. [Cache sources](../../jpdasm/bank_00.asm#L9305) start at $00D25D. [Weapon attributes](../../jpdasm/bank_0D.asm#L327) can be overridden by [rod and cane selection](../../jpdasm/bank_0D.asm#L4393). P1 is the usual held-tool selector. The book uses P4. Some tool frames are also used by ancillae.

| Cache group | Sheet | Rows | Indices |
|---|---|---|---|
| Fire / Ice Rod | 00 | 1,2 | 9BCD |
| Hammer | 00 | 1 | 9ADE |
| Bow | 00 | 1 | 9AD |
| Shovel | 5F | 1 | 9ACDEF |
| Sleep and notes | 5F | varies | 9D |
| Powder | 5F | 1,2,4 | 9BC |
| Hookshot | 00 | 1 | 9BCDEF |
| Net | 60 | 1 | 9ADEF |
| Somaria / Byrna | 60 | 1,2 | 9BCD |
| Book | 5F | 4 | 9BCDEF |

## Item pickups and receipts

These are the patcher’s item graphics, with narrow entries restricted to the left tile column. The [native table](../../jpdasm/bank_09.asm#L916), [patcher](../../crates/patcher/src/items.rs#L70) and [overrides](../../patches/src/item_receipt_tables.inc) supply the selections. Preview differences use [equipment remaps](../../patches/src/item_graphics.inc#L261). Graphics 24 includes animation frames 25 and 26. Resolve progressive items first. Preview 49 uses 00 and preview 50 uses 01. Locations can receive different artwork, including the E0/E1/F0/F1 slot and the 24/25/34/35 slot. See [pickup VRAM](../reference/engine/vram.md#randomized-pickup-graphics).

| Receipt | Item or family | GFX | Receipt indices | Preview if different |
|---|---|---|---|---|
| 00 | Fighter Sword | 06 | P5[9BD] | P2[9BD] |
| 01 | Master Sword | 18 | P5[9ABD] | P2[BCDF] |
| 02 | Tempered Sword | 18 | P5[9ABD] | P1[BCDF] |
| 03 | Golden Sword | 18 | P5[9ABD] | P4[9BDE] |
| 04 | Fighter Shield | 2D | P5[CDEF] | P2[9BCD] |
| 05 | Fire Shield | 20 | P5[CDEF] | P1[ABCD] |
| 06 | Mirror Shield | 2E | P5[CDEF] | P4[9DEF] |
| 07 | Fire Rod | 09 | P1[9BCDE] |  |
| 08 | Ice Rod | 09 | P2[9BCDE] |  |
| 09 | Hammer | 0A | P1[9ADEF] |  |
| 0A | Hookshot | 08 | P1[9BCDEF] |  |
| 0B | Bow | 05 | P1[9AD] |  |
| 0C | Boomerang | 10 | P2[BCD] |  |
| 0D | Powder | 0B | P2[ADEF] |  |
| 0E | Bottle Refill (Bee) | 2C | P2[9ACDEF] |  |
| 0F | Bombos | 1B | P4[DEF] |  |
| 10 | Ether | 1A | P4[DEF] |  |
| 11 | Quake | 1C | P4[DEF] |  |
| 12 | Lamp | 14 | P1[9BCDEF] |  |
| 13 | Shovel | 19 | P1[ADEF] |  |
| 14 | Flute | 0C | P2[9BCD] |  |
| 15 | Somaria | 07 | P1[BCD] |  |
| 16 | Bottle | 1D | P1[9D] |  |
| 17 | Heart Piece | 2F | P1[9BCD] |  |
| 18 | Byrna | 07 | P2[BCD] |  |
| 19 | Cape | 15 | P1[9ABCD] |  |
| 1A | Mirror | 12 | P2[9BCDEF] |  |
| 1B | Glove | 0D | P1[9ADEF] |  |
| 1C | Mitts | 0D | P4[9ADEF] |  |
| 1D | Book | 0E | P4[9BCDEF] |  |
| 1E | Flippers | 11 | P2[9BCD] |  |
| 1F | Pearl | 17 | P1[9BCD] |  |
| 20 | Crystal | 28 | P6[BCEF] |  |
| 21 | Net | 27 | P1[9ADEF] |  |
| 22 | Blue Mail | 04 | P2[9BCDEF] |  |
| 23 | Red Mail | 04 | P1[9BCDEF] |  |
| 24 | Small Key | 0F | P2[DEF] |  |
| 25 | Compass | 16 | P2[9ABCDE] |  |
| 26 | Heart Container From 4/4 | 03 | P1[9BC] |  |
| 27 | Bomb | 13 | P2[9BCD] |  |
| 28 | 3 Bombs | 01 | P2[9BCD] |  |
| 29 | Mushroom | 1E | P4[ADEF] |  |
| 2A | Red Boomerang | 10 | P1[BCD] |  |
| 2B | Full Bottle (Red) | 00 | P1[9BCD] |  |
| 2C | Full Bottle (Green) | 00 | P4[9BCD] |  |
| 2D | Full Bottle (Blue) | 00 | P2[9BCD] |  |
| 2E | Potion Refill (Red) | 00 | P1[9BCD] |  |
| 2F | Potion Refill (Green) | 00 | P4[9BCD] |  |
| 30 | Potion Refill (Blue) | 00 | P2[9BCD] |  |
| 31 | 10 Bombs | 30 | P2[9BCD] |  |
| 32 | Big Key | 22 | P4[9DEF] |  |
| 33 | Map | 21 | P4[9DEF] |  |
| 34 | 1 Rupee | 24 | P4[9BCD] |  |
| 35 | 5 Rupees | 24 | P2[9BCD] |  |
| 36 | 20 Rupees | 24 | P1[9BCD] |  |
| 37 | Green Pendant | 23 | P4[9BCDE] |  |
| 38 | Blue Pendant | 23 | P1[9BCDE] |  |
| 39 | Red Pendant | 23 | P2[9BCDE] |  |
| 3A | Tossed Bow | 29 | P2[9ACDEF] |  |
| 3B | Silvers | 2A | P1[9ACD] |  |
| 3C | Full Bottle (Bee) | 2C | P2[9ACDEF] |  |
| 3D | Full Bottle (Fairy) | 2B | P2[9ABCDEF] |  |
| 3E | Boss Heart Container | 03 | P1[9BC] |  |
| 3F | Sanctuary Heart Container | 03 | P1[9BC] |  |
| 40 | 100 Rupees | 34 | P4[9BCD] |  |
| 41 | 50 Rupees | 35 | P4[9BCD] |  |
| 42 | Heart | 31 | P1[9BC] |  |
| 43 | Arrow | 33 | P2[9BCDE] |  |
| 44 | 10 Arrows | 02 | P2[9BCDE] |  |
| 45 | Small Magic | 32 | P4[BCDEF] |  |
| 46 | 300 Rupees | 36 | P4[9BCD] |  |
| 47 | 20 Rupees Green | 37 | P4[9BCD] |  |
| 48 | Full Bottle (Good Bee) | 2C | P2[9ACDEF] |  |
| 49 | Tossed Fighter Sword | 06 | P5[9BD] | see 00 |
| 4A | Flute (Activated) | 0C | P2[9BCD] |  |
| 4B | Boots | 38 | P1[9BCDE] |  |
| 4E | Half Magic | 39 | P4[9BCDEF] |  |
| 51 | Bomb capacity | 3A | P2[9BD] |  |
| 53 | Arrow capacity | 3B | P4[9DF] |  |
| B8 | Fairy refill | 2B | P2[9ABCDEF] |  |
| B9 | Golden bee refill | 2C | P2[9ACDEF] |  |
| Key | Small key | 0F | P2[DEF] |  |
| Compass | Dungeon / overworld | 16 | P2[9ABCDE] |  |
| Big key | Dungeon | 22 | P4[9DEF] |  |
| Map | Dungeon / overworld | 21 | P4[9DEF] |  |
| 5A | Nothing | 3C | Transparent |  |

## Other palette changes and unresolved paths

| Path | What to protect |
|---|---|
| Main and auxiliary loading | P1–P4[1–F], P0/P5/P6[1–7] and P0/P6[9–F] are separate loads. Preserve untouched FF selections. See [transition hook](../../patches/src/overworld_assets.asm#L994). |
| Player and equipment in color math rooms | $0ABD changes Link's row and swaps both halves of P0/P7 and the upper halves of P3/P5. Sword, tip, shield and shadow can use P3. See [selection](../../jpdasm/bank_0D.asm#L4014) and [swap](../../jpdasm/bank_02.asm#L21815). Check the return to outdoors. |
| Dark room item lift | [Milestone code](../../patches/src/item_graphics.inc#L810) uses P3[89ABCDEF] for upper P4–P7 item colors. Do not install an unconditional global P3 replacement. |
| Rain, lightning and filters | [Rain handling](../../patches/src/overworld_bg_tilemaps.asm#L1027) distinguishes P0–P3 from P4–P7 and sometimes leaves the lower half of P1 bright at the castle. Check displayed as well as source colors. |
| Flute Boy and ponds | P5[1234567] can be filtered and restored independently at $00EC22/$00EC3D. Moving a consumer without moving the fade changes the animation. |
| Spells and environment | P6[9ABCDEF] can be replaced even when an area's lower P6 is unchanged. Check the common sheet restoration after all three medallions. |
| Maps and progress screens | These replace gameplay graphics or colors, including P5 and P6 markers and the Link head. See the [VRAM reference](../reference/engine/vram.md). Check exit reloads. |
| Probes, carried objects, drops and projectiles | A parent's palette can be inherited, XORed or replaced. Verify guard probes, thrown bushes and rocks, arrows, bombs, Zora and Lynel shots, transformed Buzzblobs, enemy death and prize animation in live scenes. A placed ID list cannot establish those lifetimes. |

For a release decision, capture all visible OBJ entries together with the actual VRAM and CGRAM for each frame of the affected scenes. Attribute each entry to the draw routine, including player equipment and spawned children. Resolve every read of P3[8AEF] and every alternate palette for a remapped tile before treating those four entries as free. Verify on a patched seed as well as vanilla. These checks remain deferred.
