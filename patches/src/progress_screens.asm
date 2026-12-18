; Dungeon and overworld progress screens, which form an L/R cycle with the Mode 1
; overworld map: overworld progress, map, dungeon progress. They run within the
; map's control stage while !ProgressState is nonzero, and !ProgressScreen
; selects which is shown. Each screen has a page per world: a BG2 tilemap written
; by the patcher, and on the dungeon progress screen a BG3 tilemap for the HUD's
; key tiles. Moving to or from the map fades; moving between the progress screens
; and Y switching worlds take effect at once. X closes the map through its usual
; restore stages. Fading in from the map loads both screens, drawing each
; dungeon's Small Key slots, Big Key, and item location symbols, and each
; overworld area's item location symbols, from the current save state.
;
; On the dungeon progress screen, an OBJ cursor selects a dungeon of the viewed
; world, and A fades to that dungeon's map page, from which B fades back.
lorom
incsrc "symbols.inc"

!free_space_bank_ae_start = $AE8000
!free_space_bank_ae_end = $AEF4E0
!free_space_bank_b3_start = $B38000
!free_space_bank_b3_end = $B3E800

; !ProgressState values after the map's own zero.
!state_fade_out_map = 1
!state_fade_in_screen = 2
!state_screen = 3
!state_fade_out_screen = 4
!state_fade_in_map = 5
!state_fade_out_page = 6

; !ProgressScreen values.
!screen_dungeons = 1
!screen_overworld = 2
!screen_dungeon_map = 3

; Index of the cursor's dungeon in the viewed world's part of DungeonMapTable
; (vanilla free WRAM).
!SelectedDungeon = $7F5001

; The cursor's two characters, $05E and $05F, and its OBJ attributes: priority
; 3, palette 5. The map uses neither, and both exits reload them with the
; gameplay sprite graphics.
!CursorTile = $5E
!CursorAttributes = $3A
!CursorVRAM = $45E0
; CGRAM buffer address of OBJ palette 5.
!CursorPalette = $7EC6A0

; Brightness change per frame, for 8-frame fades.
!fade_step = 2

; Priority, BG3 palette 0, the HUD's transparent tile.
!TileBlank = $207F

; Added to a BG2 tilemap word in palette 2 to select palette 3, in which bright
; symbols appear faded and the gold Big Key gray.
!FadedPalette = $0400

; Dungeon progress BG2 tilemaps at $6000 and $6400 and BG3 tilemaps at $6800 and
; $6C00, and overworld progress BG2 tilemaps at $2000 and $2400, all 32x32.
!PageBG3SC = $68

org !free_space_bank_ae_start
ProgressCharacters:
assert ProgressCharacters == !ProgressCharacters
skip $4000

; Dungeon progress Light and Dark World pages, then overworld progress pages.
assert pc() <= !ProgressTilemaps
org !ProgressTilemaps
ProgressTilemaps:
assert ProgressTilemaps == !ProgressTilemaps
skip $2000

assert pc() <= !ProgressPalettes
org !ProgressPalettes
ProgressPalettes:
assert ProgressPalettes == !ProgressPalettes
skip $40

; Written by the patcher:
;   +0: dw the BG2 tilemap words of the gold Big Key's top-left, top-right,
;       bottom-left, and bottom-right characters
;   +8: per dungeon, until $FFFF:
;     dw byte offset of its HUD key slots in !DungeonKeySlots (8 * row)
;     dw BG3 VRAM word address of its first key slot; the slots follow in rows
;        of 3
;     dw its bit in the saved Big Key word ($7EF366)
;     dw BG2 VRAM word address of its Big Key's top-left, or 0 for none
;     its location records, until $0000
;   then the overworld areas' location records, until $0000.
; Each location record is:
;   dw BG2 VRAM word address
;   dw BG2 tilemap word while unrevealed: "?", or the revealed word for a
;      location that is always revealed
;   dw BG2 tilemap word once revealed, already in the faded palette for an empty
;      location
;   dw collected flag address in bank $7E
;   dw collected flag mask
;   dw bit in the saved Map word that reveals it, or 0 for none
assert pc() <= !ProgressTable
org !ProgressTable
ProgressTable:
assert ProgressTable == !ProgressTable
skip $FC0

assert pc() <= !SelectProgressPage
org !SelectProgressPage
SelectProgressPage:
assert SelectProgressPage == !SelectProgressPage
    LDX.w !ProgressScreen
    LDA.w !ViewedArea
    AND.b #$40
    LSR
    LSR
    LSR
    LSR
    PHA
    ORA.l .bg2sc-1,X
    STA.w $2108
    PLA
    ORA.b #!PageBG3SC
    STA.w $2109
    LDA.l .layers-1,X
    STA.b $1C
    STA.w $212C
    RTL

; By !ProgressScreen: the Light World page's BG2SC, and the main screen layers,
; without BG3 on the overworld progress screen and dungeon map page.
.bg2sc
    db $60, $20, $28
.layers
    db $16, $12, $12

assert pc() <= !RunProgressScreens
org !RunProgressScreens
RunProgressScreens:
assert RunProgressScreens == !RunProgressScreens
    JSR DrawCursor
    LDA.w !ProgressState
    ASL
    TAX
    JMP (.states-2,X)

.states
    dw FadeOutMap
    dw FadeInScreen
    dw ControlScreen
    dw FadeOutScreen
    dw FadeInMap
    dw FadeOutPage

FadeOutMap:
    JSR DimScreen
    BCS .done
    JSR LoadScreen
    STZ.b $13
    INC.w !ProgressState
    CLC
.done
    RTL

FadeInScreen:
    JSR BrightenScreen
    BCC .done
    INC.w !ProgressState
.done
    CLC
    RTL

; L and R move to the previous and next screen of the cycle, where the map is 0
; and 3, the dungeon progress screen 1, and the overworld progress screen 2. On
; the dungeon map page, only B and X act.
ControlScreen:
    LDA.b $F6
    BIT.b #$40               ; X
    BEQ .not_closed
    STZ.w !ProgressState
    JSL !CloseMap
    CLC
    RTL
.not_closed
    LDX.w !ProgressScreen
    CPX.b #!screen_dungeon_map
    BNE .progress
    LDA.b $F4
    BPL .done                ; B
    BRA .page
.progress
    CPX.b #!screen_dungeons
    BNE .cycle
    BIT.b #$80               ; A
    BNE .page
    LDA.b $F4
    AND.b #$0F               ; D-pad
    BEQ .cycle_input
    JSR MoveCursor
.cycle_input
    LDA.b $F6
.cycle
    AND.b #$30               ; L or R
    BEQ .switch
    LDY.b #$24               ; Vanilla zoom SFX3, as for Y.
    STY.w $012F
    LDX.w !ProgressScreen
    BIT.b #$10               ; R
    BEQ .previous
    INX
    BRA .move
.previous
    DEX
.move
    BEQ .map
    CPX.b #$03
    BEQ .map
    STX.w !ProgressScreen
    LDA.b #$15
    STA.b $17
    CLC
    RTL
.map
    INC.w !ProgressState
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
    LDA.b #$00
    STA.l !SelectedDungeon
    LDA.b #$15
    STA.b $17
.done
    CLC
    RTL
.page
    LDA.b #$24               ; Vanilla zoom SFX3, as for L and R.
    STA.w $012F
    LDA.b #!state_fade_out_page
    STA.w !ProgressState
    CLC
    RTL

; Switch between the dungeon progress screen and the selected dungeon's map
; page, keeping the cursor on that dungeon.
FadeOutPage:
    JSR DimScreen
    BCC .switch
    CLC
    RTL
.switch
    LDA.w !ProgressScreen
    EOR.b #!screen_dungeons^!screen_dungeon_map
    STA.w !ProgressScreen
    CMP.b #!screen_dungeon_map
    BNE .select
    JSR LoadDungeonMapPage
.select
    JSL SelectProgressPage
    STZ.b $13
    LDA.b #!state_fade_in_screen
    STA.w !ProgressState
    CLC
    RTL

; A8/X8/Y8. Return X at the cursor's entry in DungeonMapTable, and $00 at the
; viewed world's part.
GetCursorEntry:
    LDA.w !ViewedArea
    AND.b #$40
    STA.b $00
    LDA.l !SelectedDungeon
    ASL
    ASL
    ORA.b $00
    TAX
    RTS

; A8/X8/Y8 with the newly pressed D-pad directions in A. Move the cursor over
; the boxes' rows of two, and play the pause menu's cursor sound.
MoveCursor:
    STA.b $01
    JSR GetCursorEntry
    LDX.b $00
    LDA.l !SelectedDungeon
    LSR.b $01                ; Right
    BCC .left
    BIT.b #$01
    BNE .done
    INC
    BRA .check
.left
    LSR.b $01
    BCC .down
    BIT.b #$01
    BEQ .done
    DEC
    BRA .move
.down
    LSR.b $01
    BCC .up
    INC
    INC
    BRA .check
.up
    SEC
    SBC.b #$02
    BMI .done
    BRA .move
.check
    CMP.l DungeonMapTable+$20,X
    BCS .done
.move
    STA.l !SelectedDungeon
    LDA.b #$20               ; Vanilla menu cursor SFX3
    STA.w $012F
.done
    RTS

; A8/X8/Y8. Draw the cursor in OAM slots 0 and 1 while the dungeon progress
; screen is shown or fading.
DrawCursor:
    LDA.w !ProgressScreen
    CMP.b #!screen_dungeons
    BNE .done
    LDA.w !ProgressState
    CMP.b #!state_fade_out_map
    BEQ .done
    CMP.b #!state_fade_in_map
    BEQ .done
    JSR GetCursorEntry
    LDA.l DungeonMapTable,X
    STA.w $0800
    CLC
    ADC.b #$08
    STA.w $0804
    LDA.l DungeonMapTable+1,X
    STA.w $0801
    STA.w $0805
    LDA.b #!CursorTile
    STA.w $0802
    INC
    STA.w $0806
    LDA.b #!CursorAttributes
    STA.w $0803
    STA.w $0807
    STZ.w $0A20
    STZ.w $0A21
.done
    RTS

; Forced blank, A8/X8/Y8. DMA0 copies the selected dungeon's map page to the
; viewed world's tilemap for !screen_dungeon_map.
LoadDungeonMapPage:
    JSR GetCursorEntry
    REP #$20
    LDA.l DungeonMapTable+2,X
    STA.w $4302
    LDA.b $00
    AND.w #$00FF
    ASL
    ASL
    ASL
    ASL
    ORA.w #$2800
    STA.w $2116
    LDA.w #$1801
    STA.w $4300
    LDA.w #$0800
    STA.w $4305
    SEP #$20
    LDA.b #$80
    STA.w $2115
    LDA.b #DungeonMapPages>>16
    STA.w $4304
    LDA.b #$01
    STA.w $420B
    RTS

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
    INC.w !ProgressState
    SEC
    RTL

FadeInMap:
    JSR BrightenScreen
    BCC .done
    STZ.w !ProgressState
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
; Load both progress screens, then select the shown one's page.
LoadScreen:
    ; The dungeon progress screen's key slots use the HUD characters.
    JSL !UploadUiCharacters

    REP #$10
    LDA.b #$80
    STA.w $2115
    LDX.w #$1801
    STX.w $4300
    LDX.w #$0000
    STX.w $2116
    LDX.w #ProgressCharacters&$FFFF
    STX.w $4302
    LDA.b #ProgressCharacters>>16
    STA.w $4304
    LDX.w #$4000
    STX.w $4305
    LDA.b #$01
    STA.w $420B

    ; Each screen's two BG2 tilemaps are consecutive.
    LDX.w #$6000
    STX.w $2116
    LDX.w #ProgressTilemaps&$FFFF
    STX.w $4302
    LDA.b #ProgressTilemaps>>16
    STA.w $4304
    LDX.w #$1000
    STX.w $4305
    LDA.b #$01
    STA.w $420B
    LDX.w #$2000
    STX.w $2116
    LDX.w #(ProgressTilemaps+$1000)&$FFFF
    STX.w $4302
    LDX.w #$1000
    STX.w $4305
    LDA.b #$01
    STA.w $420B

    LDX.w #!CursorVRAM
    STX.w $2116
    LDX.w #ProgressCursor&$FFFF
    STX.w $4302
    LDA.b #ProgressCursor>>16
    STA.w $4304
    LDX.w #$0040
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
    LDA.l ProgressPalettes,X
    STA.l $7EC540,X
    DEX
    DEX
    BPL .page_colors
    LDX.w #$001E
.cursor_colors
    LDA.l ProgressCursor+$40,X
    STA.l !CursorPalette,X
    DEX
    DEX
    BPL .cursor_colors

    ; The first visible scanline is 1.
    LDA.w #$FFFF
    STA.b $E8
    STA.b $EA
    SEP #$30
    INC.b $15
    LDA.b #$00
    STA.l !SelectedDungeon
    JSL SelectProgressPage

; Draw each dungeon's and overworld area's seed-dependent cells. Uses scratch
; $00-$07.
DrawProgress:
    PHB
    PHK
    PLB
    REP #$30
    LDY.w #$0008
.next_dungeon
    LDA.w ProgressTable,Y
    BMI .overworld
    STA.b $00                ; key slot offset
    LDA.w ProgressTable+2,Y
    STA.b $02                ; first key slot's VRAM address
    LDA.w ProgressTable+4,Y
    STA.b $04                ; Big Key bit
    JSR DrawKeySlots
    LDA.w ProgressTable+6,Y
    BEQ .locations
    JSR DrawBigKey
.locations
    TYA
    CLC
    ADC.w #$0008
    TAY
    JSR DrawLocations
    BRA .next_dungeon
.overworld
    INY
    INY
    JSR DrawLocations
    SEP #$30
    PLB
    RTS

; A16/X16/Y16 with Y at a list of location records. Draw each location's "?",
; its symbol once revealed, or its faded symbol once collected, and return Y
; past the list.
DrawLocations:
.next
    LDA.w ProgressTable,Y
    BEQ .done
    STA.w $2116
    LDX.w ProgressTable+6,Y
    LDA.l $7E0000,X
    AND.w ProgressTable+8,Y
    BNE .collected
    LDA.w ProgressTable+10,Y
    AND.l $7EF368
    BNE .revealed
    LDA.w ProgressTable+2,Y
    BRA .store
.collected
    LDA.w ProgressTable+4,Y
    ORA.w #!FadedPalette
    BRA .store
.revealed
    LDA.w ProgressTable+4,Y
.store
    STA.w $2118
    TYA
    CLC
    ADC.w #$000C
    TAY
    BRA .next
.done
    INY
    INY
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
    LDA.w ProgressTable
    ORA.b $06
    STA.w $2118
    LDA.w ProgressTable+2
    ORA.b $06
    STA.w $2118
    STX.w $2116
    LDA.w ProgressTable+4
    ORA.b $06
    STA.w $2118
    LDA.w ProgressTable+6
    ORA.b $06
    STA.w $2118
    RTS

assert pc() <= !ProgressCursor
org !ProgressCursor
ProgressCursor:
assert ProgressCursor == !ProgressCursor
skip $60

assert pc() <= !DungeonMapTable
org !DungeonMapTable
DungeonMapTable:
assert DungeonMapTable == !DungeonMapTable
skip $80

assert pc() <= !free_space_bank_ae_end

org !free_space_bank_b3_start
DungeonMapPages:
assert DungeonMapPages == !DungeonMapPages
skip 13*$800
assert pc() <= !free_space_bank_b3_end
