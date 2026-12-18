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
; world, and A fades to that dungeon's map page, from which B fades back. X in a
; dungeon opens the cycle on its map page. A map page shows the dungeon's name
; and a box per floor, in which Up and Down move the highlight between floors,
; and the shown floor's rooms, bright in each quadrant Link has visited and dim
; elsewhere. Link's head marks his floor on his current dungeon's page.
lorom
incsrc "symbols.inc"

!free_space_bank_ae_start = $AE8000
!free_space_bank_ae_end = $AEF980
!free_space_bank_b3_start = $B38000
!free_space_bank_b3_end = $B3E800
!free_space_bank_b4_start = $B48000
!free_space_bank_b4_end = $B4F040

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

; Vanilla free WRAM: the index of the cursor's dungeon among the viewed world's
; dungeons; the floor shown on a map page, as an index into its dungeon's floor
; list from the bottom; and Link's current dungeon, as the offset of its entry in
; DungeonMapTable or $FF outside dungeons, and his floor in its list.
!SelectedDungeon = $7F5001
!ShownFloor = $7F5002
!LinkDungeon = $7F5003
!LinkFloor = $7F5004

; DungeonMapTable layout (written by the patcher):
;   per world, at $80 * world, an entry of !entry_size bytes per dungeon:
;     +0: db the cursor's X and Y
;     +2: dw address of its map page's tilemap in the bank of DungeonMapPages
;     +4: dw address of its first floor record in the bank of DungeonMapFloors
;     +6: db number of floors
;     +7: db the floor on which the map opens when Link is elsewhere
;   +!world_counts: db the number of dungeons in each world
;   +!dungeon_rows: per vanilla dungeon row ($040C / 2):
;     db the offset of its dungeon's entry
;     db the index of its floor 1F ($A4 = 0) in that dungeon's floor list
; Each floor record is !floor_record_size bytes:
;   +0: vanilla stripes that draw the floor's box plain
;   +!highlight_stripes: vanilla stripes that draw it highlighted
;   +!box_y: db the box's top edge
;   +!room_area: dw VRAM address of the room area's top-left tile
;   +!floor_rooms: per cell of the 5x5 grid, row by row, db its room, whose
;     saved quadrants select brightness
;   +!floor_drawings: per cell, db its drawing in DungeonMapRooms
;   +!floor_locations: dw address of the floor's location records in
;     DungeonMapLocations, as in ProgressTable, ending with a zero word
; Each drawing in DungeonMapRooms is a cell's 4x4 BG2 tilemap words, row by row,
; in the bright palette 4. Palette 5 holds the dim colors.
!entry_size = 16
!world_counts = $100
!dungeon_rows = $102
!floor_record_size = 128
!highlight_stripes = 24
!box_y = 48
!room_area = 49
!floor_rooms = 51
!floor_drawings = 76
!floor_locations = 101
!drawing_size = 32
; Added to a drawing's tilemap word to select palette 5.
!DimPalette = $0400
; The room area is 20x20 tiles.
!room_area_tiles = 20

; The room characters at BG2 character $300, and their palettes.
!RoomCharactersVRAM = $3000
; Both worlds' dungeon map pages share one BG2 tilemap. The BG1 tilemap above it
; holds the item symbols over the blank character, the last room character,
; which is transparent. The symbols use the room area's 20 rows from row 1.
!DungeonMapTilemap = $2800
!SymbolTilemap = $2C00
!BlankSymbol = $03FF
!SymbolRows = !SymbolTilemap+$20
; The map's camera (BG1 scroll), saved while the progress screens use BG1.
!SavedCamera = $7F5005

; Link's head: OBJ character $000 from his gameplay graphics, 16x16, left of his
; floor's box, as on the vanilla dungeon map.
!LinkHeadX = 16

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
    CPX.b #!screen_dungeon_map
    BNE .world
    LDA.b #$00               ; Both worlds share the dungeon map page.
.world
    PHA
    ORA.l .bg2sc-1,X
    STA.w $2108
    PLA
    ORA.b #!PageBG3SC
    STA.w $2109
    LDA.b #!SymbolTilemap>>8
    STA.w $2107
    LDA.l .layers-1,X
    STA.b $1C
    STA.w $212C
    RTL

; By !ProgressScreen: the Light World page's BG2SC, and the main screen layers,
; without BG3 on the overworld progress screen and dungeon map page, and with
; the symbols' BG1 on the dungeon map page.
.bg2sc
    db $60, $20, !DungeonMapTilemap>>8
.layers
    db $16, $12, $13

; Opening the map in a dungeon starts the screens' fade from the map, which the
; map skips showing, to the dungeon's map page.
assert pc() <= !InitProgressScreens
org !InitProgressScreens
InitProgressScreens:
assert InitProgressScreens == !InitProgressScreens
    STZ.w !ProgressState
    LDA.b #$FF
    STA.l !LinkDungeon
    LDA.b $1B
    BEQ .done
    LDA.w $040C
    BMI .done                ; Not a dungeon
    TAX
    LDA.l DungeonMapTable+!dungeon_rows,X
    STA.l !LinkDungeon
    LDA.l DungeonMapTable+!dungeon_rows+1,X
    CLC
    ADC.b $A4
    STA.l !LinkFloor
    ; View the dungeon's world.
    LDA.w !ViewedArea
    AND.b #$BF
    STA.b $00
    LDA.l !LinkDungeon
    AND.b #$80
    LSR
    ORA.b $00
    STA.w !ViewedArea
    LDA.b #!screen_dungeon_map
    STA.w !ProgressScreen
    LDA.b #!state_fade_out_map
    STA.w !ProgressState
.done
    RTL

assert pc() <= !RunProgressScreens
org !RunProgressScreens
RunProgressScreens:
assert RunProgressScreens == !RunProgressScreens
    JSR DrawObjects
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
    LDA.w !ProgressScreen
    CMP.b #!screen_dungeon_map
    BNE .loaded
    JSR LoadDungeonMapPage
.loaded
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
; the dungeon map page, only B, X, Up, and Down act.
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
    BMI .page                ; B
    AND.b #$0C               ; Up or Down
    BEQ .done
    JSR SwitchFloor
    BRA .done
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
    JSR ResetCursor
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
    ASL
    STA.b $00
    LDA.l !SelectedDungeon
    ASL
    ASL
    ASL
    ASL
    ORA.b $00
    TAX
    RTS

; A8/X8/Y8. Put the cursor on Link's current dungeon if it is in the viewed
; world, and otherwise on the world's first dungeon.
ResetCursor:
    LDA.w !ViewedArea
    ASL
    EOR.l !LinkDungeon
    AND.b #$80
    BNE .first               ; Another world
    LDA.l !LinkDungeon
    CMP.b #$FF
    BEQ .first               ; Not in a dungeon
    LSR
    LSR
    LSR
    LSR
    AND.b #$07
    BRA .store
.first
    LDA.b #$00
.store
    STA.l !SelectedDungeon
    RTS

; A8/X8/Y8 with the newly pressed D-pad directions in A. Move the cursor over
; the boxes' rows of two, and play the pause menu's cursor sound.
MoveCursor:
    STA.b $01
    JSR GetCursorEntry
    LDA.b $00
    ASL
    ROL
    TAX                      ; The viewed world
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
    CMP.l DungeonMapTable+!world_counts,X
    BCS .done
.move
    STA.l !SelectedDungeon
    LDA.b #$20               ; Vanilla menu cursor SFX3
    STA.w $012F
.done
    RTS

; A8/X8/Y8. While the dungeon progress screen is shown or fading, draw the
; cursor in OAM slots 0 and 1. While Link's current dungeon's map page is, draw
; his head in slot 0 beside his floor's box.
DrawObjects:
    LDA.w !ProgressState
    CMP.b #!state_fade_out_map
    BEQ .done
    CMP.b #!state_fade_in_map
    BEQ .done
    LDA.w !ProgressScreen
    CMP.b #!screen_dungeons
    BEQ .cursor
    CMP.b #!screen_dungeon_map
    BNE .done
    JSR GetCursorEntry
    TXA
    CMP.l !LinkDungeon
    BNE .done
    LDA.l !LinkFloor
    JSR GetFloorRecord
    LDY.b #!box_y
    LDA.b [$00],Y
    DEC                      ; OBJ appear a line below their Y.
    STA.w $0801
    LDA.b #!LinkHeadX
    STA.w $0800
    STZ.w $0802
    ; Priority 3 and palette 7, or palette 0 as the vanilla map uses while
    ; $0ABD is set.
    LDA.b #$3E
    LDY.w $0ABD
    BEQ .attributes
    LDA.b #$30
.attributes
    STA.w $0803
    LDA.b #$02               ; 16x16
    STA.w $0A20
.done
    RTS
.cursor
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
    RTS

; A8/X8/Y8 with Up ($08) or Down ($04) newly pressed in A. Show the floor above
; or below, if any, by moving the highlight to its box, and play the pause menu's
; cursor sound. Uses $00-$08.
SwitchFloor:
    PHA
    JSR GetCursorEntry
    PLA
    AND.b #$08
    BEQ .down
    LDA.l !ShownFloor
    INC
    CMP.l DungeonMapTable+6,X
    BCS .done
    BRA .switch
.down
    LDA.l !ShownFloor
    DEC
    BMI .done
.switch
    PHA
    STZ.b $08
    LDA.l !ShownFloor
    LDY.b #$00
    JSR AddFloorStripes
    PLA
    JSR HighlightFloor
    LDA.b #$20               ; Vanilla menu cursor SFX3
    STA.w $012F
.done
    RTS

; A8/X8/Y8 with X at the cursor's entry, A a floor of its dungeon, and $08 the
; length of the stripes already queued at $1002. Show that floor, queueing the
; stripes that highlight its box and draw its rooms for the NMI. Uses $00-$0F.
HighlightFloor:
    STA.l !ShownFloor
    LDY.b #!highlight_stripes
    JSR AddFloorStripes
    LDA.l !ShownFloor
    JSR AddRoomStripes
    LDA.l !ShownFloor
    JSR AddSymbolStripes
    LDA.b #$01               ; Stripes at $1002
    STA.b $14
    RTS

; A8/X8/Y8 with X at the cursor's entry, A a floor of its dungeon, and $08 the
; length of the stripes already queued at $1002. Append a stripe per tile row of
; the floor's room area, each cell's quadrants bright if visited and otherwise
; dim, leaving their 16-bit length in $08. Preserves X. Uses $00-$0F:
;   $00-$02: the floor record
;   $04: VRAM address of the tile row
;   $06: tile row
;   $08: the row's last cell, exclusive
;   $0A: cell
;   $0C, $0E: palette bits of the cell's right and left quadrants in this row
AddRoomStripes:
    PHX
    JSR GetFloorRecord
    REP #$30
    LDA.b $08
    AND.w #$00FF
    TAY                      ; Stripe buffer index
    PHY
    LDY.w #!room_area
    LDA.b [$00],Y
    STA.b $04
    PLY
    STZ.b $06
.row
    LDA.b $04
    XBA                      ; Big-endian VRAM address
    STA.w $1002,Y
    LDA.w #(2*!room_area_tiles-1)<<8
    STA.w $1004,Y
    INY
    INY
    INY
    INY
    LDA.b $06
    LSR
    LSR
    STA.b $0A
    ASL
    ASL
    CLC
    ADC.b $0A                ; 5 cells per row
    STA.b $0A
    CLC
    ADC.w #5
    STA.b $08
.cell
    PHY
    LDA.b $06
    AND.w #$0003
    ASL
    ASL
    ASL                      ; 4 words per tile row
    STA.b $0C
    LDA.b $0A
    CLC
    ADC.w #!floor_drawings
    TAY
    LDA.b [$00],Y
    AND.w #$00FF
    ASL
    ASL
    ASL
    ASL
    ASL                      ; !drawing_size
    CLC
    ADC.b $0C
    PHA                      ; The tile row's words in DungeonMapRooms
    LDA.b $0A
    CLC
    ADC.w #!floor_rooms
    TAY
    LDA.b [$00],Y
    AND.w #$00FF
    ASL
    TAX
    ; Visited quadrants are bits 3-0 (NW, NE, SW, SE) of the room's saved
    ; data. Align the row's left and right quadrants to bits 3 and 2.
    LDA.l $7EF000,X
    STA.b $0C
    LDA.b $06
    AND.w #$0002
    BEQ .top
    ASL.b $0C
    ASL.b $0C
.top
    LDA.b $0C
    EOR.w #$FFFF             ; Unvisited
    STA.b $0C
    AND.w #$0008
    XBA
    LSR                      ; !DimPalette
    STA.b $0E
    LDA.b $0C
    AND.w #$0004
    XBA                      ; !DimPalette
    STA.b $0C
    PLX
    PLY
    LDA.l DungeonMapRooms,X
    ORA.b $0E
    STA.w $1002,Y
    LDA.l DungeonMapRooms+2,X
    ORA.b $0E
    STA.w $1004,Y
    LDA.l DungeonMapRooms+4,X
    ORA.b $0C
    STA.w $1006,Y
    LDA.l DungeonMapRooms+6,X
    ORA.b $0C
    STA.w $1008,Y
    TYA
    CLC
    ADC.w #$0008
    TAY
    INC.b $0A
    LDA.b $0A
    CMP.b $08
    BCS .next_row
    JMP .cell
.next_row
    LDA.b $04
    CLC
    ADC.w #$0020
    STA.b $04
    INC.b $06
    LDA.b $06
    CMP.w #!room_area_tiles
    BCS .end
    JMP .row
.end
    STY.b $08
    SEP #$30
    PLX
    RTS

; A8/X8/Y8 with X at the cursor's entry, A a floor of its dungeon, and $08 the
; 16-bit length of the stripes already queued at $1002. Append a stripe that
; clears the symbol rows and one per location of the floor, and end the stripes.
; Uses $00-$08.
AddSymbolStripes:
    JSR GetFloorRecord
    PHB
    LDA.b #DungeonMapLocations>>16
    PHA
    PLB
    REP #$30
    LDY.w #!floor_locations
    LDA.b [$00],Y
    TAY
    LDX.b $08
    LDA.w #!SymbolRows
    XBA                      ; Big-endian VRAM address
    STA.w $1002,X
    LDA.w #$FE44             ; Repeat one word over 20 rows of 32 tiles
    STA.w $1004,X
    LDA.w #!BlankSymbol
    STA.w $1006,X
.next
    TXA
    CLC
    ADC.w #$0006
    TAX
    LDA.w $0000,Y
    BEQ .end
    XBA
    STA.w $1002,X
    LDA.w #$0100             ; One word
    STA.w $1004,X
    PHX
    JSR GetLocationWord
    PLX
    STA.w $1006,X
    TYA
    CLC
    ADC.w #$000C
    TAY
    BRA .next
.end
    SEP #$20
    LDA.b #$FF               ; End of the stripes
    STA.w $1002,X
    SEP #$30
    PLB
    RTS

; A8/X8/Y8 with X at the cursor's entry, A a floor of its dungeon, and Y the
; offset of its plain or highlighted stripes in its floor record. Append those
; stripes to the stripe buffer at $1002 + $08, advancing $08. Preserves X. Uses
; $00-$03.
AddFloorStripes:
    PHX
    PHY
    JSR GetFloorRecord
    PLY
    LDX.b $08
    LDA.b #!highlight_stripes
    STA.b $03
.copy
    LDA.b [$00],Y
    STA.w $1002,X
    INY
    INX
    DEC.b $03
    BNE .copy
    STX.b $08
    PLX
    RTS

; A8/X8/Y8 with X at the cursor's entry and A a floor of its dungeon. Return the
; long address of the floor's record in $00-$02. Preserves X.
GetFloorRecord:
    REP #$20
    AND.w #$00FF
    XBA
    LSR                      ; !floor_record_size per floor
    CLC
    ADC.l DungeonMapTable+4,X
    STA.b $00
    SEP #$20
    LDA.b #DungeonMapFloors>>16
    STA.b $02
    RTS

; Forced blank, A8/X8/Y8. DMA0 copies the selected dungeon's map page to the
; viewed world's tilemap for !screen_dungeon_map. Show Link's floor on his
; current dungeon's page, and otherwise the dungeon's opening floor.
LoadDungeonMapPage:
    JSR GetCursorEntry
    REP #$20
    LDA.l DungeonMapTable+2,X
    STA.w $4302
    LDA.w #!DungeonMapTilemap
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

    TXA
    CMP.l !LinkDungeon
    BNE .opening
    LDA.l !LinkFloor
    BRA .show
.opening
    LDA.l DungeonMapTable+7,X
.show
    STZ.b $08
    JMP HighlightFloor

FadeOutScreen:
    JSR DimScreen
    BCC .reload
    CLC
    RTL
.reload
    REP #$20
    STZ.b $E8
    STZ.b $EA
    LDA.l !SavedCamera
    STA.b $E0
    LDA.l !SavedCamera+2
    STA.b $E6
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

    LDX.w #!RoomCharactersVRAM
    STX.w $2116
    LDX.w #DungeonMapRoomGraphics&$FFFF
    STX.w $4302
    LDA.b #DungeonMapRoomGraphics>>16
    STA.w $4304
    LDX.w #$2000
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
    LDX.w #!SymbolTilemap
    STX.w $2116
    LDA.w #!BlankSymbol
    LDX.w #$0400
.clear_symbols
    STA.w $2118
    DEX
    BNE .clear_symbols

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
    ; The dungeon map rooms use palettes 4 and 5.
    LDX.w #$003E
.room_colors
    LDA.l DungeonMapRoomGraphics+$2000,X
    STA.l $7EC580,X
    DEX
    DEX
    BPL .room_colors

    ; The first visible scanline is 1. BG1 scrolls the map's camera.
    LDA.b $E0
    STA.l !SavedCamera
    LDA.b $E6
    STA.l !SavedCamera+2
    STZ.b $E0
    LDA.w #$FFFF
    STA.b $E6
    STA.b $E8
    STA.b $EA
    SEP #$30
    INC.b $15
    JSR ResetCursor
    JSL SelectProgressPage

; Draw each dungeon's and overworld area's seed-dependent cells. Uses scratch
; $00-$07.
DrawProgress:
    PHB
    PHK
    PLB
    REP #$30
    LDY.w #ProgressTable+8
.next_dungeon
    LDA.w $0000,Y
    BMI .overworld
    STA.b $00                ; key slot offset
    LDA.w $0002,Y
    STA.b $02                ; first key slot's VRAM address
    LDA.w $0004,Y
    STA.b $04                ; Big Key bit
    JSR DrawKeySlots
    LDA.w $0006,Y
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

; A16/X16/Y16 with Y at a list of location records in the data bank. Draw each
; location, and return Y past the list.
DrawLocations:
.next
    LDA.w $0000,Y
    BEQ .done
    STA.w $2116
    JSR GetLocationWord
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

; A16/X16/Y16 with Y at a location record in the data bank. Return in A its
; tilemap word: its "?", its symbol once revealed, or its faded symbol once
; collected. Uses X.
GetLocationWord:
    LDX.w $0006,Y
    LDA.l $7E0000,X
    AND.w $0008,Y
    BNE .collected
    LDA.w $000A,Y
    AND.l $7EF368
    BNE .revealed
    LDA.w $0002,Y
    RTS
.collected
    LDA.w $0004,Y
    ORA.w #!FadedPalette
    RTS
.revealed
    LDA.w $0004,Y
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
skip !dungeon_rows+28

assert pc() <= !free_space_bank_ae_end

org !free_space_bank_b3_start
DungeonMapPages:
assert DungeonMapPages == !DungeonMapPages
skip 13*$800
assert pc() <= !free_space_bank_b3_end

; The floor records, the rooms' drawings, the room characters followed by
; palettes 4 and 5, and the floors' location records.
org !free_space_bank_b4_start
DungeonMapFloors:
assert DungeonMapFloors == !DungeonMapFloors
skip 64*!floor_record_size

assert pc() <= !DungeonMapRooms
org !DungeonMapRooms
DungeonMapRooms:
assert DungeonMapRooms == !DungeonMapRooms
skip 256*!drawing_size

assert pc() <= !DungeonMapRoomGraphics
org !DungeonMapRoomGraphics
DungeonMapRoomGraphics:
assert DungeonMapRoomGraphics == !DungeonMapRoomGraphics
skip $2040

assert pc() <= !DungeonMapLocations
org !DungeonMapLocations
DungeonMapLocations:
assert DungeonMapLocations == !DungeonMapLocations
skip $1000
assert pc() <= !free_space_bank_b4_end
