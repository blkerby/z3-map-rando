; The gameplay and flute maps, and the generated Mode 7 map of the intro's
; castle zoom.
;
; The gameplay and flute maps run at a fixed scale in Mode 1, with markers for
; the uncollected dungeon prizes and the fortune tellers' active hints. R and L
; on the gameplay map open the dungeon and overworld progress screens
; (progress_screens.asm).
;
; X in an interior also opens the gameplay map, except in Ganon's room. It
; enters through the vanilla dungeon map's fade and save, and leaves through its
; restore stages, which rebuild the room. The map then shows the overworld area
; and position at which Link entered the interior. In a dungeon, the map loads
; unseen and the progress screens open on the dungeon's map page.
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
!free_space_bank_ad_end = $ADC500
!free_space_bank_cb_start = $CB8000
!free_space_bank_cb_end = $CBD300

; $8A while the map is open from an interior, which sets $8A to the entrance's
; area (vanilla free WRAM).
!SavedArea = $7F5000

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
hook_select_world_map_rain_color_math:
    JSL GetWorldMapRainContext
    NOP
    NOP
    BEQ return_world_map_color_math
assert pc() == $8ABA30

org $8ABA38
return_world_map_color_math:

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
    INC.w $0200
    RTL

; Link and the portal are already drawn. The native exit restores their saved coordinates.
org $8AC012
hook_draw_world_map_prizes:
    JSL DrawWorldMapPrizes
    JSL DrawWorldMapHintMarkers
    JMP.w return_restore_world_map_coordinates

; Call the native map sprite routines from bank $8A.
DrawWorldMapPrize:
    LDA.b $0D
    CMP.b #$64
    BEQ DrawWorldMapSprite
    ; Pendants share the crystal icon phase.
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
    JSL hook_load_gameplay_map

org $8ABA5F
return_world_map_palette:

org $8ABAC9
hook_brighten_world_map:
    JML BrightenWorldMap
org $8ABACD
return_brighten_world_map:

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

org !free_space_bank_a0_start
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

; Entry and return use 8-bit A/X/Y; preserve X/Y and scratch RAM.
GetWorldMapRainContext:
    PHX
    LDX.w $040A
    BRA SelectWorldMapRain

GetInteriorMapRainContext:
    PHX
    LDX.b $8A                 ; Entrance area, including for indoor spawns.

; Entered by fallthrough from GetInteriorMapRainContext.
SelectWorldMapRain:
    REP #$30
    JSL !GetRainContext
    SEP #$20
    CMP.b #$00
    BEQ .done

    PHA
    LDA.b $11
    CMP.b #$07                ; The shared map setup also runs for the flute menu.
    BNE .restore_context
    PLA
    PHA
    CMP.b #$02
    REP #$20
    LDA.w #!LightRainGroundColor
    BCC .tint
    LDA.w #!DarkRainGroundColor
.tint
    PHA
    LDX.w #$0182              ; Green pendant uses OBJ palette 4.
.next_color
    LDA.l $7EC300,X
    %tint_rain_sprite_color()
    INX
    INX
    CPX.w #$01A0
    BNE .next_color
    PLA
    SEP #$20
.restore_context
    PLA
.done
    SEP #$30
    PLX
    CMP.b #$00
    RTL

; Entry and exit are A8/X8/Y8. The projection uses scratch $0E/$0F, and the
; sprite routine $00. Y holds the OAM slot, and the native exit restores
; $7EC108-$7EC10B.
DrawWorldMapPrizes:
    LDY.b #$0E
    LDX.b #$00
    LDA.b $8A
    AND.b #$40
    BEQ .next
    LDX.b #$04
.next
    LDA.l .dungeons,X
    BMI .done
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
    BNE .advance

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
    LDA.l .icon_offsets,X
    TAX
    LDA.l $8ABEF2,X
    STA.b $0C
    LDA.l $8ABEF3,X
    STA.b $0D
    LDA.b #$02
    STA.b $0B
    TYX
    JSL DrawWorldMapPrize
    PLX
.advance
    DEY
    INX
    BRA .next
.done
    RTL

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
; own world's map, with vanilla's red X in OAM slots $01 and $02, above the
; prizes. Entry and exit are A8/X8/Y8, and scratch use is as for the prizes.
DrawWorldMapHintMarkers:
    LDY.b #$01
    LDA.l !LastFortuneHint
    JSR DrawWorldMapHintMarker
    LDY.b #$02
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
    STZ.b $1D
    STZ.b $1E
    STZ.b $1F
    STZ.b $96
    STZ.b $97
    STZ.b $98
    LDA.b $8A
    STA.w !ViewedArea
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

    REP #$20
    JSR GetTopRow
    STA.w !MapTopRow
    LDX.b #32
.fill
    PHA
    JSR UploadMapRow
    PLA
    INC A
    DEX
    BNE .fill
    SEP #$20
    RTS

; Forced blank, A8/X8/Y8. Reload the HUD graphics, which the Dark World BG1
; window and the progress screens overwrite, from scratch. X is initialized by
; the palette restore immediately after this hook.
RestoreMapHud:
    JSL !UploadUiCharacters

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

; A16 = source row. DMA0 consumes two consecutive 64-byte halves per
; world. Preserve X (initial fill count). Y is free here and in NMI.
UploadMapRow:
    AND.w #$003F
    XBA
    LSR
    CLC
    ADC.w #!WorldMapTilemaps&$FFFF
    STA.w $4302
    LDY.b #$80
    STY.w $2115
    LDY.b #!WorldMapTilemaps>>16
    STY.w $4304
    LDY.b #$18
    STY.w $4301
    LDY.b #$01
    STY.w $4300
    LSR
    LSR
    AND.w #$03E0
    ORA.w #$6000
    PHA
    JSR UploadMapHalves
    LDA.w $4302
    CLC
    ADC.w #$1F80             ; Next world's row, less the 128 bytes consumed.
    STA.w $4302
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
    LDA.b $F6
    AND.b #$40               ; X
    BEQ .open
    JMP CloseMap
.open
    LDA.b $F6
    AND.b #$30               ; L or R
    BEQ .switch
    LDY.b #$24               ; Vanilla zoom SFX3, as for Y.
    STY.w $012F
    LDX.b #$01               ; Overworld progress
    BIT.b #$10               ; R
    BNE .start
    INX                      ; Dungeon progress
.start
    STX.w !ProgressScreen
    INC.w !ProgressState
.progress
    JSL !RunProgressScreens
    BCC .hidden
    JML DrawViewedMap
.hidden
    RTL
.switch
    LDA.b $F4
    AND.b #$40               ; Y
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
    JSR QueueMapScroll
    JML DrawViewedMap

; A8/X8/Y8. Copy the viewed world's palette for upload in the next NMI.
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
    RTS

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

; A8. While the progress screens open on a dungeon's map page, skip brightening
; the map.
BrightenWorldMap:
    LDA.w !ProgressState
    BEQ .brighten
    INC.w $0200
    RTL
.brighten
    ; Run hi-jacked instructions:
    INC.b $13
    LDA.b $13

    JML return_brighten_world_map

; A8. Return Z set for the dungeon map or the overworld map.
CheckInteriorMap:
    LDA.b $11
    CMP.b #$03
    BEQ .done
    CMP.b #$07
.done
    RTL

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
    SEP #$20

    STZ.b $9B                ; The recovery restores HDMA.
    STZ.w $420C
    STZ.w $210B              ; The map's characters begin at $0000.
    LDA.b #$07
    STA.b $11
    JSL GetInteriorMapRainContext
    BEQ .load
    LDA.b #$80                ; Match the outdoor map's rain color math.
    STA.b $99
    LDA.b #$61
    STA.b $9A
.load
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
    LDA.l !SavedArea
    STA.b $8A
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
    RTL
assert pc() <= !free_space_bank_ad_end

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
