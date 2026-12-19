; Fixed-scale gameplay and flute maps. The attract scene enters the shared
; Mode 7 loader directly and keeps its own zoom and tilemap transfer. R and L on
; the gameplay map open the dungeon and overworld progress screens
; (progress_screens.asm).
;
; X in an interior also opens the gameplay map, except in Ganon's room. It
; enters through the vanilla dungeon map's fade and save, and leaves through its
; restore stages, which rebuild the room. The map then shows the overworld area
; and position at which Link entered the interior. In a dungeon, the map loads
; unseen and the progress screens open on the dungeon's map page.
lorom
incsrc "symbols.inc"

!free_space_bank_ab_start = $AB8000
!free_space_bank_ab_end = $AC8000
!free_space_bank_ad_start = $AD8000
!free_space_bank_ad_end = $ADC500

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

; Both gameplay callers enter after the fade. Leave BGMODE at Mode 1.
org $8ABA42
    RTL

org $8ABA43
hook_load_gameplay_map:
    JML LoadMode1Map
assert pc() <= $8ABA4F

org $8AB9B8
hook_select_gameplay_map:
    dw hook_load_gameplay_map

org $8AB76E
hook_load_flute_map:
    JSL hook_load_gameplay_map

org $8ABA5F
return_world_map_palette:

org $8ABA8C
hook_queue_world_map_upload:
    JSL QueueIntroTilemap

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

org $8AC59B
    RTS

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

org !free_space_bank_ab_start
Mode1MapGraphics:
assert Mode1MapGraphics == !Mode1MapGraphics
skip $8000
assert pc() <= !free_space_bank_ab_end

org !free_space_bank_ad_start
Mode1MapTilemaps:
assert Mode1MapTilemaps == !Mode1MapTilemaps
skip $4000

; A/X/Y are 8-bit at both ends. During forced blank DMA0 is available;
; BG1 and BG2 already share character base $0000 in the overworld layout.
LoadMode1Map:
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
    LDX.w #!Mode1MapGraphics&$FFFF
    STX.w $4302
    LDX.w #$8000
    STX.w $4305
    LDA.b #!Mode1MapGraphics>>16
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
    ADC.w #!Mode1MapTilemaps&$FFFF
    STA.w $4302
    LDY.b #$80
    STY.w $2115
    LDY.b #!Mode1MapTilemaps>>16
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
    LDA.b #$01
    STA.w $0200
    JMP LoadMode1Map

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

assert pc() <= !ReloadMode1Map
org !ReloadMode1Map
ReloadMode1Map:
assert ReloadMode1Map == !ReloadMode1Map
    JSR ShowMap
    JSR CopyViewedPalette
    RTL
assert pc() <= !free_space_bank_ad_end
