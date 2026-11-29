# Inject the English message script

Rebuild the vanilla message stream in bank `$1C` and keep the randomizer's existing message resolver. The [imported script](../data/english_messages.json) supplies 330 rewrites for 394 entries. All 394 source offsets match the Japanese disassembly at game ID `id + 1`, from `$0001` through `$018A`. Game ID `$0000` is a single `FB` at PC offset `0xE0000`.

## Resolve the script gaps

- Decide how to handle the 64 entries with `text: null`. They include signs, pond messages, two Hylian inscriptions and fortune-teller dialogue. For a first playable build, copy their original encoded bodies from the player's ROM and preserve their glyphs. Review which are reachable or superseded before writing additional English text. Keep every ID slot, including the initial empty message.
- Review `intro_main` against the attract-mode sequence. Its Japanese text has seven `{CMD67}` picture cues and the rewrite has none. Choose their placement against the new narration if the original sequence is wanted.

## Encode and install the stream

1. Keep the existing 8-pixel font and 19-cell layout. Choose lowercase and punctuation artwork for the characters the script uses, including `+`, `-`, `:` and `;`. Extend the existing font repacker to put the new glyphs in unused slots. Check candidate slots against retained Japanese text, player names, custom receipts and picture tiles. Use extended glyph slots if single-byte slots are insufficient. Verify the packed data ends before the mask table. [Font repacker](../crates/patcher/src/graphics.rs) · [Vanilla font and renderer](../docs/vanilla/messages.md)
2. Encode authored text during patch catalog construction, keeping the original offset for each missing rewrite. Use the [message code table](../docs/engine/message_codes.md), preserve literal spacing and explicit row breaks, and report an unknown glyph or command with the entry's ID and label. Include the script in the catalog builder's input tracking. Both native and browser patching can then consume the same records. [Catalog builder](../crates/catalog_builder/src/patches.rs)
3. In the shared ROM patcher, emit the empty message, then each body in game-ID order with one `FB` terminator. Source offsets locate original bodies in the input ROM. Their end is the next source offset, or PC `0xE7356` for the last entry. Write the resulting stream starting at `$1C8000`. With one byte per literal glyph and original bytes for the 64 gaps, the stream would use 20,851 of the 29,526 available bytes. Measure again with the final glyph map. [Shared patch path](../crates/patcher/src/rom.rs)
4. Patch the end-address operand of the compare at `$1CF3CC` to the first address after the new stream. The boot scan stops on exact equality and builds the existing 16-bit pointers at `$7F71C0`. Leave the command-length tables starting at `$1CF356` intact. Record the stream and operand in `patches/rom_map/`. Consider relocation only if the final stream exceeds that boundary. [Boot pointer builder](../jpdasm/bank_1C.asm)
5. Remove the four hardcoded heart-piece overrides for game IDs `$0153–$0156` so the rewritten receipts and their heart diagrams display. Retain the destination-dependent start menus at `$0182–$0183`, the custom fairy and lock messages starting at `$0200`, and the generated paired-key receipts. Use the same glyph assignments for those messages. [Message resolver](../patches/src/messages.asm)

## Verify in game

Cold-boot a patched ROM and compare the generated pointer table against the emitted boundaries, including the empty message and the last ID. Exercise a multi-page conversation, each choice layout, a four-character player name, a numeric substitution, the intro picture sequence, the wanted poster, and the four heart-piece stages. Check a retained Japanese message, the start-menu destination variants, a fairy offer and a generated Small Key receipt for glyph or routing regressions.

Remaining equipment receipts can use this encoding as their text is written. File-select and other lettering drawn directly from menu graphics need a separate graphics change.
