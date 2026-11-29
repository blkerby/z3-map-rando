# English messages

- Write English text for the remaining equipment receipts.
- Prepare a complete English script in vanilla message-ID order. Decide whether it fits in bank `$1C` or requires relocating the stream and updating the boot pointer builder. [Message format and fonts](../docs/vanilla/messages.md)
- When the script is ready, assign codes for lowercase and punctuation, convert the custom messages, and replace the Japanese script together so reused character codes have one meaning. Choose fixed 8-pixel cells or per-glyph advances, implement the glyph fetch and width handling that the chosen font requires, and check wrapping and choice-arrow alignment. [Current message patch](../docs/engine/patches.md#messages-and-great-fairy-ponds)
- Handle file-select and menu lettering separately through their graphics.
