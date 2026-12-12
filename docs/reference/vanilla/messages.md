# Message text and fonts

In the Japanese ROM, messages form one stream at `$1C8000–$1CF356`. At boot, `CreateMessagePointers` scans for message terminators and builds an ID-to-address table at `$7F71C0`. Message order determines the IDs. [Bank $1C disassembly](../../../jpdasm/bank_1C.asm)

Bytes `$00–$F5` select glyphs `$000–$0F5`. The remaining codes control rendering, including `$FD xx` for kanji glyph `$100 + xx` and `$FF` for a space. Each of the 512 glyphs has a five-byte row mask in `TextCharMasks` at `$0EB844` and compressed rows in `TextGFX` at `$0E8000`. At boot the renderer builds a glyph-offset table at `$7F5B00`. The masks leave `$0C` bytes free after them in bank `$0E`, and the renderer leaves `$222` bytes at the end of the bank.

Uppercase A–Z occupy `$AA–$C3`. The font includes digits, a comma, question and exclamation marks, apostrophes at `$D8–$D9`, and dots at `$DB–$DC`. Code `$CD` is the Japanese full stop. The ranges labelled lowercase in the disassembly (`$CF–$D7` and `$EC–$F5`) contain red capital letters, with `$D2–$D3` forming a picture glyph.

The Japanese renderer keeps the pen's tile column at `$1CDD` and its pixel offset at `$1CE6`. The two entries in `RenderText_MaskerThing` at `$0EFD7C` advance the left and right parts of a glyph by eight and three pixels. The advance reads are at `$0EF356`, `$0EF3BA`, and `$0EF495`. A 152-pixel row accommodates 14 vanilla characters. The randomizer uses 8-pixel cells. [Bank $0E disassembly](../../../jpdasm/bank_0E.asm) · [Randomizer message patch](../engine/patches.md#messages-and-great-fairy-ponds)

## English font references

The US ROM uses 8×16 2bpp glyphs at `$0E8000` and a one-byte advance per character code at `$0ECADF`, read at `$0ECB8C`. Narrow letters such as I advance three pixels, while M and W advance seven.

ALTTPR's `i18n_en.bin` replaces the Japanese message stream in its original ID order. Its `FontProperties` table associates a code with an optional uncompressed glyph in `newfont.bin`, a width, and flags. Unassigned glyphs use the Japanese artwork. English letters advance eight pixels. Lowercase uses `$D0–$E9`, and punctuation reuses some kana codes. The glyph-fetch hook at `$8EF51B`, advance reads, and tilemap writes implement the font. For runtime text such as hints and item names, `DialogOverride` hooks redirect reads of the parsed buffer at `$7F1200` to a WRAM buffer filled from tables such as `Extra_Text_Table`.
