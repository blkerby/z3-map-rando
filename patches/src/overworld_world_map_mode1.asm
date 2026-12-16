; Fixed-scale gameplay and flute maps. The attract scene enters the shared
; Mode 7 loader directly and keeps its own zoom and tilemap transfer.
lorom
incsrc "symbols.inc"

!free_space_bank_ab_start = $AB8000
!free_space_bank_ab_end = $AC8000
!free_space_bank_ac_start = $AC8000
!free_space_bank_ac_end = $AD8000
!free_space_bank_ad_start = $AD8000
!free_space_bank_ad_end = $ADC300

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

org $8ABB05
hook_control_world_map:
    JML PanWorldMap

org $8ABBF1
return_draw_world_map:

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

org !free_space_bank_ac_start
DarkMapGraphics:
skip $8000
assert pc() <= !free_space_bank_ac_end

org !free_space_bank_ad_start
Mode1MapTilemaps:
assert Mode1MapTilemaps == !Mode1MapTilemaps
skip $4000

; A/X/Y are 8-bit at both ends. During forced blank DMA0 is available;
; BG1 and BG2 already share character base $0000 in the overworld layout.
LoadMode1Map:
    LDA.b #$11
    STA.b $1C
    STZ.b $1D
    STZ.b $1E
    STZ.b $1F
    STZ.b $96
    STZ.b $97
    STZ.b $98
    LDA.b #$63
    STA.w $2107
    LDA.b #$80
    STA.w $2115
    REP #$10
    LDX.w #$1801
    STX.w $4300
    LDX.w #$0000
    STX.w $2116
    LDX.w #!Mode1MapGraphics&$FFFF
    STX.w $4302
    LDX.w #$8000
    STX.w $4305
    LDA.b $8A
    AND.b #$40
    BEQ .light
    LDA.b #DarkMapGraphics>>16
    LDY.w #(!Mode1MapTilemaps+$2000)&$FFFF
    BRA .upload
.light
    LDA.b #!Mode1MapGraphics>>16
    LDY.w #!Mode1MapTilemaps&$FFFF
.upload
    STA.w $4304
    LDA.b #$01
    STA.w $420B
    LDX.w #$6000
    STX.w $2116
    STY.w $4302
    LDA.b #!Mode1MapTilemaps>>16
    STA.w $4304
    LDX.w #$2000
    STX.w $4305
    LDA.b #$01
    STA.w $420B
    SEP #$10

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
    JML return_world_map_palette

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

; A8/X8/Y8, no scratch. X closes the map. Pan two pixels per frame.
PanWorldMap:
    LDA.b $F6
    AND.b #$40
    BEQ .pan
    INC.w $0200
    RTL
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
    JML return_draw_world_map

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
assert pc() <= !free_space_bank_ad_end
