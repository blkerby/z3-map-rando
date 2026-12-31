; The gameplay and flute maps, and the generated Mode 7 map of the intro's
; castle zoom.
;
; The gameplay and flute maps run at a fixed scale in Mode 1, with markers for
; the uncollected prizes of revealed or uncovered dungeons, the fortune tellers' active
; hints, and uncovered whirlpools and portals to the Dark World.
; R and L on the gameplay map open the dungeon and overworld progress screens
; (progress_screens.asm).
;
; X in an interior also opens the gameplay map, except in Ganon's room. It
; enters through the vanilla dungeon map's fade and save, and leaves through its
; restore stages, which rebuild the room. The map then shows the overworld area
; and position at which Link entered the interior. In a dungeon, the map loads
; unseen and the progress screens open on the dungeon's map page.
;
; X in the item menu opens the same map as X in gameplay, equips the highlighted item,
; and returns to gameplay.
;
; Clouds cover the 256x256-pixel screens that the viewport has not explored, until Link
; holds the world's overworld Map. With !SharedExploration, exploring either world or
; holding its Map uncovers the same screens of the other. Covered screens directly
; between two uncovered ones are uncovered too, since the cloud edges on both sides
; would not fit. Each tilemap row is composed in WRAM before its upload: from the
; world's covered tilemap, the uncovered tilemap in the uncovered screens, and the cloud
; edges in the cells around them.
; The tops of the Tower of Hera and Ganon's Tower stand out of the clouds as sprites.
; The two tiles of a tower's base show with uncovered ground around them: where either of
; the tower's two screens, or of the two below them, is uncovered.
;
; The attract scene enters the vanilla Mode 7 loader directly and keeps its own
; zoom and tilemap transfer.
lorom
incsrc "symbols.inc"

!free_space_bank_a0_start = $A09B80
!free_space_bank_a0_end = $A09E00
!free_space_bank_ab_start = $AB8000
!free_space_bank_ab_end = $AC8000
!free_space_bank_ad_start = $AD8000
!free_space_bank_ad_end = $ADCD00
!free_space_bank_b6_start = $B68000
!free_space_bank_b6_end = $B70000
!free_space_bank_cb_start = $CB8000
!free_space_bank_cb_end = $CBD300

; The viewport explores the screens at four points, each this many pixels horizontally and
; vertically from its center: a number of 16-pixel tiles, from 0 to 7 to stay in view.
!explore_distance = (4*16)

; Added stage ($0200) of the item menu: fading out to the map. The map's own fade would
; let item refills draw the HUD over the menu, since they run in stage zero of any
; interface.
!menu_fade_out = $0D

; $8A while the map is open from an interior, which sets $8A to the entrance's
; area (vanilla free WRAM).
!SavedArea = $7F5000

; While the map is open, an 18x18 grid of words per world (vanilla free WRAM): the
; 16x16 grid of map cells, each of 2x2 tiles showing one screen, and a border of
; cells around it. An uncovered cell has bit 15 set. The low bits are the offset of
; the cell's edge pattern in WorldCloudEdges: !edge_size times a mask of its uncovered
; neighbors and !narrow.
!MapCells = $7F5210
!cells_width = 18
!cells_pitch #= 2*!cells_width
!cells_size #= !cells_width*!cells_pitch
; The uncovered screens, set by BuildMapCells: a word per row of each world's grid, with
; bit 0 for the leftmost screen, and the border rows zero.
!UncoveredRows = $7F5720
!rows_size #= 2*!cells_width
; The worlds whose maps show whole, without clouds, set by BuildMapCells: a word with the
; bits of the overworld Maps in $7EF368, $02 for the Light World and $01 for the Dark World.
!UncoveredMaps = $7F5768
; The composed tilemap row of each world.
!MapRows = $7F5100
; ComposeMapRow's variables: the source row; and for the current world, the offset
; of the row in the tilemaps, the offset of its buffer in !MapRows, its bit in
; !UncoveredMaps, the offset of its row of cells in !MapCells, the offset of the row's
; edges in an edge pattern, and the end of the row's cells in !MapRows.
!ComposedRow = $7F5200
!RowSource = $7F5202
!RowBuffer = $7F5204
!RowMapBit = $7F5206
!RowCells = $7F5208
!RowEdges = $7F520A
!RowEnd = $7F520C

; An edge pattern is a cell's 2x2 tilemap words, row by row, with zero to keep the
; cloud. Each world has one per mask of uncovered neighbors and !narrow.
!edge_size = 8
!edges_size = (512*!edge_size)
; Bits of the mask, matching the patcher's get_cloud_edge.
!uncovered_nw = (!edge_size<<0)
!uncovered_n = (!edge_size<<1)
!uncovered_ne = (!edge_size<<2)
!uncovered_w = (!edge_size<<3)
!uncovered_e = (!edge_size<<4)
!uncovered_sw = (!edge_size<<5)
!uncovered_s = (!edge_size<<6)
!uncovered_se = (!edge_size<<7)
; Set in exactly two covered cells between uncovered ones in a row, whose clouds have
; their own edges.
!narrow = (!edge_size<<8)

; The rain context where the map was opened (vanilla free WRAM): 0 dry, 1 light,
; 2 dark.
!MapRain = $7F520E

; The fixed color components $9C-$9E where the map was opened.
!SavedFixedColor = $7F500A

; The gameplay map's OAM slots, after the button hints' $00 to $04: Link's, then the hint
; markers' two, above the prizes.
!MapLinkSlot = $05
!HintMarkerSlot = $06

; The tower tops' 16x16 OBJ characters are $40 (Tower of Hera) and $42 (Ganon's
; Tower), drawn in OAM slot $11 under the other markers, with priority 2 and
; palette 6. The tower's base on the map has BG priority, to cover the sprite's
; lower half. The map's other sprites and the progress screens use none of these.
; Every exit reloads the characters with the common sprite graphics.
!TowerSlot = $11
!TowerTile = $40
!TowerAttributes = $2C
!TowerTopVRAM = $4400
!TowerBottomVRAM = $4500
!TowerPalette = $7EC6C0
; TowerSprites, written by the patcher:
;   +0: the characters' top row, then their bottom row, !tower_row_size bytes each
;   +!tower_colors: the palette
;   +!tower_position: dw the towers' left and top edges in map pixels, the same in
;     both worlds, or zero, beyond the camera's range, to hide them
;   +!tower_row: dw the offset in !UncoveredRows of the Light World tower's row
;   +!tower_screens: dw the bits of the tower's two screens in its row, the same in both
;     worlds
;   +!tower_base: dw the offset in either world's tilemap of the two tiles of its base
!tower_row_size = 128
!tower_colors = (2*!tower_row_size)
!tower_position = (!tower_colors+32)
!tower_row = (!tower_position+4)
!tower_screens = (!tower_row+2)
!tower_base = (!tower_screens+2)
!tower_data_size = (!tower_base+2)

; The portal and whirlpool markers' OBJ characters are $44 to $46 (portals) and $47 to $4A
; (whirlpools), one 8x8 character per animation frame, drawn from OAM slot $12, under the
; other markers, with priority 3. Their colors are the first of palette 5, which the progress
; screens also use, so the map reloads them on return. As with the tower tops, nothing else
; uses the characters while the map is open, and every exit reloads them.
!MapMarkerSlot = $12
!PortalTile = $44
!WhirlpoolTile = (!PortalTile+!portal_frames)
!MapMarkerAttributes = $3A
!MapMarkerVRAM = $4440
!MapMarkerColors = $7EC6A2
; The Light World's portals, then its whirlpools, then the Dark World's whirlpools.
!portal_count = 8
!light_marker_count = (!portal_count+6)
!map_marker_count = (!light_marker_count+2)
!portal_frames = 3
; A power of two, as DrawMapMarkers wraps the frames with a mask.
!whirlpool_frames = 4
; The number of game frames for which each animation frame shows: 16, as DrawMapMarkers
; divides !MapMarkerTimer by it with shifts.
!map_marker_frame_time = 16
; Counts the game frames until both animations repeat together, from 0 to !map_marker_cycle-1
; (vanilla free WRAM). DrawMapMarkers brings any initial value into range.
!MapMarkerTimer = $7F520F
!map_marker_cycle = (!portal_frames*!whirlpool_frames*!map_marker_frame_time)
; The "?" of an uncollected prize that is not revealed, in the character after the
; whirlpools', with the flute numbers' colors.
!UnknownPrizeTile = (!WhirlpoolTile+!whirlpool_frames)
!UnknownPrizeAttributes = $32
; MapMarkers, written by the patcher, holds for each portal and whirlpool:
;   +0: dw X, then Y, of the marker's center in gameplay pixels
;   +4: dw the offset in !UncoveredRows of the row of its screen
;   +6: dw the bit of its screen in its row
!map_marker_size = 8
; MapMarkerGraphics, written by the patcher, holds the characters, including the unrevealed
; prizes', then the Light World's portal and whirlpool colors, then the Dark World's.
!map_marker_characters_size = ((!portal_frames+!whirlpool_frames+1)*32)
!map_marker_colors_size = (5*2)
!map_marker_graphics_size = (!map_marker_characters_size+(2*!map_marker_colors_size))

; Vanilla underworld exit records: room IDs, overworld areas, and Link's Y and
; X, of !ExitCount records.
!ExitRooms = $82DAEE
!ExitAreas = $82DB8C
!ExitLinkY = $82DDB5
!ExitLinkX = $82DE53
!ExitCount = 79
!PullBlocksTorchesFromROM = $82D83F

; Reuse vanilla map rotation state while the map is open.
!MapTopRow = $0638
!MapUploadRow = $063A

!flute_scroll_speed = 3
!flute_scroll_margin = 32
!map_extent = 320
!map_min = (512-!map_extent)/2
!map_max_x = !map_min+!map_extent-256
!map_max_y = !map_min+!map_extent-224

; The intro's Mode 7 characters, uploaded to the high bytes of VRAM $0000-$3FFF.
org $80E3D9
    LDA.b #!IntroMapGraphics>>16
org $80E3EA
    LDY.w #!IntroMapGraphics&$FFFF

org $808E57
    LDA.b #!IntroMapTilemap>>16

org $808E84
    ADC.w #!IntroMapTilemap&$FFFF

org $8ABA8C
hook_queue_world_map_upload:
    JSL QueueIntroTilemap

org $8ABA28
hook_prepare_world_map:
    BRA return_world_map_sound

org $8ABA38
return_world_map_sound:

org $8ABA60
    LDA.b #!WorldMapPalettes>>16

; A/X/Y are 16-bit. X counts down from $FE and Y indexes the selected palette.
org $8ABA69
hook_select_world_map_palette:
    JSL GetWorldMapIndex
    XBA
    ORA.w #$00FE
    TAY
    BRA return_copy_world_map_palette

org $8ABA76
return_copy_world_map_palette:
    LDA.w !WorldMapPalettes&$FFFF,Y

; LoadWorldMap shows the viewed world itself. Skip the Dark World tilemap copy
; and its NMI job $15, which the map uses for streaming rows.
org $8ABA99
hook_load_dark_world_map:
    JML FinishMapLoad

; Link and the portal are already drawn. The native exit restores their saved coordinates.
org $8AC012
hook_draw_world_map_prizes:
    JSL DrawWorldMapPrizes
    JSL DrawWorldMapHintMarkers
    JSL DrawMapMarkers
    JSL DrawCoveredTower
    JSL !DrawMapButtonHints
    JMP.w return_restore_world_map_coordinates

; Call the native map sprite routines from bank $8A.
DrawWorldMapPrize:
    LDA.b $0D
    CMP.b #$64
    BEQ DrawWorldMapSprite
    ; Pendants and the "?" share the crystal icon phase.
    LDA.b $1A
    AND.b #$10
    BNE DrawWorldMapSprite
    RTL

DrawWorldMapSprite:
    JSR $C52E
    RTL

org $8AC39C
return_restore_world_map_coordinates:

org $8AC53E
hook_read_world_map_crystal_number:
    JSL ReadWorldMapCrystalNumber

; Both gameplay callers enter after the fade. Leave BGMODE at Mode 1.
org $8ABA42
    RTL

org $8ABA43
hook_load_gameplay_map:
    JML LoadWorldMap
assert pc() <= $8ABA4F

org $8AB9B8
hook_select_gameplay_map:
    dw hook_load_gameplay_map

org $8AB76E
hook_load_flute_map:
    JSL LoadFluteMap

org $8ABA5F
return_world_map_palette:

; The gameplay and flute maps share these fade stages.
org $8AB9C7
hook_dim_gameplay_for_world_map:
    JML DimGameplayForWorldMap
org $8AB9CB
return_blank_gameplay_for_world_map:

org $8ABAC9
hook_brighten_world_map:
    JML BrightenWorldMap

org $8ABBF5
hook_dim_world_map:
    JML DimWorldMap
org $8ABBF9
return_blank_world_map:

; The dungeon map's closing fade, which only the map opened from an interior uses.
org $98BCF7
hook_dim_interior_map:
    JML DimInteriorMap
org $98BCFB
return_blank_interior_map:

; The dungeon map's opening fade, which a map opened in an interior uses.
org $98BC0C
hook_dim_gameplay_for_interior_map:
    JML DimGameplayForInteriorMap
org $98BC10
return_blank_gameplay_for_interior_map:

; Use the overworld map pose ($01FC) indoors too. Its head is the overworld
; marker. Load the dungeon map pose's pointing icon ($10A9C0) in its unused
; body tiles so both icons stay available while sprite uploads are suspended.
org $98BC32
    LDA.w #$01FC
org $8097F0
    dw $A9C0

; Gameplay's fades in after the maps: outdoors, in interiors, and at a flute destination.
; Each compares the returned brightness with $0F.
org $82B0E1
hook_brighten_overworld:
    JSL BrightenGameplay
assert pc() == $82B0E5
org $98BD3D
hook_brighten_interior:
    JSL BrightenGameplay
assert pc() == $98BD41
org $8AB988
hook_brighten_flute_destination:
    JSL BrightenGameplay
assert pc() == $8AB98C

; The flute menu's stages between its fades and its selection stage draw the map too.
org $8AB773
hook_start_flute_selection:
    LDA.b #$10                ; Vanilla input delay
    STA.b $C8
    JML AdvanceMapStage
org $8AB7B7
hook_confirm_flute_selection:
    JML AdvanceMapStage

org $8ABB05
hook_control_world_map:
    JML PanWorldMap

; Preserve the gameplay area. Only the marker pass sees the viewed world.
; The native routine saves Link's coordinates at $BFA2 after drawing him.
org $8ABB09
DrawViewedMap:
    LDA.b $8A
    CMP.w !ViewedArea
    BNE .other
    JSR $BF78
    RTL
.other
    PHA
    LDA.w !ViewedArea
    STA.b $8A
    JSR $BFA2
    PLA
    STA.b $8A
    RTL
assert pc() <= $8ABBF5

; NMI job $15 is the native Dark World map upload, unused by the intro.
org $808FF3
hook_update_viewed_map:
    JSL UpdateViewedMap
    RTS

org $8ABBFD
hook_restore_world_map_hud:
    JSL RestoreMapHud
    NOP

; X in the underworld: open the map in any interior except Ganon's room, not
; only in dungeons.
org $828801
hook_check_interior_map:
    BRA return_check_interior_map
org $828808
return_check_interior_map:

; Module0E_Interface, indoors: suspend sprites and Link on the overworld map,
; as on the dungeon map. Z is set for either.
org $80F804
hook_check_interface_map:
    JSL CheckInteriorMap
org $80F808
return_check_interface_map:

; RunInterface's vectors for the item menu, and for the map in interiors and outdoors.
org $80F877
    db HandleItemMenu>>0
org $80F879
    db RunMap>>0
org $80F87D
    db RunMap>>0
org $80F883
    db HandleItemMenu>>8
org $80F885
    db RunMap>>8
org $80F889
    db RunMap>>8
org $80F88F
    db HandleItemMenu>>16
org $80F891
    db RunMap>>16
org $80F895
    db RunMap>>16

; The dungeon map's drawing stage, after its fade and save.
org $8AE0EC
hook_draw_dungeon_map:
    JML DrawInteriorMap

; The dungeon map's graphics recovery, during forced blank.
org $8AEF2C
hook_recover_dungeon_map_graphics:
    JSL RestoreInteriorGraphics
    NOP

; LoadSpawnEntrance: a spawn enters through no door.
org $82DAE8
hook_load_spawn_entrance:
    JML SetSpawnEntrance

org $8AB7F3
hook_follow_flute_selection:
    JSL FollowFluteSelection

; All markers use their center as the anchor. Skip the separate Link and
; prize offsets and send small crystal numbers through the same OAM path.
org $8AB7FE
hook_place_flute_link:
    BRA return_place_flute_link
org $8AB80C
return_place_flute_link:

org $8ABF83
hook_place_world_map_link:
    BRA return_place_world_map_link
org $8ABF91
return_place_world_map_link:

; Draw Link in the slot after the button hints'.
org $8ABF9D
    LDX.b #!MapLinkSlot

org $8AC548
hook_place_crystal_number:
    STZ.b $0B
    BRA hook_place_map_sprite

org $8AC55B
hook_place_map_sprite:
    JSL CenterMapSprite
    NOP

org $8AC3B1
hook_project_world_map_marker:
    JSL ProjectMapMarker
    RTS

; Module09_Overworld, once per frame after moving and drawing Link. A8/X8/Y8.
org $82A3C0
hook_mark_explored_screens:
    JSL MarkExploredScreens

org !free_space_bank_a0_start
; A8/X8/Y8. Record the screens at four points around the viewport's center. During a mirror
; warp, $8A changes worlds before Link can bounce back, so that counts as exploring.
MarkExploredScreens:
    LDA.b $8A
    BMI .done                 ; Special areas are not on the map.
    AND.b #$40
    LSR
    LSR
    XBA
    LDA.b #112-!explore_distance
    REP #$21
    ADC.b $E8
    PHA                       ; The upper points' Y, plus $1000 for the Dark World's rows

    ; Combine the bits of the left and right points' columns.
    LDA.b $E2
    CLC
    ADC.w #128-!explore_distance
    XBA
    AND.w #$000F
    ASL
    TAX
    LDA.l .column_bits,X
    PHA
    LDA.b $E2
    CLC
    ADC.w #128+!explore_distance
    XBA
    AND.w #$000F
    ASL
    TAX
    PLA
    ORA.l .column_bits,X
    PHA

    ; Mark them in the upper and lower points' rows.
    LDA.b 3,S
    XBA
    AND.w #$001F
    ASL
    TAX
    LDA.b 1,S
    ORA.l !ExploredScreens,X
    STA.l !ExploredScreens,X
    LDA.b 3,S
    CLC
    ADC.w #2*!explore_distance
    XBA
    AND.w #$001F
    ASL
    TAX
    PLA
    ORA.l !ExploredScreens,X
    STA.l !ExploredScreens,X
    PLA
    SEP #$20
.done
    JML $8DDB75               ; Run hi-jacked instruction (HandleItemRefills)

.column_bits
    !column = 0
    while !column < 16
        dw 1<<!column
        !column #= !column+1
    endwhile

; A16 in/out. The attract module uses the third palette throughout its Mode 7 scene.
GetWorldMapIndex:
    LDA.b $10
    AND.w #$00FF
    CMP.w #$0014
    BEQ .intro
    LDA.b $8A
    AND.w #$0040
    BEQ .done
    LDA.w #$0001
.done
    RTL
.intro
    LDA.w #$0002
    RTL

; A8/X8/Y8. The interior map sets $8A to the entrance area, including for spawns.
; Rain halves the map's brightness by averaging it with a black fixed color.
; Outdoors, RestoreMapHud restores the area's own. In interiors, the dungeon map's
; opening and recovery handle it.
ApplyWorldMapRain:
    LDX.b #$02
.save_component
    LDA.b $9C,X
    STA.l !SavedFixedColor,X
    DEX
    BPL .save_component

    LDX.w $040A
    LDA.b $1B
    BEQ .lookup
    LDX.b $8A
.lookup
    REP #$30
    JSL !GetRainContext
    SEP #$30
    STA.l !MapRain
    CMP.b #$00
    BEQ .done

    LDX.b #$80
    STX.b $99
    LDX.b #$61
    STX.b $9A
    LDX.b #$20
    STX.b $9C
    LDX.b #$40
    STX.b $9D
    LDX.b #$80
    STX.b $9E
.done
    RTL

; A8/X8/Y8. The native loader ends by reloading Link's palette, so load the markers' after it.
LoadFluteMap:
    JSL hook_load_gameplay_map
    BRA LoadMapMarkerPalettes

; A8/X8/Y8. The gameplay map's stage after loading. Loading the markers' palettes here keeps
; the previous stage, during which the game does not read the controller, from taking
; another frame.
FinishMapLoad:
    INC.w $0200
; Entered by fallthrough from FinishMapLoad.
LoadMapMarkerPalettes:
    LDA.l !MapRain
    JSL !LoadMarkerPalettes
    RTL

; Draw each uncollected prize in the world of $8A if the world's prizes are revealed: by its
; overworld Map, by Sahasrahla's item in the Light World, or by defeating Agahnim in the Dark
; World. Otherwise, draw a "?" for each whose dungeon's door is on an uncovered screen, or
; for the Tower of Hera's, when the tower's base shows.
; Entry and exit are A8/X8/Y8. The projection uses scratch $0E/$0F, and the
; sprite routine $00. $0D is zero while a revealed prize is projected. Y holds the OAM
; slot, and the native exit restores $7EC108-$7EC10B.
DrawWorldMapPrizes:
    LDY.b #$0E
    LDX.b #$00
    LDA.b $8A
    AND.b #$40
    BEQ .next
    LDX.b #$04
.next
    LDA.l .dungeons,X
    BPL .check_collected
    RTL
.check_collected
    PHX
    TAX
    LDA.l !DungeonPrizeTypes,X
    BEQ .pendant
    LDA.l $7EF37A
    BRA .check
.pendant
    LDA.l $7EF374
.check
    AND.l $82A09B,X
    PLX
    CMP.b #$00
    BEQ .uncollected
    BRL .advance
.uncollected

    STZ.b $0D
    CPX.b #$04
    BCS .check_agahnim
    LDA.l !NpcFlags
    AND.b #$02                ; Sahasrahla's item
    BNE .draw
    LDA.b #$02                ; The Light World's Map
    BRA .check_map
.check_agahnim
    LDA.l $7EF3C5
    CMP.b #$03                ; Agahnim defeated
    BCS .draw
    LDA.b #$01                ; The Dark World's Map
.check_map
    AND.l $7EF368
    BNE .draw

    LDA.b #!UnknownPrizeTile
    STA.b $0D
    PHX
    CPX.b #$01                ; Tower of Hera
    BEQ .check_tower
    TXA
    ASL
    ASL
    TAX
    REP #$20
    LDA.l !PrizeDoorScreens+2,X
    STA.b $0E
    LDA.l !PrizeDoorScreens,X
    TAX
    LDA.l !UncoveredRows,X
    AND.b $0E
    BRA .check_uncovered
.check_tower
    ; Show the "?" whenever ComposeMapRow shows the tower's base.
    REP #$20
    LDA.l !TowerSprites+!tower_row
    TAX
    LDA.l !UncoveredRows,X
    ORA.l !UncoveredRows+2,X
    AND.l !TowerSprites+!tower_screens
.check_uncovered
    CMP.w #$0001              ; Carry set if uncovered
    SEP #$20
    PLX
    BCC .advance

.draw
    PHX
    LDA.l .position_offsets,X
    TAX
    REP #$20
    LDA.l $8ABDF6,X
    STA.l $7EC10A
    LDA.l $8ABE08,X
    STA.l $7EC108
    SEP #$20
    JSL ProjectMapMarker
    PLX
    BCC .advance

    PHX
    LDA.b $0D
    BEQ .revealed
    LDA.b #!UnknownPrizeAttributes
    STA.b $0C
    STZ.b $0B                 ; 8x8
    BRA .draw_marker
.revealed
    LDA.l .icon_offsets,X
    TAX
    LDA.l $8ABEF2,X
    STA.b $0C
    LDA.l $8ABEF3,X
    STA.b $0D
    LDA.b #$02
    STA.b $0B
.draw_marker
    TYX
    JSL DrawWorldMapPrize
    PLX
.advance
    DEY
    INX
    BRL .next

.dungeons
    db $02,$0A,$03,$FF                 ; Eastern, Hera, Desert
    db $06,$08,$0C,$0B,$07,$09,$05,$FF ; PoD, Skull, TR, Thieves, Mire, Ice, Swamp
.position_offsets
    ; Light and Dark prizes use entries 3 and 7 in each slot's coordinate tables.
    db 0*$24+6,1*$24+6,2*$24+6,0
    db 0*$24+14,1*$24+14,2*$24+14,3*$24+14,4*$24+14,5*$24+14,6*$24+14
.icon_offsets
    db 0*$12+6,1*$12+6,2*$12+6,0
    db 0*$12+14,1*$12+14,2*$12+14,3*$12+14,4*$12+14,5*$12+14,6*$12+14

; Mark the last two hints told whose locations remain uncollected, each on its
; own world's map, with vanilla's red X above the prizes. Entry and exit are
; A8/X8/Y8, and scratch use is as for the prizes.
DrawWorldMapHintMarkers:
    LDY.b #!HintMarkerSlot
    LDA.l !LastFortuneHint
    JSR DrawWorldMapHintMarker
    LDY.b #!HintMarkerSlot+1
    LDA.l !PreviousFortuneHint
    JSR DrawWorldMapHintMarker
    RTL

; Draw the marker of the hint whose index plus one is in A, if any, in OAM slot Y.
DrawWorldMapHintMarker:
    CMP.b #$00
    BEQ .done
    ; Multiply the index by the entry size, 10.
    REP #$30
    AND.w #$00FF
    DEC A
    ASL
    STA.b $00
    ASL
    ASL
    CLC
    ADC.b $00
    TAX
    LDA.l !FortuneHints+6,X
    BMI .done
    ; Bit 14 of the marker's X matches bit 6 of $8A in the Dark World.
    XBA
    EOR.b $8A
    AND.w #$0040
    BNE .done
    LDA.l !FortuneHints,X
    PHX
    TAX
    LDA.l $7E0000,X
    PLX
    AND.l !FortuneHints+2,X
    BNE .done
    LDA.l !FortuneHints+6,X
    AND.w #$0FFF
    STA.l $7EC10A
    LDA.l !FortuneHints+8,X
    STA.l $7EC108
    SEP #$30
    JSL ProjectMapMarker
    BCC .done
    ; Animate the X as vanilla does.
    LDA.b $1A
    LSR
    LSR
    LSR
    AND.b #$03
    TAX
    LDA.l $8ABF70,X ; WorldMap_RedXChars
    STA.b $0D
    LDA.b #$32
    STA.b $0C
    STZ.b $0B
    TYX
    JSL DrawWorldMapSprite
.done
    SEP #$30
    RTS

ReadWorldMapCrystalNumber:
    ; OAM slots $08-$0E map to the interleaved Light/Dark number pairs at $B08070.
    PHX
    LDA.b $8A
    ASL
    ASL                      ; Carry selects the Dark World entry.
    TXA
    ROL
    TAX
    LDA.l $B08060,X
    PLX
    RTL
assert pc() <= !free_space_bank_a0_end

org !free_space_bank_ab_start
WorldMapGraphics:
assert WorldMapGraphics == !WorldMapGraphics
skip $8000
assert pc() <= !free_space_bank_ab_end

org !free_space_bank_ad_start
WorldMapTilemaps:
assert WorldMapTilemaps == !WorldMapTilemaps
skip $4000

; A/X/Y are 8-bit at both ends. During forced blank DMA0 is available;
; BG1 and BG2 already share character base $0000 in the overworld layout.
LoadWorldMap:
    JSL ApplyWorldMapRain
    STZ.b $1D
    STZ.b $1E
    STZ.b $1F
    STZ.b $96
    STZ.b $97
    STZ.b $98
    LDA.b $8A
    STA.w !ViewedArea
    JSR LoadMapSprites
    JSL !LoadButtonHints
    JSL !InitProgressScreens

    LDA.b $11
    CMP.b #$0A
    BEQ .flute
    REP #$20
    LDA.l $7EC108
    JSR GetMapPixel
    PHA
    LDA.l $7EC10A
    JSR GetMapPixel
    BRA .center
.flute
    ; The menu initializes the selection to destination zero.
    LDX.b #$00
    JSR GetFluteY
    PHA
    JSR GetFluteX
.center
    SEC
    SBC.w #128
    JSR SetMapX
    PLA
    SEC
    SBC.w #112
    JSR SetMapY
    SEP #$20
    JSR ShowMap
    JML return_world_map_palette

; Forced blank, A8/X8/Y8. Show BG1 alone with the map characters and the
; viewed world's tilemap window at the current camera. DMA0 is available.
ShowMap:
    LDA.b #$11
    STA.b $1C
    LDA.b #$FF
    STA.w !MapUploadRow
    JSR SelectViewedMap

    REP #$10
    LDA.b #$80
    STA.w $2115
    LDX.w #$1801
    STX.w $4300
    LDX.w #$0000
    STX.w $2116
    LDX.w #!WorldMapGraphics&$FFFF
    STX.w $4302
    LDX.w #$8000
    STX.w $4305
    LDA.b #!WorldMapGraphics>>16
    STA.w $4304
    LDA.b #$01
    STA.w $420B
    SEP #$10

    JSR BuildMapCells
    REP #$20
    JSR GetTopRow
    STA.w !MapTopRow
    LDX.b #32
.fill
    PHA
    JSR ComposeMapRow
    LDA.b $01,S
    JSR UploadMapRow
    PLA
    INC A
    DEX
    BNE .fill
    SEP #$20
    RTS

; Forced blank, A8/X8/Y8. Reload the HUD graphics, which the Dark World BG1
; window and the progress screens overwrite, from scratch, and restore the area's
; fixed color, which ApplyWorldMapRain replaces. X is initialized by
; the palette restore immediately after this hook.
RestoreMapHud:
    JSL !UploadUiCharacters

    LDX.b #$02
.next_component
    LDA.l !SavedFixedColor,X
    STA.b $9C,X
    DEX
    BPL .next_component

    ; The progress screens move BG2 and BG3. Restore the overworld layout.
    LDA.b #$61                ; BG2: $6000, 64x32
    STA.w $2108
    LDA.b #$3C                ; BG3: $3C00, 32x32
    STA.w $2109

    ; Run hi-jacked instructions:
    INC.w $0200
    REP #$20

    RTL

; A16, X/Y8. The first visible scanline is 1.
GetTopRow:
    LDA.b $E6
    INC A
    LSR
    LSR
    LSR
    RTS

; Both cameras move less than a tile per frame. Maintain the 32 rows
; starting at the top visible row, wrapping the destination every 32.
QueueMapScroll:
    REP #$20
    JSR GetTopRow
    CMP.w !MapTopRow
    BEQ .done
    STA.w !MapTopRow
    BCC .queue
    CLC
    ADC.w #31
.queue
    PHA
    JSR ComposeMapRow
    PLA
    SEP #$20
    STA.w !MapUploadRow
    LDA.b #$15
    STA.b $17
.done
    SEP #$20
    RTS

; A8/X8/Y8, no scratch. Commit the screen base in the same VBlank as
; CGRAM and OAM, including a row upload when switching during a pan. The
; progress screens queue this job only to switch pages.
UpdateViewedMap:
    LDA.w !ProgressState
    BEQ .map
    JML !SelectProgressPage
.map
    JSR SelectViewedMap
    LDA.w !MapUploadRow
    BMI .done
    LDY.b #$FF
    STY.w !MapUploadRow
    REP #$20
    JSR UploadMapRow
    SEP #$20
.done
    RTL

SelectViewedMap:
    LDA.w !ViewedArea
    AND.b #$40
    LSR
    LSR
    ORA.b #$61
    STA.w $2107
    RTS

; A16 = source row, composed in !MapRows. DMA0 consumes two consecutive 64-byte
; halves per world. Preserve X (initial fill count). Y is free here and in NMI.
UploadMapRow:
    PHA
    LDA.w #!MapRows&$FFFF
    STA.w $4302
    LDY.b #$80
    STY.w $2115
    LDY.b #!MapRows>>16
    STY.w $4304
    LDY.b #$18
    STY.w $4301
    LDY.b #$01
    STY.w $4300
    PLA
    AND.w #$001F
    ASL #5
    ORA.w #$6000
    PHA
    JSR UploadMapHalves
    PLA
    CLC
    ADC.w #$1000
; Entered by fallthrough from UploadMapRow.
UploadMapHalves:
    STA.w $2116
    PHA
    LDA.w #$0040
    STA.w $4305
    STY.w $420B
    PLA
    CLC
    ADC.w #$0400
    STA.w $2116
    LDA.w #$0040
    STA.w $4305
    STY.w $420B
    RTS

QueueIntroTilemap:
    LDA.b $10
    CMP.b #$14
    BNE .done

    ; Run hi-jacked instructions:
    LDA.b #$07
    STA.b $17

.done
    RTL

; A16 in/out. Each map pixel covers 16 overworld pixels; the terrain
; occupies the central 256 pixels of each 512-pixel axis.
GetMapPixel:
    LSR
    LSR
    LSR
    LSR
    CLC
    ADC.w #128
    RTS

SetMapX:
    CMP.w #!map_min
    BCS .upper
    LDA.w #!map_min
.upper
    CMP.w #!map_max_x
    BCC .store
    LDA.w #!map_max_x
.store
    STA.b $E0
    RTS

SetMapY:
    CMP.w #!map_min
    BCS .upper
    LDA.w #!map_min
.upper
    CMP.w #!map_max_y
    BCC .store
    LDA.w #!map_max_y
.store
    DEC A                     ; The first visible scanline is 1.
    STA.b $E6
    RTS

; A8/X8/Y8, no scratch. X closes the map, and R and L open the overworld and
; dungeon progress screens, which keep control until they return. Pan two
; pixels per frame.
PanWorldMap:
    LDA.w !ProgressState
    BNE .progress
    %take_navigation_presses()
    BIT.b #$40               ; X
    BEQ .open
    JSL !CloseMap
    JML DrawViewedMap
.open
    BIT.b #$30               ; L or R
    BEQ .switch
    JSL !LeaveMap
.progress
    JSL !RunProgressScreens
    BCC .hidden
    JML DrawViewedMap
.hidden
    RTL
.switch
    AND.b #$04               ; Y
    BEQ .pan
    LDA.b #$24               ; Vanilla zoom SFX3.
    STA.w $012F
    LDA.w !ViewedArea
    EOR.b #$40
    STA.w !ViewedArea
    JSR CopyViewedPalette
    LDA.b #$15
    STA.b $17
.pan
    LDA.b $F0
    AND.b #$03
    BEQ .vertical
    LSR
    REP #$20
    LDA.b $E0
    BCC .left
    INC A
    INC A
    BRA .x
.left
    DEC A
    DEC A
.x
    JSR SetMapX
    SEP #$20
.vertical
    LDA.b $F0
    AND.b #$0C
    BEQ .draw
    AND.b #$04
    REP #$20
    BEQ .up
    LDA.b $E6
    CLC
    ADC.w #3
    BRA .y
.up
    LDA.b $E6
    DEC A
.y
    JSR SetMapY
    SEP #$20
.draw
    JSL !BrightenMap
    JSR QueueMapScroll
    JML DrawViewedMap

; A8/X8/Y8. Copy the viewed world's palette and marker colors for upload in the next NMI.
CopyViewedPalette:
    LDA.w !ViewedArea
    AND.b #$40
    REP #$10
    BNE .dark
    LDX.w #!WorldMapPalettes&$FFFF
    BRA .copy
.dark
    LDX.w #(!WorldMapPalettes+$100)&$FFFF
.copy
    PHB
    REP #$20
    LDY.w #$C500
    LDA.w #$00FF
    MVN $7E,!WorldMapPalettes>>16
    PLB
    SEP #$30
    INC.b $15
    JMP LoadMapMarkerColors

; X8 is the destination index. Read the same split coordinates as the
; numeral sprites. Return A16 with the map pixel coordinate.
GetFluteX:
    SEP #$20
    LDA.l $8AB78B,X
    XBA
    LDA.l $8AB783,X
    REP #$20
    BRL GetMapPixel

GetFluteY:
    SEP #$20
    LDA.l $8AB79B,X
    XBA
    LDA.l $8AB793,X
    REP #$20
    BRL GetMapPixel

; Move only as far as needed to bring the destination inside the margin.
; A16 is its map coordinate, $00 is free until the sprite projection.
macro follow_axis(scroll, height, adjust, setter)
    SEC
    SBC.w #!flute_scroll_margin+<adjust>
    CMP.b <scroll>
    BCC ?decrease
    SEC
    SBC.w #<height>-(2*!flute_scroll_margin)
    BCC ?done
    CMP.b <scroll>
    BCC ?done
    STA.b $00
    LDA.b <scroll>
    CLC
    ADC.w #!flute_scroll_speed
    CMP.b $00
    BCC ?set
    LDA.b $00
    BRA ?set
?decrease
    STA.b $00
    LDA.b <scroll>
    SEC
    SBC.w #!flute_scroll_speed
    CMP.b $00
    BCS ?set
    LDA.b $00
?set
    CLC
    ADC.w #<adjust>
    JSR <setter>
?done
endmacro

; A8/X8/Y8; X is dead after the selection update. Keep the native blink
; test and allow the next input to select or confirm during motion.
FollowFluteSelection:
    LDX.w $1AF0
    JSR GetFluteX
    %follow_axis($E0, 256, 0, SetMapX)
    JSR GetFluteY
    %follow_axis($E6, 224, 1, SetMapY)
    JSR QueueMapScroll
    JSL DrawCoveredTower

    ; The menu draws Link from the coordinates that DrawMapMarkers replaces.
    REP #$20
    LDA.l $7EC108
    PHA
    LDA.l $7EC10A
    PHA
    SEP #$20
    JSL DrawMapMarkers
    REP #$20
    PLA
    STA.l $7EC10A
    PLA
    STA.l $7EC108
    SEP #$20

    ; Run hi-jacked instructions:
    LDA.b $1A
    AND.b #$10

    RTL

; A8/X8/Y8. Preserve X and the OAM slot in Y. Return the screen position
; in $0E/$0F and carry set for visible markers.
ProjectMapMarker:
    REP #$20
    LDA.l $7EC10A
    JSR GetMapPixel
    SEC
    SBC.b $E0
    CMP.w #256
    BCS .hidden
    SEP #$20
    STA.b $0E
    REP #$20
    LDA.l $7EC108
    JSR GetMapPixel
    SEC
    SBC.b $E6
    DEC A
    CMP.w #224
    BCS .hidden
    SEP #$20
    STA.b $0F
    SEC
    RTL
.hidden
    SEP #$20
    CLC
    RTL

; A8/X8/Y8, X is the OAM slot. The native writer subtracts four pixels
; from each axis. Large sprites need four more, and sprites overlapping
; the left edge need the ninth X bit set in the expanded OAM table.
CenterMapSprite:
    LDA.b $0B
    BEQ .small
    LDA.b $0F
    SEC
    SBC.b #4
    STA.b $0F
    LDA.b $0E
    SEC
    SBC.b #4
    STA.b $0E
    BCC .negative
.small
    LDA.b $0E
    CMP.b #4
    BCS .store
.negative
    INC.b $0B
.store
    ; Run hi-jacked instructions:
    LDA.b $0B
    STA.w $0A20,X

    RTL

; A8. Return Z set for the dungeon map or the overworld map.
CheckInteriorMap:
    LDA.b $11
    CMP.b #$03
    BEQ .done
    CMP.b #$07
.done
    RTL

; A8/X8/Y8. X, while the item menu awaits input, fades out the menu and opens the map.
HandleItemMenu:
    LDA.w $0200
    CMP.b #!menu_fade_out
    BEQ .record
    CMP.b #$03               ; Waiting to close, without items
    BEQ .check_input
    CMP.b #$04               ; Item selection
    BEQ .check_input
    CMP.b #$0A               ; Bottle submenu
    BNE .menu
.check_input
    LDA.b $F6
    AND.b #$40               ; X
    BEQ .menu
    LDA.b $1B
    BEQ .start
    LDA.b $A0                ; Ganon's room has no map, as in gameplay.
    BEQ .menu
.start
    LDA.b #!menu_fade_out
    STA.w $0200
    JSR StartNavigationPresses
    BRA .fade_out
.record
    JSR RecordNavigationPresses
.fade_out
    JSR DimGameplay
    CMP.b #$01
    BNE .done

    ; The map's own fade takes the last step.
    LDX.b #$07               ; Overworld map
    LDA.b $1B
    BEQ .open
    LDX.b #$03               ; Dungeon map
.open
    STX.b $11
    STZ.w $0200
    JSL $8DFA8C              ; RebuildHUD_long2
    STZ.b $16                ; The map reloads the HUD tilemap as it closes.
    JSL $8DDD32              ; UpdateEquippedItem_long
.done
    RTL
.menu
    JML $8DDD2A              ; Module0E_01_ItemMenu

; A8/X8/Y8. Record presses for the map in all of its stages, from the first frame of the
; fade from gameplay, which has full brightness. The item menu's fade ends below that.
RunMap:
    LDA.w $0200
    BNE .record
    LDA.b $13
    CMP.b #$0F
    BNE .record
    JSR StartNavigationPresses
    BRA .run
.record
    JSR RecordNavigationPresses
.run
    LDA.b $11
    CMP.b #$03
    BEQ .interior
    JML $8AB9AF              ; Module0E_07_OverworldMap
.interior
    JML $8AE0C0              ; Module0E_03_UnderworldMap

; A8/X8/Y8, $00 as scratch. Record L, R, and B as pressed if they are held.
StartNavigationPresses:
    LDA.b #$00
    STA.l !NavigationPresses
    LDA.b $F0
    AND.b #$80               ; B
    TAY
    LDA.b $F2
    AND.b #$30               ; L and R
    BRA AddNavigationPresses

; A8/X8/Y8, $00 as scratch. Record this frame's presses, with X only at full brightness, so
; that it closes only a fully visible screen.
RecordNavigationPresses:
    LDY.b $F4
    LDA.b $F6
    LDX.b $13
    CPX.b #$0F
    BEQ AddNavigationPresses
    AND.b #$BF               ; All but X
; Entered by fallthrough from RecordNavigationPresses.
; Y = B and Y as in $F4, and A = A, X, L, and R as in $F6.
AddNavigationPresses:
    AND.b #$F0
    STA.b $00
    TYA
    LSR
    LSR
    LSR
    LSR
    AND.b #$0C
    ORA.b $00
    ORA.l !NavigationPresses
    STA.l !NavigationPresses
    RTS

; A8/X8/Y8, forced blank after the dungeon map's fade and save. Save what the
; dungeon map's graphics stage saves for its recovery, and load the overworld
; map at the entrance instead.
DrawInteriorMap:
    LDA.w $0AA1
    STA.l $7EC20E
    LDA.w $0AA3
    STA.l $7EC20F
    LDA.w $0AA2
    STA.l $7EC210
    LDA.b $1C
    STA.l $7EC211
    LDA.b $1D
    STA.l $7EC212

    ; The map reads Link's world, area, and position from these, as for the
    ; overworld.
    LDA.b $8A
    STA.l !SavedArea
    LDA.l $7EC14C
    STA.b $8A
    REP #$20
    LDA.l $7EC148
    STA.l $7EC108
    LDA.l $7EC14A
    STA.l $7EC10A
    STZ.b $EA                ; The item menu leaves BG3 scrolled.
    SEP #$20

    STZ.b $9B                ; The recovery restores HDMA.
    STZ.w $420C
    STZ.w $210B              ; The map's characters begin at $0000.
    LDA.b #$07
    STA.b $11
    LDA.b #$01
    STA.w $0200
    JMP LoadWorldMap

; Forced blank, A8/X8/Y8. Restore the underworld VRAM layout (as SelectDefaultVRAM
; in overworld_vram.asm), and reload the HUD characters, which the overworld
; map and progress screens overwrite.
RestoreInteriorGraphics:
    ; Run hi-jacked instructions:
    STZ.w $420C
    STZ.b $9B

    LDA.b #$13                ; BG1: $1000, 64x64
    STA.w $2107
    LDA.b #$03                ; BG2: $0000, 64x64
    STA.w $2108
    LDA.b #$60                ; BG3: $6000, 32x32
    STA.w $2109
    LDA.b #$22                ; BG1/BG2 characters begin at $2000.
    STA.w $210B
    JML !UploadUiCharacters

; A8/X16. Record the overworld position of the spawn room's exit as the
; entrance, as LoadUnderworldEntrance does when Link enters through a door.
SetSpawnEntrance:
    STZ.w $04AA                ; Run hi-jacked instruction
    REP #$20
    LDX.w #(!ExitCount-1)*2
.next_exit
    LDA.l !ExitRooms,X
    CMP.b $A0
    BEQ .found
    DEX
    DEX
    BPL .next_exit
    BRA .done
.found
    LDA.l !ExitLinkY,X
    STA.l $7EC148
    LDA.l !ExitLinkX,X
    STA.l $7EC14A
    TXA
    LSR
    TAX
    LDA.l !ExitAreas,X
    AND.w #$00FF
    STA.l $7EC14C
.done
    SEP #$20
    JML !PullBlocksTorchesFromROM

assert pc() <= !CloseMap
org !CloseMap
CloseMap:
assert CloseMap == !CloseMap
    LDA.b $1B
    BNE .interior
    INC.w $0200
    RTL
.interior
    LDA.b #$03
    STA.b $11
    LDA.b #$05
    STA.w $0200
    RTL

assert pc() <= !ReloadWorldMap
org !ReloadWorldMap
ReloadWorldMap:
assert ReloadWorldMap == !ReloadWorldMap
    JSR ShowMap
    JSR CopyViewedPalette
    LDA.l !MapRain
    JSL !LoadMarkerPalettes
    RTL

; A16, DB = the bank of !MapCells, Y = a cell's offset. Add a bit to the mask of
; the cell at an offset from it.
macro mark_neighbor(offset, bit)
    LDA.w (!MapCells&$FFFF)+<offset>,Y
    ORA.w #<bit>
    STA.w (!MapCells&$FFFF)+<offset>,Y
endmacro

; A8/X8/Y8, no scratch. Fill !MapCells from the explored screens and the overworld Maps.
BuildMapCells:
    PHB
    REP #$30
    PEA.w (!MapCells>>16)*$0101
    PLB
    PLB
    LDX.w #2*!cells_size-2
.clear
    STZ.w !MapCells&$FFFF,X
    DEX
    DEX
    BPL .clear

    STZ.w !UncoveredRows&$FFFF
    STZ.w (!UncoveredRows&$FFFF)+(!rows_size-2)
    STZ.w (!UncoveredRows&$FFFF)+!rows_size
    STZ.w (!UncoveredRows&$FFFF)+(2*!rows_size-2)
    LDX.w #2*16-2
.copy
    LDA.l !ExploredScreens,X
    STA.w (!UncoveredRows&$FFFF)+2,X
    LDA.l !ExploredScreens+32,X
    STA.w (!UncoveredRows&$FFFF)+!rows_size+2,X
    DEX
    DEX
    BPL .copy

    LDA.l $7EF368
    AND.w #$0003
    STA.w !UncoveredMaps&$FFFF
    LDA.l !SharedExploration
    AND.w #$00FF
    BEQ .shared

    ; Uncover each world's screens in the other too, or every screen if either Map is held.
    LDA.w !UncoveredMaps&$FFFF
    BEQ .store_mask
    LDA.w #$0003
    STA.w !UncoveredMaps&$FFFF
    LDA.w #$FFFF
.store_mask
    STA.w !RowSource&$FFFF
    LDX.w #2*16
.share_row
    LDA.w !UncoveredRows&$FFFF,X
    ORA.w (!UncoveredRows&$FFFF)+!rows_size,X
    ORA.w !RowSource&$FFFF
    STA.w !UncoveredRows&$FFFF,X
    STA.w (!UncoveredRows&$FFFF)+!rows_size,X
    DEX
    DEX
    BNE .share_row
.shared

    ; Uncover the screens between two uncovered ones, side by side or above and below,
    ; until none are left.
.fill
    STZ.w !RowEnd&$FFFF       ; Nonzero after a change
    LDX.w #2*!rows_size-4
.fill_row
    LDA.w !UncoveredRows&$FFFF,X
    ASL
    STA.w !RowSource&$FFFF
    LDA.w !UncoveredRows&$FFFF,X
    LSR
    AND.w !RowSource&$FFFF
    STA.w !RowSource&$FFFF
    LDA.w (!UncoveredRows&$FFFF)-2,X
    AND.w (!UncoveredRows&$FFFF)+2,X
    ORA.w !RowSource&$FFFF
    ORA.w !UncoveredRows&$FFFF,X
    CMP.w !UncoveredRows&$FFFF,X
    BEQ .filled_row
    STA.w !UncoveredRows&$FFFF,X
    INC.w !RowEnd&$FFFF
.filled_row
    DEX
    DEX
    BNE .fill_row
    LDA.w !RowEnd&$FFFF
    BNE .fill

    ; X is the row's offset in !UncoveredRows, and Y the cell's offset.
    LDX.w #0
    LDY.w #2
.next_row
    STY.w !RowCells&$FFFF
    LDA.w !UncoveredRows&$FFFF,X
.next_cell
    LSR
    BCC .covered
    PHA
    ; Each neighbor sees this cell in the opposite direction.
    LDA.w #$8000
    ORA.w !MapCells&$FFFF,Y
    STA.w !MapCells&$FFFF,Y
    %mark_neighbor(-!cells_pitch-2, !uncovered_se)
    %mark_neighbor(-!cells_pitch, !uncovered_s)
    %mark_neighbor(-!cells_pitch+2, !uncovered_sw)
    %mark_neighbor(-2, !uncovered_e)
    %mark_neighbor(2, !uncovered_w)
    %mark_neighbor(!cells_pitch-2, !uncovered_ne)
    %mark_neighbor(!cells_pitch, !uncovered_n)
    %mark_neighbor(!cells_pitch+2, !uncovered_nw)
    ; The low bits are the next cells in the row.
    LDA.b 1,S
    AND.w #$0007
    CMP.w #$0004
    BNE .not_narrow
    %mark_neighbor(2, !narrow)
    %mark_neighbor(4, !narrow)
.not_narrow
    PLA
.covered
    INY
    INY
    CMP.w #0
    BNE .next_cell
    LDA.w !RowCells&$FFFF
    CLC
    ADC.w #!cells_pitch
    TAY
    INX
    INX
    CPX.w #2*!rows_size
    BCS .done
    JMP .next_row
.done
    SEP #$30
    PLB
    RTS

; A16/X16, DB = the bank of !MapRows. Replace a cloud tile at an offset from !MapRows+Y
; unless the edge pattern at X keeps it.
macro apply_edge(offset)
    LDA.l !WorldCloudEdges+<offset>,X
    BEQ ?keep
    STA.w (!MapRows&$FFFF)+<offset>,Y
?keep:
endmacro

; A16, X/Y8, no scratch. Compose both worlds' tilemap row A in !MapRows. Preserve
; X/Y.
ComposeMapRow:
    PHX
    PHY
    PHB
    REP #$10
    PEA.w (!MapRows>>16)*$0101
    PLB
    PLB
    STA.w !ComposedRow&$FFFF
    XBA
    LSR
    STA.w !RowSource&$FFFF
    STZ.w !RowBuffer&$FFFF
    LDA.w #$0002             ; The Light World's Map, then the Dark World's.
    STA.w !RowMapBit&$FFFF
    ; Rows of cells start at tile row 14.
    LDA.w !ComposedRow&$FFFF
    LSR
    SEC
    SBC.w #7
    ASL
    ASL
    STA.w !RowCells&$FFFF
    ASL
    ASL
    ASL
    CLC
    ADC.w !RowCells&$FFFF
    STA.w !RowCells&$FFFF
    LDA.w !ComposedRow&$FFFF
    AND.w #$0001
    ASL
    ASL
    STA.w !RowEdges&$FFFF

.next_world
    LDA.w !RowBuffer&$FFFF
    CLC
    ADC.w #!MapRows&$FFFF
    TAY
    LDA.w !UncoveredMaps&$FFFF
    AND.w !RowMapBit&$FFFF
    BEQ .covered
    LDA.w !RowSource&$FFFF
    CLC
    ADC.w #!WorldMapTilemaps&$FFFF
    TAX
    LDA.w #$007F
    MVN !MapRows>>16,!WorldMapTilemaps>>16
    BRL .world_done
.covered
    LDA.w !RowSource&$FFFF
    CLC
    ADC.w #!WorldCloudTilemaps&$FFFF
    TAX
    LDA.w #$007F
    MVN !MapRows>>16,!WorldCloudTilemaps>>16

    LDA.w !ComposedRow&$FFFF
    SEC
    SBC.w #14
    CMP.w #2*!cells_width
    BCC .in_cells
    BRL .world_done          ; Beyond the cells
.in_cells

    ; X is the cell's offset, and Y the offset of its tiles in !MapRows. Columns
    ; of cells start at tile column 14.
    LDX.w !RowCells&$FFFF
    LDA.w !RowBuffer&$FFFF
    CLC
    ADC.w #14*2
    TAY
    ADC.w #2*2*!cells_width
    STA.w !RowEnd&$FFFF
.next_cell
    LDA.w !MapCells&$FFFF,X
    BEQ .cell_done
    BMI .uncovered
    PHX
    ORA.w !RowEdges&$FFFF
    TAX
    %apply_edge(0)
    %apply_edge(2)
    PLX
    BRA .cell_done
.uncovered
    PHX
    TYA
    SEC
    SBC.w !RowBuffer&$FFFF
    CLC
    ADC.w !RowSource&$FFFF
    TAX
    LDA.l !WorldMapTilemaps,X
    STA.w !MapRows&$FFFF,Y
    LDA.l !WorldMapTilemaps+2,X
    STA.w (!MapRows&$FFFF)+2,Y
    PLX
.cell_done
    INX
    INX
    INY #4
    CPY.w !RowEnd&$FFFF
    BCC .next_cell

    ; In the row of the tower's base, copy the base from the uncovered tilemap if either of
    ; the tower's screens or of the two below them is uncovered.
    LDA.l !TowerSprites+!tower_base
    EOR.w !RowSource&$FFFF
    AND.w #$1F80              ; The row's offset in either world
    BNE .world_done
    LDA.l !TowerSprites+!tower_row
    LDX.w !RowBuffer&$FFFF    ; Zero for the Light World
    BEQ .check_tower
    CLC
    ADC.w #!rows_size
.check_tower
    TAX
    LDA.w !UncoveredRows&$FFFF,X
    ORA.w (!UncoveredRows&$FFFF)+2,X
    AND.l !TowerSprites+!tower_screens
    BEQ .world_done
    LDA.l !TowerSprites+!tower_base
    AND.w #$007F
    PHA
    CLC
    ADC.w !RowSource&$FFFF
    TAX
    PLA
    CLC
    ADC.w !RowBuffer&$FFFF
    TAY
    LDA.l !WorldMapTilemaps,X
    STA.w !MapRows&$FFFF,Y
    LDA.l !WorldMapTilemaps+2,X
    STA.w (!MapRows&$FFFF)+2,Y

.world_done
    LDA.w !RowSource&$FFFF
    CLC
    ADC.w #$2000
    STA.w !RowSource&$FFFF
    LDA.w !RowCells&$FFFF
    CLC
    ADC.w #!cells_size
    STA.w !RowCells&$FFFF
    LDA.w !RowEdges&$FFFF
    CLC
    ADC.w #!edges_size
    STA.w !RowEdges&$FFFF
    LDA.w #$0080
    STA.w !RowBuffer&$FFFF
    LSR.w !RowMapBit&$FFFF
    BEQ .done
    JMP .next_world
.done
    SEP #$10
    PLB
    PLY
    PLX
    RTS

; Forced blank, A8/X8/Y8. Load the characters and colors of the tower tops and of the portal
; and whirlpool markers, darkened in rain to match the map.
LoadMapSprites:
    LDA.b #$80
    STA.w $2115
    LDA.b #!TowerSprites>>16
    STA.w $4304
    REP #$20
    LDA.w #$1801
    STA.w $4300
    LDA.w #!TowerSprites&$FFFF
    STA.w $4302
    LDY.b #$01
    LDA.w #!TowerTopVRAM
    STA.w $2116
    LDA.w #!tower_row_size
    STA.w $4305
    STY.w $420B
    LDA.w #!TowerBottomVRAM
    STA.w $2116
    LDA.w #!tower_row_size
    STA.w $4305
    STY.w $420B
    LDA.w #!MapMarkerGraphics&$FFFF ; In the same bank
    STA.w $4302
    LDA.w #!MapMarkerVRAM
    STA.w $2116
    LDA.w #!map_marker_characters_size
    STA.w $4305
    STY.w $420B

    ; In rain, halve each color, as the color math with black does to the map.
    LDA.l !MapRain
    TAY
    LDX.b #30
.next_color
    LDA.l !TowerSprites+!tower_colors,X
    CPY.b #0
    BEQ .store
    AND.w #$7BDE              ; Clear each component's low bit before halving.
    LSR
.store
    STA.l !TowerPalette,X
    DEX
    DEX
    BNE .next_color
    SEP #$20
    JMP LoadMapMarkerColors

; A8/X8/Y8, scratch $0C-$0F. Draw the top of the tower in the world of $8A while clouds
; cover either of its two screens. Where the map shows part of the tower, the sprite
; matches it or is behind it. X is clobbered.
DrawCoveredTower:
    REP #$30
    LDA.l !TowerSprites+!tower_row
    TAX
    LDA.b $8A
    AND.w #$0040
    BEQ .check_screens
    TXA
    CLC
    ADC.w #!rows_size
    TAX
.check_screens
    LDA.l !UncoveredRows,X
    AND.l !TowerSprites+!tower_screens
    CMP.l !TowerSprites+!tower_screens
    SEP #$30                  ; Keeps Z.
    BEQ .done
    LDA.b $8A
    AND.b #$40
    TAX
    LDA.b #$02                ; The Light World's Map bit, or the Dark World's.
    CPX.b #$00
    BEQ .check_map
    LSR
.check_map
    AND.l $7EF368
    BNE .done

    ; Keep a tower that is partly past the left or top edge.
    REP #$20
    LDA.l !TowerSprites+!tower_position
    SEC
    SBC.b $E0
    STA.b $0C
    CLC
    ADC.w #15
    CMP.w #256+15
    BCS .done
    LDA.l !TowerSprites+!tower_position+2
    CLC                       ; The first visible scanline is 1.
    SBC.b $E6
    STA.b $0E
    CLC
    ADC.w #15
    CMP.w #224+15
    BCS .done
    SEP #$20
    LDA.b $0C
    STA.w $0800+(4*!TowerSlot)
    LDA.b $0E
    STA.w $0801+(4*!TowerSlot)
    LDA.b #!TowerTile
    CPX.b #$00
    BEQ .tile
    LDA.b #!TowerTile+2
.tile
    STA.w $0802+(4*!TowerSlot)
    LDA.b #!TowerAttributes
    STA.w $0803+(4*!TowerSlot)
    LDA.b $0D                 ; The ninth X bit
    AND.b #$01
    ORA.b #$02                ; 16x16
    STA.w $0A20+!TowerSlot
.done
    SEP #$20
    RTL

; A8/X8/Y8. Brighten the flute map one step, and advance at full brightness. The gameplay
; map advances at once, to take input while it fades in.
BrightenWorldMap:
    LDA.b $11
    CMP.b #$0A
    BEQ .flute
    INC.w $0200
    JMP PanWorldMap
.flute
    JSL !BrightenMap
    BCC DrawFadingMap
; Entered by fallthrough from BrightenWorldMap.
AdvanceMapStage:
    INC.w $0200
; Entered by fallthrough from AdvanceMapStage.
DrawFadingMap:
    LDA.b $11
    CMP.b #$0A
    BEQ .flute
    JML DrawViewedMap
.flute
    JML hook_follow_flute_selection

; A8/X8/Y8. Dim the map one step, and leave it at blank.
DimWorldMap:
    JSR DimMap
    BNE DrawFadingMap
    JML return_blank_world_map

; A8/X8/Y8. As DimWorldMap, but also restore the $8A replaced by DrawInteriorMap, which
; the markers need until blank.
DimInteriorMap:
    JSR DimMap
    BNE DrawFadingMap
    LDA.l !SavedArea
    STA.b $8A
    JML return_blank_interior_map

; A8. Dim the map one step. Return Z set at zero.
DimMap:
    LDA.b $13
    SEC
    SBC.l !MapFadeSteps
    BPL .store
    LDA.b #$00
.store
    STA.b $13
    RTS

; A8. Dim gameplay one step. Return the brightness in A, with Z set accordingly.
DimGameplay:
    LDA.b $13
    SEC
    SBC.l !MapFadeSteps+1
    BPL .store
    LDA.b #$00
.store
    STA.b $13
    RTS

; A8. Brighten gameplay one step. Return the brightness in A.
BrightenGameplay:
    LDA.b $13
    CLC
    ADC.l !MapFadeSteps+1
    CMP.b #$0F
    BCC .store
    LDA.b #$0F
.store
    STA.b $13
    RTL

; A8. Dim gameplay one step, and leave it at blank.
DimGameplayForWorldMap:
    JSR DimGameplay
    BNE .done
    JML return_blank_gameplay_for_world_map
.done
    RTL

; A8. As DimGameplayForWorldMap, in an interior.
DimGameplayForInteriorMap:
    JSR DimGameplay
    BNE .done
    JML return_blank_gameplay_for_interior_map
.done
    RTL

assert pc() <= !TowerSprites
org !TowerSprites
TowerSprites:
assert TowerSprites == !TowerSprites
skip !tower_data_size

; Written by the patcher for each index in DrawWorldMapPrizes.dungeons (the Tower of Hera's
; entry is unused):
;   +0: dw the offset in !UncoveredRows of the row of the dungeon's door
;   +2: dw the bit of the door's screen in its row
assert pc() <= !PrizeDoorScreens
org !PrizeDoorScreens
PrizeDoorScreens:
assert PrizeDoorScreens == !PrizeDoorScreens
skip 11*4

assert pc() <= !MapMarkers
org !MapMarkers
MapMarkers:
assert MapMarkers == !MapMarkers
skip !map_marker_count*!map_marker_size

assert pc() <= !MapMarkerGraphics
org !MapMarkerGraphics
MapMarkerGraphics:
assert MapMarkerGraphics == !MapMarkerGraphics
skip !map_marker_graphics_size

; A8/X8/Y8. Load the viewed world's portal and whirlpool colors for upload with the rest of
; the palettes, halved in rain like the tower tops'. Clobbers A/X/Y.
LoadMapMarkerColors:
    REP #$20
    LDA.l !MapRain
    TAY
    LDX.b #!map_marker_colors_size-2
.next_color
    LDA.w !ViewedArea
    AND.w #$0040
    BNE .dark
    LDA.l MapMarkerGraphics+!map_marker_characters_size,X
    BRA .dim
.dark
    LDA.l MapMarkerGraphics+!map_marker_characters_size+!map_marker_colors_size,X
.dim
    CPY.b #0
    BEQ .store
    AND.w #$7BDE              ; Clear each component's low bit before halving.
    LSR
.store
    STA.l !MapMarkerColors,X
    DEX
    DEX
    BPL .next_color
    SEP #$20
    RTS

; A8/X8/Y8, scratch $0B-$0F. Draw a marker for each portal and whirlpool in the world of $8A
; whose screen is uncovered, or for all of them if the world's overworld Map is held.
; Clobbers X and $7EC108-$7EC10B.
DrawMapMarkers:
    LDA.l !MapMarkerTimer
    INC A
    CMP.b #!map_marker_cycle
    BCC .store_timer
    LDA.b #0
.store_timer
    STA.l !MapMarkerTimer
    LDX.b #(!light_marker_count-1)*!map_marker_size
    LDA.b $8A
    AND.b #$40
    BEQ .next
    LDX.b #(!map_marker_count-1)*!map_marker_size
.next
    PHX
    LDA.b #$02                ; The Light World's Map bit, or the Dark World's.
    CPX.b #!light_marker_count*!map_marker_size
    BCC .check_map
    LSR
.check_map
    AND.l $7EF368
    BNE .draw
    REP #$20
    LDA.l MapMarkers+6,X
    STA.b $0E
    LDA.l MapMarkers+4,X
    TAX
    LDA.l !UncoveredRows,X
    AND.b $0E
    SEP #$20                  ; Keeps Z.
    BEQ .advance
    LDA.b $01,S
    TAX
.draw
    REP #$20
    LDA.l MapMarkers,X
    STA.l $7EC10A
    LDA.l MapMarkers+2,X
    STA.l $7EC108
    SEP #$20
    JSL ProjectMapMarker
    BCC .advance

    LDA.l !MapMarkerTimer
    LSR
    LSR
    LSR
    LSR
    CPX.b #!portal_count*!map_marker_size
    BCS .whirlpool
.wrap_portal_frame
    CMP.b #!portal_frames
    BCC .portal
    SBC.b #!portal_frames     ; Carry is set.
    BRA .wrap_portal_frame
.portal
    ADC.b #!PortalTile        ; Carry is clear.
    BRA .store_tile
.whirlpool
    AND.b #!whirlpool_frames-1
    CLC
    ADC.b #!WhirlpoolTile
.store_tile
    STA.b $0D
    LDA.b #!MapMarkerAttributes
    STA.b $0C
    STZ.b $0B                 ; 8x8
    TXA
    LSR
    LSR
    LSR
    CLC
    ADC.b #!MapMarkerSlot
    TAX
    JSL DrawWorldMapSprite
.advance
    PLA
    CMP.b #!light_marker_count*!map_marker_size
    BEQ .done                 ; The first of the Dark World's
    SEC
    SBC.b #!map_marker_size
    TAX
    BPL .next
.done
    RTL
assert pc() <= !free_space_bank_ad_end

; Written by the patcher for the Light World, then the Dark World.
org !free_space_bank_b6_start
WorldCloudTilemaps:
assert WorldCloudTilemaps == !WorldCloudTilemaps
skip $4000

assert pc() <= !WorldCloudEdges
org !WorldCloudEdges
WorldCloudEdges:
assert WorldCloudEdges == !WorldCloudEdges
skip 2*!edges_size
assert pc() <= !free_space_bank_b6_end

org !free_space_bank_cb_start
IntroMapGraphics:
assert IntroMapGraphics == !IntroMapGraphics
skip $4000

assert pc() == !IntroMapTilemap
org !IntroMapTilemap
IntroMapTilemap:
assert IntroMapTilemap == !IntroMapTilemap
skip $1000

assert pc() <= !WorldMapPalettes
org !WorldMapPalettes
WorldMapPalettes:
assert WorldMapPalettes == !WorldMapPalettes
skip $0300
assert pc() <= !free_space_bank_cb_end
