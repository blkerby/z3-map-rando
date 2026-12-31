; Interface shared by independently assembled patches.

; Define an ASM symbol and expose its numeric value to the Rust catalog builder.
macro export_symbol(internal_name, exported_name, value)
    !<internal_name> = <value>
    export_<exported_name> = <value>
endmacro

; ALTTPR-compatible saved ownership, separate from the selected vanilla items.
; $80 blue boomerang, $40 red boomerang, $20 current mushroom, $10 powder,
; $08 past mushroom, $04 shovel, $02 inactive ocarina, $01 active ocarina.
!InventoryTracking = $7EF38C
; $7EF344 selector for the Mushroom after the Witch has accepted it. The slot
; stays occupied, so Fake Powder still works, while vanilla's checks for the
; Mushroom (1) and Powder (2) reject it. The HUD, pause menu, and Grid index icons
; by selector, and this one reaches the unused Mushroom entry of the bottle icons.
!GivenMushroom = $1A
!EmptySlot = $7ECCA0          ; Remembered cursor when no Y item is equipped.
!PendingSlot = $7ECCA1        ; Grid selection awaiting main-loop dispatch.
!SelectEmptySlot = $A0F0E0
!SelectShovelOrFlute = $A0F110
!GetSharedItem = $A0F060
!ToggleSharedItem = $A0F130
; One-based destinations for Left followed by Right when navigating empty slots.
%export_symbol(HorizontalSlots, horizontal_slots, $8DE8DA)
!MenuLeft = !HorizontalSlots-1
!MenuRight = !HorizontalSlots+20-1
%export_symbol(GridNavigation, grid_navigation, $A090F8)

; Priority, BG3 palette 7 (the selection ring's), tile $150.
!TileYBadge = $3D50

; ALTTPR-compatible saved bow ownership: $80 bow, $40 Silver Arrows.
!BowTracking = $7EF38E

; ALTTPR-compatible saved highest shield level from non-shop sources (0-3),
; which selects the next progressive shield.
!HighestShield = $7EF422

; World of the loaded overworld sprite set, retained until its replacement.
!OverworldSpriteWorld = $7FF18B

; Saved bits of items received: $01 Sick Kid, $02 Sahasrahla, $04 Old Man, $08 King Zora,
; $10 Catfish, $20 Stumpy, $40 Mushroom, $80 Book.
!NpcFlags = $7EF3D4

; Saved event bits: $01 Bat, $02 Powder, $04 Smith, $08 Waterfall fairy upgrade,
; $10 Pyramid fairy upgrade, $20 Ether, $40 Bombos, $80 rain ended.
!EventFlags = $7EF3D5

; A/X are 16-bit. Returns the active rain context (0 dry, 1 light, 2 dark,
; 3 light storm tint, 4 dark storm tint) for area X in A, with Z set for 0;
; preserves X/Y and scratch RAM. Defined in overworld_bg_tilemaps.asm.
!GetRainContext = $B29000

; Word added to a rain context: 2 while a scroll into a rainy area shows the
; matching storm tint in place of rain, otherwise 0.
!RainSuspended = $7F5008

; Sets the saved rain-ended bit and opens the Hyrule Castle gate, preserving
; A/X/Y/DB/P and scratch RAM.
; Defined in overworld_bg_tilemaps.asm.
!EndRain = $B29028

; Items for the vanilla thrown-gift sprites, whose subtype remains unchanged.
%export_symbol(CatfishItem, catfish_item, $B08040)
%export_symbol(KingZoraItem, king_zora_item, $B08041)

; Items of the outdoor heart-piece sprites, in item_placements.asm's
; HeartItemScreens order.
!OverworldItems = $B08140

; Receipts of the Waterfall and Pyramid fairies' upgrades (fairy_ponds.asm).
%export_symbol(FairyItems, fairy_items, $B0815A)

; Seed-specific prize types indexed by dungeon ID divided by two.
!DungeonPrizeTypes = $B08050

; Generated flat Map16 maps and their screen, alternate-background, and rain
; pointers. The patcher allocates map payloads in banks C0-C9.
%export_symbol(ThemeFlatMap16Data, theme_flat_map16_data, $C08000)
%export_symbol(FlatMap16ScreenPointers, flat_map16_screen_pointers, $BFE000)
%export_symbol(BG1FlatMap16ScreenPointers, bg1_flat_map16_screen_pointers, $BFE200)
%export_symbol(Area80BG1FlatMap16Pointers, area_80_bg1_flat_map16_pointers, $BFE400)
%export_symbol(GeneratedBG1Enabled, generated_bg1_enabled, $BFE406)
%export_symbol(LostWoodsClearBG1FlatMap16Pointers, lost_woods_clear_bg1_flat_map16_pointers, $BFE410)
%export_symbol(RainContexts, rain_contexts, $BFE430)
%export_symbol(RainFlatMap16Pointers, rain_flat_map16_pointers, $BFE4D0)
; The 64x32 tilemaps of Light World and Dark World rain, in VRAM order.
%export_symbol(RainTilemaps, rain_tilemaps, $B2E000)
%export_symbol(SlotToArea, slot_to_area, $82A4E3)
%export_symbol(AreaToAnchor, area_to_anchor, $BFE540)
%export_symbol(WorldMapGraphics, world_map_graphics, $AB8000)
%export_symbol(WorldMapTilemaps, world_map_tilemaps, $AD8000)
; The Light and Dark World maps' tilemaps under full cloud cover, and the cloud
; edges beside uncovered screens, laid out in overworld_world_map.asm.
%export_symbol(WorldCloudTilemaps, world_cloud_tilemaps, $B68000)
%export_symbol(WorldCloudEdges, world_cloud_edges, $B6C000)
; The tower tops above the clouds, laid out in overworld_world_map.asm.
%export_symbol(TowerSprites, tower_sprites, $ADC900)
; The screens of the prize dungeons' doors, laid out in overworld_world_map.asm.
%export_symbol(PrizeDoorScreens, prize_door_screens, $ADCA40)
; The map's portal and whirlpool markers: their positions and screens, and their OBJ
; characters and colors, with the unrevealed prizes' character, laid out in
; overworld_world_map.asm.
%export_symbol(MapMarkers, map_markers, $ADCA6C)
%export_symbol(MapMarkerGraphics, map_marker_graphics, $ADCAEC)
%export_symbol(IntroMapGraphics, intro_map_graphics, $CB8000)
%export_symbol(IntroMapTilemap, intro_map_tilemap, $CBC000)
%export_symbol(WorldMapPalettes, world_map_palettes, $CBD000)

; Map state shared with the progress screens. The viewed world is in bit
; 6 of !ViewedArea (vanilla zoom state). !ProgressState (vanilla zoom HDMA state)
; is zero while the map has control. !ProgressScreen (vanilla Mode 7 center Y
; high byte) is 1 for the overworld progress screen, 2 for the dungeon progress
; screen, and 3 for a dungeon map page.
!ViewedArea = $0636
!ProgressState = $0637
!ProgressScreen = $063B
; Presses since the map began to open that no screen has handled yet (vanilla free WRAM):
; A $80, X $40, L $20, R $10, B $08, and Y $04. overworld_world_map.asm records them in
; every frame, so that none are missed during fades and loading, except X, which it
; records only at full brightness.
!NavigationPresses = $7F5007
; A8. Take all recorded presses. Returns them in A, with Z set accordingly.
macro take_navigation_presses()
    LDA.l !NavigationPresses
    XBA
    LDA.b #$00
    STA.l !NavigationPresses
    XBA
endmacro
; Forced blank, A8/X8/Y8. Restore the map at its current camera and viewed world
; after a progress screen. Defined in overworld_world_map.asm.
!ReloadWorldMap = $ADC4F0
; A8/X8/Y8, in the map's control stage. Close the map through the restore
; stages of where it was opened: the overworld map's, or from an interior, the
; dungeon map's. Defined in overworld_world_map.asm.
!CloseMap = $ADC4D0

; Progress screens (progress_screens.asm). The patcher writes the BG2 characters
; they share with the dungeon map pages, each screen's Light and Dark World BG2 tilemaps, BG palettes 2
; and 3, and the table of seed-dependent cells, laid out in progress_screens.asm.
%export_symbol(ProgressCharacters, progress_characters, $AC8000)
%export_symbol(ProgressTilemaps, progress_tilemaps, $AEC000)
%export_symbol(ProgressPalettes, progress_palettes, $AEE000)
%export_symbol(ProgressTable, progress_table, $AEE040)
; The dungeon progress screen's cursor characters and OBJ palette, the table of
; each world's dungeons' cursor positions, map pages, and floors, the pages'
; tilemaps, the floor records, the rooms' drawings, the room and symbol
; characters and palettes, the floors' symbol records, and the dungeons' key
; legends.
%export_symbol(ProgressCursor, progress_cursor, $AEFA00)
%export_symbol(DungeonMapTable, dungeon_map_table, $AEFA60)
%export_symbol(DungeonMapPages, dungeon_map_pages, $B38000)
%export_symbol(DungeonMapFloors, dungeon_map_floors, $B48000)
%export_symbol(DungeonMapRooms, dungeon_map_rooms, $B4A000)
%export_symbol(DungeonMapRoomGraphics, dungeon_map_room_graphics, $B4C000)
%export_symbol(DungeonMapSymbols, dungeon_map_symbols, $B4E200)
%export_symbol(DungeonMapLegends, dungeon_map_legends, $B58000)
; Brightness change per frame, written by the patcher: of the fades of the gameplay and flute
; maps, the progress screens, and the dungeon map pages, and in the next byte, of
; gameplay's fades out to them and back in.
%export_symbol(MapFadeSteps, map_fade_steps, $AEFB7E)
; The button hints' OBJ characters and palette, laid out in progress_screens.asm.
%export_symbol(ButtonHints, button_hints, $AEBC00)
; NMI job $15 while a progress screen is shown, A8/X8/Y8 with no scratch: select
; the shown screen's page for the viewed world.
!SelectProgressPage = $AEF000
; A8/X8/Y8, as the map loads. Reset the progress screens, and in a dungeon,
; start them on its map page in place of showing the map.
!InitProgressScreens = $AEF040
; A8/X8/Y8, from the map's control stage while !ProgressState is nonzero.
; Returns carry set while the map is visible.
!RunProgressScreens = $AEF090
; Forced blank, A8/X8/Y8, as the map loads. Load the button hints' characters.
; DMA0 is available.
!LoadButtonHints = $AEFB80
; A8/X8/Y8, no scratch. Draw the map's button hints, except in the flute menu.
!DrawMapButtonHints = $AEFBE0
; A8/X8/Y8, while the map has control, with A = L ($20) or R ($10). Start the fade to a
; progress screen, which RunProgressScreens continues.
!LeaveMap = $AEFC90
; A8. Brighten a map or progress screen one step. Returns carry set at full brightness.
!BrightenMap = $AEFCA0
; A8/X8/Y8, as the map or a progress screen loads. Load the palettes of the button hints and
; the markers, for upload in the next NMI: at full brightness if A is zero, and otherwise
; at 75%, for a map in rain.
!LoadMarkerPalettes = $AEFD00

; Vanilla HUD palette 6 color 3 (BGR555), which heart_color.asm uses for the HUD
; hearts and the patcher sets to the customized heart color.
%export_symbol(HeartColor, heart_color, $9BD696)

; A/X are 16-bit; preserve X and resolve a normal logical ID to its physical anchor.
!GetPhysicalAreaAnchor = $A0F200

; Generated background colors and asset payloads. Asset records and descriptor
; lists are allocated by the patcher in banks D0-FF.
%export_symbol(ThemeBackgroundColors, theme_background_colors, $A09E00)
%export_symbol(OverworldAreaRecordVariantPointers, overworld_area_record_variant_pointers, $A78000)
%export_symbol(OverworldAssetData, overworld_asset_data, $D08000)

; Four 16-bit 8x8 tilemap words make up each Map16 definition. Each table
; stores one quadrant, indexed by twice the Map16 ID.
%export_symbol(Map16TopLeft, map16_top_left, $A18000)
%export_symbol(Map16TopRight, map16_top_right, $A28000)
%export_symbol(Map16BottomLeft, map16_bottom_left, $A38000)
%export_symbol(Map16BottomRight, map16_bottom_right, $A48000)

; One property byte per Map16 ID and quadrant. The independent-property patch
; populates these tables from the generated Map16 definitions.
%export_symbol(Map16PropertyTopLeft, map16_property_top_left, $A58000)
%export_symbol(Map16PropertyTopRight, map16_property_top_right, $A5C000)
%export_symbol(Map16PropertyBottomLeft, map16_property_bottom_left, $A68000)
%export_symbol(Map16PropertyBottomRight, map16_property_bottom_right, $A6C000)

; Selects the property for the Map16 ID in A using the contacted quadrant from
; $00/$02. Returns the property in A with 8-bit accumulator and index registers.
; Defined in overworld_map16_properties.asm.
!GetOverworldTileTypeIndependent = $80884E

; Twenty-two little-endian 24-bit pointers to generated dynamic-tile groups,
; indexed by the stable replacement-type order in the patcher's compiler.
%export_symbol(DynamicTileGroupPointers, dynamic_tile_group_pointers, $A78300)

; Five little-endian 24-bit pointers to generated dungeon-entrance cutscene
; scripts, indexed by the vanilla trigger value minus one.
%export_symbol(CutscenePointers, cutscene_pointers, $A78342)

; One little-endian 24-bit persistent event-overlay pointer per overworld area.
; A zero pointer means the area has no generated overlay.
%export_symbol(OverworldOverlayPointers, overworld_overlay_pointers, $A78351)

; Opens a generated wooden door at the contacted Map16 offset in X.
; Carry set means a door was opened and entrance handling should stop.
; Defined in overworld_dynamic_tiles.asm.
!OpenDynamicWoodenDoorAtEntrance = $A0AF00

; Writes the generated dug replacement of the diggable terrain at the $7E2000
; offset in X. Entry is A16/X16. Preserves $00/$02 and clobbers $04-$09, A, X,
; and Y. Defined in overworld_dynamic_tiles.asm.
!DigDynamicTerrain = $A0B690

; A nonzero value asks NMI to omit its next OAM upload. NMI clears the request
; after consuming it, so producers do not need to clear it themselves.
!NMISkipOAM = $0702

; The active HUD tilemap destination also identifies the overworld VRAM layout.
!OverworldHUD = $3C40

; Source area during crossing selection, then the active ROM cursor.
!OverworldAssetSchedule = $7EC906

; Saved copies of the $1C/$1D main-screen and subscreen layer-enable mirrors.
; Module $15 uses them to restore the layers after temporarily hiding BG1/BG2.
!Module15LayerEnable = $7EC90A

; A nonzero value suspends ordinary animation scheduling while a transition
; owns the generated-asset queue.
!AnimationSuspended = $7EC90D

; A nonzero value marks generated overworld graphics and palette loading.
!GeneratedAssetMarker = $7EC909

; Selects the overworld area record for the 8-bit key in A and current game
; state. Requires 16-bit X/Y and returns its 24-bit pointer in $00-$02.
; Defined in overworld_assets.asm.
!ResolveOverworldAreaRecord = $A0A6C6

; Activates the animation list in the selected area record at $00-$02.
; Defined in overworld_animations.asm.
!ActivateOverworldAnimationTracks = $A09F40

; Selects the overworld VRAM layout and clears its tilemaps during forced blank.
; Defined in overworld_vram.asm.
!SelectAndClearOverworldVRAM = $A0AC53

; Rebuilds displayed OBJ palettes 0-3 for the current rain/lightning state.
; Defined in overworld_bg_tilemaps.asm.
!RebuildRainSpritePalettes = $B28000
!UpdateRainSpritePalettes = $B2800A

; Cached rain treatment for displayed OBJ palettes: 0 is bright; 1 and 2 use
; light and dark rain on palettes 0-3; 3 and 4 also keep palette 1's lower half
; bright; 5 and 6 use a light and dark storm tint on all palettes.
!RainSpritePaletteState = $7ECC82

; Stores area X's storm tint in !StormTintColor and A, with Z set and a value of
; zero if it has none. A/X are 16-bit; preserves X/Y and scratch RAM.
; Defined in overworld_bg_tilemaps.asm.
!SelectStormTint = $B29800
!StormTintColor = $7ECCA6

; Averages color A with the nonzero !StormTintColor. A is 16-bit; preserves X/Y
; and scratch RAM. Defined in overworld_bg_tilemaps.asm.
!TintStormColor = $B29830

; Applies the storm tint of area $8A, if any, to color A. A/X are 16-bit;
; preserves flags, X/Y, and scratch RAM. Defined in overworld_bg_tilemaps.asm.
!TintBackdropColor = $B29850

; Prepares rain and the storm tint for a scroll into area $8A. A is 8-bit and
; X/Y are 16-bit; clobbers A/X. Defined in overworld_bg_tilemaps.asm.
!PrepareStormScroll = $B29900

; Replaces a scroll's stand-in tint with rain, if any. A/X/Y are 8-bit; clobbers
; A/X/Y and $00-$07. Defined in overworld_bg_tilemaps.asm.
!ResumeRain = $B29980

; Loads area $8A's palettes to the source palette, tinted if it has a storm tint.
; Preserves P; clobbers A/X/Y, $00-$07, and DMA channel 1.
; Defined in overworld_assets.asm.
!ReloadOverworldPalettes = $A0ABC0

; Pending cutscene and live-overlay BG2 rectangle in logical 8x8 coordinates.
; All fields are words; maxima identify the last changed Map16 cell's top-left tile.
!CutsceneRedrawPending = $7ECC83
!CutsceneRedrawMinX = $7ECC85
!CutsceneRedrawMaxX = $7ECC87
!CutsceneRedrawMinY = $7ECC89
!CutsceneRedrawMaxY = $7ECC8B

; Perpendicular target and remaining alignment delta, including the final snap.
!TransitionCameraTarget = $7ECC8D
!TransitionCameraSnap = $7ECC8F
!BackgroundDeltaY = $7ECC7B
!BackgroundDeltaX = $7ECC7C

; Preload the source BG2 strips for TransitionCameraSnap. X is the camera-axis
; offset (0 for X, 6 for Y); A/X/Y are 16-bit, X/Y are preserved.
!PreloadAlignedTransitionEdge = $B290A0

; Load the generated BG1 flat Map16 maps for area $7EC213 into $7E4000-$7E5FFF.
; Preserves P and DB; clobbers A/X/Y and scratch RAM. Defined in overworld_map_data.asm.
!LoadGeneratedBG1FlatMap16 = $A088E0

; A/X/Y are 16-bit. Returns the background layering byte (0 none, 1 half-add,
; 2 backdrop, $FF vanilla) for area A in A; preserves X/Y and $00-$07.
; Defined in overworld_bg_tilemaps.asm.
!GetAreaBackgroundLayering = $B29180

; A/X/Y are 16-bit. Queues a one-frame transparent BG1 bulk clear before
; none->backdrop scrolling starts; returns carry set if the scroll should wait
; one frame. Preserves X/Y. Defined in overworld_bg_tilemaps.asm.
!PreparePendingBG1Clear = $B291C0

; A/X/Y are 16-bit. Activates 1:1 scrolling BG1 transition state on scroll
; frame 0 after any final camera snap. Preserves X/Y.
; Defined in overworld_bg_tilemaps.asm.
!BeginBG1ScrollTransition = $B29260

; Raises bomb ($51 in Y) or arrow ($53 in Y) capacity and queues the same
; amount of ammo. Entry is A8/X8/Y8; preserves X/Y/DB.
; Defined in capacity_upgrades.asm.
!UpgradeCapacity = $A0FB00

; Initial inventory ($7EF340-$7EF38F) followed by the initial game-state byte.
%export_symbol(StartingState, starting_state, $B0815C)

; Crystals required to open Ganon's Tower, to face Ganon, and to buy the Super
; Bomb, written by the patcher (endgame.asm). Without Fast Ganon, Ganon's count
; is at least the tower's, since Ganon is reached through the tower.
%export_symbol(CrystalRequirements, crystal_requirements, $B081AD)

; Nonzero if new games start with the Pyramid hole open, written by the
; patcher (new_game.asm).
%export_symbol(FastGanon, fast_ganon, $B081B0)
; Nonzero if a new save first loads at the start location in underworld exit
; record 5 rather than Link's House, written by the patcher (new_game.asm).
%export_symbol(StartOutdoors, start_outdoors, $B081B5)
; A start in a special area, written by the patcher (new_game.asm): its special
; area ID (zero for none), the entry direction and its bit index, then Link's
; Map16 offset, vertical and horizontal scroll, Y and X, and vertical and
; horizontal camera triggers as words, as in an underworld exit record.
%export_symbol(StartSpecialEntry, start_special_entry, $B081B6)
; Index 0-15 of the chest holding the chest game's item, in ChestGamePositions
; order, written by the patcher (chest_game.asm).
%export_symbol(ChestGameWinningChest, chest_game_winning_chest, $B081B1)
; Area-local $7E2000 offset (word) of the digging game's item cell, written by
; the patcher (digging_game.asm).
%export_symbol(DiggingGameSpot, digging_game_spot, $B081B2)
; Quadrant 0-3 (northwest, northeast, southwest, southeast) of the field holding
; the digging game's item cell, written by the patcher (digging_game.asm).
%export_symbol(DiggingGameQuadrant, digging_game_quadrant, $B081B4)

; Bomb and arrow capacity granted per pickup, written by the patcher.
%export_symbol(CapacityUpgradeSizes, capacity_upgrade_sizes, $A0FBFE)

; Custom message IDs, whose text is defined in messages.asm.
!FirstCustomMessage = $0200
!MessageLakeHyliaFairyOffer = $0200
!MessageLakeHyliaFairyWish = $0201
!MessageLakeHyliaFairyNoBottle = $0202
; Waterfall and Pyramid fairy messages are numbered 4 * class + kind from here,
; with kinds 0 offer, 1 missing prerequisite, 2 upgrade, and 3 return.
!FirstFairyMessage = $0203
!MessageFairyClosed = $0223
; Generated messages follow, written by the patcher. Missing-key messages are
; numbered by HUD key slot, which names the key. Receipt messages are numbered
; by receipt ID minus !FirstSmallKeyReceipt.
!FirstWrongKeyMessage = $0224
!FirstReceiptMessage = !FirstWrongKeyMessage+8

; Dungeon item receipts, mirrored by the catalog builder. A Small Key receipt is
; !FirstSmallKeyReceipt plus its door index. A dungeon Compass, Big Key, or
; dungeon Map receipt is its kind's first receipt plus the dungeon's row
; ($040C / 2); the kinds are in the order of their saved words from $7EF364. The
; overworld receipts are the Light and Dark World Maps, then Compasses.
!FirstSmallKeyReceipt = $6B
!SmallKeyReceiptCount = $4D
!DungeonRows = $0E
!FirstCompassReceipt = $BA
!FirstBigKeyReceipt = !FirstCompassReceipt+!DungeonRows
!FirstMapReceipt = !FirstBigKeyReceipt+!DungeonRows
!FirstOverworldMapReceipt = !FirstMapReceipt+!DungeonRows
!FirstOverworldCompassReceipt = !FirstOverworldMapReceipt+2
!DungeonItemReceiptEnd = !FirstOverworldCompassReceipt+2

; Record ownership of a Small Key. Entry is A8/X8/Y8 with the door index in A;
; preserves A/X/Y. Defined in paired_keys.asm.
!CollectSmallKey = $A0B930
; Entry is A8/X8/Y8 with a byte offset into !DungeonKeySlots (8 * dungeon row +
; slot) in X. Return the slot's HUD tilemap word in A, with A 16-bit; preserves
; X/Y. Defined in paired_keys.asm.
!GetKeySlotTile = $A0BB80
%export_symbol(PairedKeyLocks, paired_key_locks, $B08500)
%export_symbol(DungeonKeySlots, dungeon_key_slots, $B08900)
%export_symbol(LooseItems, loose_items, $B08970)
; Nonzero shows a Small Key's message when it is picked up in its own dungeon.
; Written by the patcher.
%export_symbol(KeyPickupMessage, key_pickup_message, $B08A70)
%export_symbol(OtherItemMessages, other_item_messages, $B08A71)
%export_symbol(CrystalCutscenes, crystal_cutscenes, $B08A72)
; Nonzero makes exploring either world, or holding its overworld Map, uncover the same
; screens of the other on the map. Written by the patcher.
%export_symbol(SharedExploration, shared_exploration, $B08A73)
; BG3 UI characters $000-$17F (2bpp, $1800 bytes), written by the patcher.
%export_symbol(UiCharacters, ui_characters, $AF8000)
; Forced blank, DB in a bank with I/O. Upload the BG3 UI characters to VRAM words
; $7000-$7BFF with DMA0, as LoadDefaultGraphics does. Preserves P, X and Y.
; Defined in ui_graphics.asm.
!UploadUiCharacters = $AF9800
; 512 little-endian offsets into the packed font at $8E8000, written by the patcher.
%export_symbol(GlyphOffsets, glyph_offsets, $AA9B40)
%export_symbol(MessagePointers, message_pointers, $AA9F40)
; Addresses in bank $AA of the encoded generated messages, indexed by message ID
; minus !FirstWrongKeyMessage, and the messages themselves.
%export_symbol(GeneratedMessagePointers, generated_message_pointers, $AAA400)
%export_symbol(GeneratedMessageData, generated_message_data, $AAA600)

; Fortune-teller hints (fortune_teller.asm), written by the patcher. Generated
; messages are numbered from !FirstFortuneMessage: four payment messages by
; price index, the same four adding that there is no other hint for now, the
; same four adding that an alternate hint is available, then the hints. Their
; pointers are in bank $AA, like the custom messages.
!FirstFortuneMessage = $0300
; Vanilla prices in rupees, indexed by twice the price drawn on entering the room.
%export_symbol(FortunePrices, fortune_prices, $8DC7B1)
%export_symbol(FortuneMessagePointers, fortune_message_pointers, $AAC400)
; Hint entries in progression order, each a collected flag's word address in
; bank $7E and bit mask, then its message ID with bit 15 set where a step
; starts, then its world map marker's X and Y in world pixels, with $4000 added
; to X in the Dark World, or $FFFF in X for no marker. A zero address ends the
; list.
%export_symbol(FortuneHints, fortune_hints, $AAC600)
!FortuneHintSize = 10
%export_symbol(FortuneMessageData, fortune_message_data, $AACC00)
; Saved indices plus one of the last hint told and of the different hint told
; before it. Zero means no such hint yet.
!LastFortuneHint = $7EF38A
!PreviousFortuneHint = $7EF38B

; Bits 2-4 follow the two world Compass bits in the overworld progress mask.
!ReadInscriptions = $7EF48A

; Finalized empty locations use this receipt.
!NothingReceipt = $5A

; Saved spawn unlocks: bit 0 is Sanctuary visited; bit 1 is the Old Man rescued or his home room ($00E4) visited;
; bit 2 is Pyramid overworld area ($5B) visited.
!SpawnVisitFlags = $7EF3D6
; Saved 256x256-pixel overworld screens the viewport has explored, which the map uncovers
; (vanilla unused): 16 words for the Light World, then 16 for the Dark World, one per
; row of screens from the top of the world, with bit 0 the leftmost screen.
!ExploredScreens = $7EF490
; At a special start, 1 from entering the area until Link's position is loaded,
; then 2 until Link would walk in; otherwise zero.
!SpecialStartPending = $7ECCAB

; Unified receipt tables, including room for all 256 receipt IDs.
%export_symbol(ItemReceiptTables, item_receipt_tables, $B1A000)
!ItemReceiptValues = !ItemReceiptTables+$700
%export_symbol(ItemGraphics, item_graphics, $B1AA00)
