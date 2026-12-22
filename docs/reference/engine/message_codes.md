# English message codes

[English messages](../../../data/english_messages.json) lists the 395 vanilla messages in their original order, starting with the empty message zero. Each record has a numeric `id`, which is the in-game message ID, a hexadecimal `rom_offset` into the headerless Japanese ROM, a descriptive `label`, and the English `text`. A `null` value marks a message without a rewrite. Records after the vanilla script add messages, such as the Fighter and Golden Sword receipts, and have no `rom_offset`.

Set `"text": ""` to skip a gameplay message everywhere its ID is requested through the ordinary dialogue routines. For example, an empty `pond_item_boomerang` lets the red boomerang pickup finish without a text box or button press. Keep the record so later message IDs retain their positions. Use `"text": null` to display the original Japanese message.

Use empty strings for informational dialogue. A caller that expects a choice still needs an explicit outcome, and menus or cutscenes that drive the text renderer directly need their own logic to skip a prompt or advance a scene.

“Uses” counts occurrences in the 330 supplied rewrites, and “Messages” counts distinct rewrites containing the code. A zero marks a code found only in the Japanese script. Byte sequences are hexadecimal. [Japanese message stream](../../../jpdasm/bank_1C.asm) · [Parser and renderer](../../../jpdasm/bank_0E.asm)

## Layout

The randomizer draws three rows of 19 eight-pixel cells. Spaces count, including the full-width space (`U+3000`) used in the cursor messages. Both kinds of space encode as `FF`. The literal cursor `▶` occupies one cell and encodes as `E4`, and the arrows `↑`, `↓`, `→`, and `←` encode as `E0–E3`. `{GLYPH:F0}–{GLYPH:F3}` draw the diagonal arrows ↗, ↘, ↙, and ↖. Preserve the spacing and the order of row commands, especially in menus that redraw the cursor.

| Code | Bytes | Effect | Uses | Messages |
| --- | --- | --- | ---: | ---: |
| `{L1}` | `F7` | Move to the start of row 1 | 5 | 5 |
| `{L2}` | `F8` | Move to the start of row 2 | 313 | 313 |
| `{L3}` | `F9` | Move to the start of row 3 | 243 | 243 |
| `{SCROLL}` | `F6` | Scroll up one row | 204 | 51 |
| `{WAIT}` | `FA` | Wait for a button press. The usual page break is `{WAIT}{SCROLL}` | 69 | 48 |

## Engine settings

Keep these commands where their effect should occur. Attract mode clears controller input each frame, so its narration uses timed pauses between pages. In the opening sequence, the first picture cue shows the initial plaque and each subsequent pair fades to the next one. The opening scene timer allows about four seconds to read the final line at either text speed. Speed and pause parameters below are the values found in the source; the fast text customization draws every message at speed 0 regardless.

| Code | Bytes | Effect | Uses | Messages |
| --- | --- | --- | ---: | ---: |
| `{SPEED:00}` | `FC 00` | Print immediately | 27 | 27 |
| `{SPEED:01}` | `FC 01` | Set print delay | 0 | 0 |
| `{SPEED:02}` | `FC 02` | Set print delay | 3 | 3 |
| `{SPEED:03}` | `FC 03` | Set print delay | 1 | 1 |
| `{SPEED:06}` | `FC 06` | Set print delay | 2 | 2 |
| `{WINDOW:02}` | `FE 6B 02` | Use the borderless window | 36 | 36 |
| `{POS:00}` | `FE 6D 00` | Position window at the top | 3 | 3 |
| `{POS:01}` | `FE 6D 01` | Position window at the bottom | 23 | 23 |
| `{PAUSE:01}` | `FE 78 01` | Timed pause | 0 | 0 |
| `{PAUSE:05}` | `FE 78 05` | Timed pause | 7 | 4 |
| `{PAUSE:07}` | `FE 78 07` | Timed pause | 1 | 1 |
| `{PAUSE:09}` | `FE 78 09` | Timed pause | 2 | 1 |
| `{SOUND:2D}` | `FE 79 2D` | Play sound effect `2D` | 3 | 3 |
| `{COLOR:07}` | `FE 77 07` | Set the text color in the intro | 4 | 4 |
| `{NOTEXT:00}` | `FE 6E 00` | Set the scroll parameter used in the intro | 1 | 1 |
| `{CMD67}` | `FE 67` | Advance the picture sequence in the attract-mode intro. The Master Sword message also uses this command | 8 | 2 |

## Inserted values and artwork

`{LINK}` expands to the saved name, up to four cells. Each `{VAR:xx}` expands to one decimal digit from the game's packed number and occupies one cell. Each heart occupies two adjacent cells. Picture tiles occupy one cell each and must keep their order.

| Code | Bytes | Contents | Uses | Messages |
| --- | --- | --- | ---: | ---: |
| `{LINK}` | `FE 6A` | Player name | 45 | 44 |
| `{VAR:00}` | `FE 6C 00` | Digit 0 | 2 | 2 |
| `{VAR:01}` | `FE 6C 01` | Digit 1 | 2 | 2 |
| `{VAR:02}` | `FE 6C 02` | Digit 2 | 2 | 2 |
| `{VAR:03}` | `FE 6C 03` | Digit 3 | 2 | 2 |
| `{HEART_1/4}` | `E5 E7` | Quarter heart | 1 | 1 |
| `{HEART_2/4}` | `E6 E7` | Half heart | 1 | 1 |
| `{HEART_3/4}` | `E8 E9` | Three-quarter heart | 1 | 1 |
| `{HEART_4/4}` | `EA EB` | Full heart | 2 | 2 |
| `{GDD}` | `DD` | Hylian script | 9 | 1 |
| `{GDE}` | `DE` | Hylian script | 8 | 1 |
| `{GDF}` | `DF` | Hylian script | 11 | 1 |
| `{GD2}` | `D2` | Wanted-poster tile | 1 | 1 |
| `{GD3}` | `D3` | Wanted-poster tile | 1 | 1 |

The generated Small Key messages also use `{GLYPH:xx}` (`FD xx`), which draws glyph `$1xx` from the Japanese kanji range. The English text leaves these glyphs unused, and menus cannot show them, since BG3 character data holds only glyphs `$00–$FF`. The patcher replaces glyphs from `$100` with two sets of "key" and the digits 1–8, recolored to draw a Small Key number in its HUD color with a `{COLOR:xx}` code that selects the key's BG3 palette; `{COLOR:06}` restores the default text palette. See `KEY_GLYPH_CHARACTERS` in the patch catalog.

## Choices

Cursor messages use these codes to hand control to the game's selection logic. The message stream still needs its normal `FB` terminator after the message body.

| Code | Bytes | Effect | Uses | Messages |
| --- | --- | --- | ---: | ---: |
| `{CHOICE}` | `FE 68` | Choose between the lower two rows | 26 | 26 |
| `{CHOICE2}` | `FE 72` | Choose between the upper two rows | 4 | 4 |
| `{CHOICE3}` | `FE 71` | Choose among all three rows | 4 | 4 |
| `{ITEMSELECT}` | `FE 69` | Open the pond item selector | 0 | 0 |
