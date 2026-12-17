; Dungeon progress screen, opened with R from the Mode 1 overworld map. It runs
; within the map's control stage while !DungeonProgressState is nonzero. Each
; world has its own page: a BG2 tilemap written by the patcher, and a BG3
; tilemap for the HUD's key tiles. L returns to the map, Y switches pages at once,
; and X closes the map through its usual restore stages. Loading the screen draws
; each dungeon's Small Key slots, Big Key, and item location symbols from the
; current save state.
lorom
incsrc "symbols.inc"

!free_space_bank_ae_start = $AE8000
!free_space_bank_ae_end = $AEDC00

; !DungeonProgressState values after the map's own zero.
!state_fade_out_map = 1
!state_fade_in_screen = 2
!state_screen = 3
!state_fade_out_screen = 4
!state_fade_in_map = 5

; Brightness change per frame, for 8-frame fades.
!fade_step = 2

; Priority, BG3 palette 0, the HUD's transparent tile.
!TileBlank = $207F

; Added to a BG2 tilemap word in palette 2 to select palette 3, in which bright
; symbols appear faded and the gold Big Key gray.
!FadedPalette = $0400

; BG2 tilemaps at $6000 and $6400, BG3 tilemaps at $6800 and $6C00, all 32x32.
!PageBG2SC = $60
!PageBG3SC = $68

org !free_space_bank_ae_start
DungeonProgressCharacters:
assert DungeonProgressCharacters == !DungeonProgressCharacters
skip $4000

assert pc() <= !DungeonProgressTilemaps
org !DungeonProgressTilemaps
DungeonProgressTilemaps:
assert DungeonProgressTilemaps == !DungeonProgressTilemaps
skip $1000

assert pc() <= !DungeonProgressPalettes
org !DungeonProgressPalettes
DungeonProgressPalettes:
assert DungeonProgressPalettes == !DungeonProgressPalettes
skip $40

; Written by the patcher:
;   +0: dw the BG2 tilemap word of an unrevealed location's "?"
;   +2: dw the BG2 tilemap words of the gold Big Key's top-left, top-right,
;       bottom-left, and bottom-right characters
;   +10: per dungeon, until $FFFF:
;     dw byte offset of its HUD key slots in !DungeonKeySlots (8 * row)
;     dw BG3 VRAM word address of its first key slot; the slots follow in rows
;        of 3
;     dw its bit in the saved Big Key word ($7EF366)
;     dw BG2 VRAM word address of its Big Key's top-left, or 0 for none
;     per item location, until $0000:
;       dw BG2 VRAM word address
;       dw its revealed symbol's BG2 tilemap word, already in the faded palette
;          for an empty location
;       dw collected flag address in bank $7E
;       dw collected flag mask
;       dw bit in the saved Map word revealing it, or 0 if always revealed
assert pc() <= !DungeonProgressTable
org !DungeonProgressTable
DungeonProgressTable:
assert DungeonProgressTable == !DungeonProgressTable
skip $7C0

assert pc() <= !SelectDungeonProgressPage
org !SelectDungeonProgressPage
SelectDungeonProgressPage:
assert SelectDungeonProgressPage == !SelectDungeonProgressPage
    LDA.w !ViewedArea
    AND.b #$40
    LSR
    LSR
    LSR
    LSR
    PHA
    ORA.b #!PageBG2SC
    STA.w $2108
    PLA
    ORA.b #!PageBG3SC
    STA.w $2109
    RTL

assert pc() <= !RunDungeonProgress
org !RunDungeonProgress
RunDungeonProgress:
assert RunDungeonProgress == !RunDungeonProgress
    LDA.w !DungeonProgressState
    ASL
    TAX
    JMP (.states-2,X)

.states
    dw FadeOutMap
    dw FadeInScreen
    dw ControlScreen
    dw FadeOutScreen
    dw FadeInMap

FadeOutMap:
    JSR DimScreen
    BCS .done
    JSR LoadScreen
    STZ.b $13
    INC.w !DungeonProgressState
    CLC
.done
    RTL

FadeInScreen:
    JSR BrightenScreen
    BCC .done
    INC.w !DungeonProgressState
.done
    CLC
    RTL

ControlScreen:
    LDA.b $F6
    BIT.b #$40               ; X
    BEQ .not_closed
    STZ.w !DungeonProgressState
    INC.w $0200
    CLC
    RTL
.not_closed
    AND.b #$20               ; L
    BEQ .switch
    INC.w !DungeonProgressState
    CLC
    RTL
.switch
    LDA.b $F4
    AND.b #$40               ; Y
    BEQ .done
    LDA.b #$24               ; Vanilla zoom SFX3, as on the map.
    STA.w $012F
    LDA.w !ViewedArea
    EOR.b #$40
    STA.w !ViewedArea
    LDA.b #$15
    STA.b $17
.done
    CLC
    RTL

FadeOutScreen:
    JSR DimScreen
    BCC .reload
    CLC
    RTL
.reload
    REP #$20
    STZ.b $E8
    STZ.b $EA
    SEP #$20
    JSL !ReloadMode1Map
    STZ.b $13
    INC.w !DungeonProgressState
    SEC
    RTL

FadeInMap:
    JSR BrightenScreen
    BCC .done
    STZ.w !DungeonProgressState
.done
    SEC
    RTL

; Dim one step. Return carry clear once the screen is in forced blank.
DimScreen:
    LDA.b $13
    SEC
    SBC.b #!fade_step
    BMI .blank
    STA.b $13
    RTS
.blank
    JSL $80893D              ; EnableForceBlank
    CLC
    RTS

; Brighten one step. Return carry set at full brightness.
BrightenScreen:
    LDA.b $13
    CLC
    ADC.b #!fade_step
    CMP.b #$0F
    BCC .store
    LDA.b #$0F
.store
    STA.b $13
    RTS

; Forced blank, A8/X8/Y8. DMA0 is available. The map's characters and tilemap
; windows occupy VRAM $0000-$3FFF and $6000-$77FF; its OBJ characters remain.
LoadScreen:
    REP #$10
    LDA.b #$80
    STA.w $2115
    LDX.w #$1801
    STX.w $4300
    LDX.w #$0000
    STX.w $2116
    LDX.w #DungeonProgressCharacters&$FFFF
    STX.w $4302
    LDA.b #DungeonProgressCharacters>>16
    STA.w $4304
    LDX.w #$4000
    STX.w $4305
    LDA.b #$01
    STA.w $420B

    ; Both pages' BG2 tilemaps are consecutive.
    LDX.w #$6000
    STX.w $2116
    LDX.w #DungeonProgressTilemaps&$FFFF
    STX.w $4302
    LDA.b #DungeonProgressTilemaps>>16
    STA.w $4304
    LDX.w #$1000
    STX.w $4305
    LDA.b #$01
    STA.w $420B

    ; Restore the HUD characters that the Dark World map window displaced.
    LDX.w #$7000
    STX.w $2116
    LDX.w #!SavedHudGraphics&$FFFF
    STX.w $4302
    LDA.b #!SavedHudGraphics>>16
    STA.w $4304
    LDX.w #$1000
    STX.w $4305
    LDA.b #$01
    STA.w $420B

    LDX.w #$6800
    STX.w $2116
    REP #$20
    LDA.w #!TileBlank
    LDX.w #$0800
.clear_bg3
    STA.w $2118
    DEX
    BNE .clear_bg3

    ; BG3 uses the gameplay HUD's colors 0-31 and BG2 uses palettes 2 and 3.
    LDX.w #$003E
.hud_colors
    LDA.l $7EC300,X
    STA.l $7EC500,X
    DEX
    DEX
    BPL .hud_colors
    LDX.w #$003E
.page_colors
    LDA.l DungeonProgressPalettes,X
    STA.l $7EC540,X
    DEX
    DEX
    BPL .page_colors

    ; The first visible scanline is 1.
    LDA.w #$FFFF
    STA.b $E8
    STA.b $EA
    SEP #$30
    INC.b $15

    LDA.b #$16               ; BG2, BG3, and OBJ
    STA.b $1C
    JSL SelectDungeonProgressPage

; Draw each dungeon's seed-dependent cells. Uses scratch $00-$07.
DrawDungeons:
    PHB
    PHK
    PLB
    REP #$30
    LDY.w #$000A
.next_dungeon
    LDA.w DungeonProgressTable,Y
    BMI .done
    STA.b $00                ; key slot offset
    LDA.w DungeonProgressTable+2,Y
    STA.b $02                ; first key slot's VRAM address
    LDA.w DungeonProgressTable+4,Y
    STA.b $04                ; Big Key bit
    JSR DrawKeySlots
    LDA.w DungeonProgressTable+6,Y
    BEQ .locations
    JSR DrawBigKey
.locations
    TYA
    CLC
    ADC.w #$0008
    TAY
.next_location
    LDA.w DungeonProgressTable,Y
    BEQ .end_dungeon
    STA.w $2116
    LDX.w DungeonProgressTable+4,Y
    LDA.l $7E0000,X
    AND.w DungeonProgressTable+6,Y
    BNE .collected
    LDA.w DungeonProgressTable+8,Y
    BEQ .revealed
    AND.l $7EF368
    BNE .revealed
    LDA.w DungeonProgressTable
    BRA .store
.collected
    LDA.w DungeonProgressTable+2,Y
    ORA.w #!FadedPalette
    BRA .store
.revealed
    LDA.w DungeonProgressTable+2,Y
.store
    STA.w $2118
    TYA
    CLC
    ADC.w #$000A
    TAY
    BRA .next_location
.end_dungeon
    INY
    INY
    BRA .next_dungeon
.done
    SEP #$30
    PLB
    RTS

; A16/X16/Y16. Draw the 8 HUD key slots from $00 (key slot offset) at $02 (VRAM
; address). Preserves Y.
DrawKeySlots:
    PHY
    LDY.w #$0000
.next_slot
    LDA.w KeySlotOffsets,Y
    CLC
    ADC.b $02
    STA.w $2116
    TYA
    LSR A
    CLC
    ADC.b $00
    SEP #$30
    TAX
    JSL !GetKeySlotTile
    STA.w $2118
    REP #$10
    INY
    INY
    CPY.w #$0010
    BNE .next_slot
    PLY
    RTS

; VRAM word offsets of the key slots, in rows of 3.
KeySlotOffsets:
    dw $0000, $0001, $0002, $0020, $0021, $0022, $0040, $0041

; A16/X16/Y16 with the Big Key's VRAM address in A and its bit in $04. Draw it
; gold while held and gray otherwise.
DrawBigKey:
    PHA
    LDX.w #$0000
    LDA.l $7EF366
    AND.b $04
    BNE .held
    LDX.w #!FadedPalette
.held
    STX.b $06                ; palette bits
    PLA
    STA.w $2116
    CLC
    ADC.w #$0020
    TAX                      ; second row's VRAM address
    LDA.w DungeonProgressTable+2
    ORA.b $06
    STA.w $2118
    LDA.w DungeonProgressTable+4
    ORA.b $06
    STA.w $2118
    STX.w $2116
    LDA.w DungeonProgressTable+6
    ORA.b $06
    STA.w $2118
    LDA.w DungeonProgressTable+8
    ORA.b $06
    STA.w $2118
    RTS

assert pc() <= !free_space_bank_ae_end
