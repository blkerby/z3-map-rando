; Dungeon progress screen, opened with R from the Mode 1 overworld map. It runs
; within the map's control stage while !DungeonProgressState is nonzero. Each
; world has its own page: a BG2 tilemap written by the patcher, and a BG3
; tilemap for the HUD's key tiles. L returns to the map, Y switches pages at once,
; and X closes the map through its usual restore stages.
lorom
incsrc "symbols.inc"

!free_space_bank_ae_start = $AE8000
!free_space_bank_ae_end = $AED400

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
skip $20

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

    ; BG3 uses the gameplay HUD's colors 0-31 and BG2 uses palette 2.
    LDX.w #$003E
.hud_colors
    LDA.l $7EC300,X
    STA.l $7EC500,X
    DEX
    DEX
    BPL .hud_colors
    LDX.w #$001E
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
    RTS

assert pc() <= !free_space_bank_ae_end
