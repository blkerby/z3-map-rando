# Separate themes for the two parts of area $80

Keep gameplay area `$8A = $80`. Give Sacred Grove the Lost Woods theme and Under the Bridge the Camper's Bridge theme. Use a separate asset record for each part, selected during its special-overworld transition. This keeps vanilla area-indexed tables intact. [Area backgrounds](../reference/engine/overworld_backgrounds.md#alternatives) · [Asset records](../reference/engine/overworld_assets.md#area-record)

1. Identify the source screens for each room and slice the existing ALTTPRetiling area in the patcher.
2. Update theme filtering, retiling, and palette and character allocation to work per part. Intern both parts' Map16 tiles in the shared definition tables.
3. Select the appropriate asset key on entry. Test with different parent themes and verify the graphics, palettes, and BG1 state at both entrances, including Sacred Grove after the Master Sword is pulled.
