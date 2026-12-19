; Load the generated Mode 7 maps and display their uncollected dungeon prizes and
; the fortune tellers' active hints.
lorom
incsrc "symbols.inc"

!free_space_bank_a0_start = $A09B80
!free_space_bank_a0_end = $A09E00
!free_space_bank_ca_start = $CA8000
!free_space_bank_ca_end = $CB8000
!free_space_bank_cb_start = $CB8000
!free_space_bank_cb_end = $CBF300

; The original routine uses 8-bit A, 16-bit Y, and scratch $00-$02; X is unused.
; It returns with 8-bit A/X/Y. Keep the same widths and scratch ownership.
org $80E3D9
hook_load_world_map_characters:
    JML LoadWorldMapCharacters

org $808E57
hook_upload_world_map_tilemap:
    LDA.b #!WorldMapTilemaps>>16

; A is 16-bit and X/Y are 8-bit here. Only A and scratch $02/$04 change.
org $808E64
hook_initialize_world_map_tilemap_cursor:
    JSL InitializeWorldMapTilemapCursor

org $808E84
    ADC.w #!WorldMapTilemaps&$FFFF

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

; Both worlds upload a full tilemap in the preceding stage.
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

; Call the native map projection and sprite routines from bank $8A.
ProjectWorldMapPrize:
    JSR $C59B
; Entered by fallthrough from ProjectWorldMapPrize.
ProjectWorldMapMarker:
    JSR $C3B1
    RTL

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

org !free_space_bank_a0_start
LoadWorldMapCharacters:
    LDA.b #$80
    STA.w $2115
    STZ.w $2116
    STZ.w $2117
    REP #$30
    JSL GetWorldMapIndex
    CMP.w #$0002
    SEP #$20
    BEQ .intro
    LDY.w #!WorldMapGraphics&$FFFF
    CMP.b #$00
    BEQ .gameplay
    LDY.w #(!WorldMapGraphics+$4000)&$FFFF
.gameplay
    LDA.b #!WorldMapGraphics>>16
    BRA .source
.intro
    LDY.w #IntroMapGraphics&$FFFF
    LDA.b #IntroMapGraphics>>16
.source
    STA.b $02
    STY.b $00
    LDY.w #$0000
.next
    LDA.b [$00],Y
    STA.w $2119
    INY
    LDA.b [$00],Y
    STA.w $2119
    INY
    LDA.b [$00],Y
    STA.w $2119
    INY
    LDA.b [$00],Y
    STA.w $2119
    INY
    CPY.w #$4000
    BNE .next
    SEP #$10
    RTL

InitializeWorldMapTilemapCursor:
    STZ.b $04 ; Run hi-jacked instruction

    JSL GetWorldMapIndex
    XBA
    ASL
    ASL
    ASL
    ASL
    STA.b $02
    RTL

; A16 in/out. The attract module uses the third map throughout its Mode 7 scene.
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
    REP #$30
    PHX
    LDX.w $040A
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
    PLX
    SEP #$30
    CMP.b #$00
    RTL

; Entry and exit are A8/X8/Y8. The native projection uses scratch $00/$0E/$0F
; and clobbers X. Y holds the OAM slot, and the native exit restores $7EC108-$7EC10B.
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
    JSL ProjectWorldMapPrize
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
    JSL ProjectWorldMapMarker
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

org !free_space_bank_ca_start
WorldMapGraphics:
assert WorldMapGraphics == !WorldMapGraphics
skip $8000
assert pc() <= !free_space_bank_ca_end

org !free_space_bank_cb_start
IntroMapGraphics:
skip $4000

assert pc() == !WorldMapTilemaps
org !WorldMapTilemaps
WorldMapTilemaps:
assert WorldMapTilemaps == !WorldMapTilemaps
skip $3000

assert pc() <= !WorldMapPalettes
org !WorldMapPalettes
WorldMapPalettes:
assert WorldMapPalettes == !WorldMapPalettes
skip $0300
assert pc() <= !free_space_bank_cb_end
