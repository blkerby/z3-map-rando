; Dungeon and overworld progress screens, which form an L/R cycle with the Mode 1
; overworld map: map, overworld progress, dungeon progress. They run within the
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
; world, and A switches to that dungeon's map page, from which B switches back.
; Both take effect at once, since the map pages share the progress screens' VRAM
; layout.
;
; All screens take input while they fade in. During a fade out, L and R act as from the
; screen it leads to, and turn it back if they lead to the shown one, and other presses
; wait for the next screen. Only the fade to gameplay takes no input.
;
; X in a dungeon opens the cycle on its map page. A map page shows the dungeon's name
; and a box per floor, in which Up and Down move the highlight between floors,
; and the shown floor's rooms: bright in each quadrant Link has visited, and
; elsewhere dim with the dungeon's Map and hidden without it. Link's head marks his floor on his current dungeon's page, and on
; his floor a pulsing bracket marks his position in his room, and on his other
; floors red corners mark his room's cell. Below
; them, a key legend on BG3 shows each HUD key slot's tile beside its door's
; name.
;
; Button hints on the map, the progress screens, and the map pages show the buttons
; that switch between them. The L/R cycle's wraparound has no hint.
lorom
incsrc "symbols.inc"

!free_space_bank_ac_start = $AC8000
!free_space_bank_ac_end = $ACD600
!free_space_bank_ae_start = $AEBC00
!free_space_bank_ae_end = $AEFD80
!free_space_bank_b3_start = $B38000
!free_space_bank_b3_end = $B3E800
!free_space_bank_b4_start = $B48000
!free_space_bank_b4_end = $B4F300
!free_space_bank_b5_start = $B58000
!free_space_bank_b5_end = $B5E000

; !ProgressState values after the map's own zero.
!state_fade_out_map = 1
!state_screen = 2
!state_fade_out_screen = 3
!state_open_page = 4
!state_fade_out_close = 5
!state_open_legend = 6

; !ProgressScreen values.
!screen_overworld = 1
!screen_dungeons = 2
!screen_dungeon_map = 3

; Vanilla free WRAM: the index of the cursor's dungeon among the viewed world's
; dungeons; the floor shown on a map page, as an index into its dungeon's floor
; list from the bottom; and Link's current dungeon, as the offset of its entry in
; DungeonMapTable or $FF outside dungeons, and his floor in its list.
!SelectedDungeon = $7F5001
!ShownFloor = $7F5002
!LinkDungeon = $7F5003
!LinkFloor = $7F5004
; The screen X and Y of Link's position marker's center, or X = 0 for none when
; his room is not on his floor's grid.
!LinkMarkerX = $7F5005
!LinkMarkerY = $7F5006

; DungeonMapTable layout (written by the patcher):
;   per world, at $80 * world, an entry of !entry_size bytes per dungeon:
;     +0: db the cursor's X and Y
;     +2: dw address of its map page's tilemap in the bank of DungeonMapPages
;     +4: dw address of its first floor record in the bank of DungeonMapFloors
;     +6: db number of floors
;     +7: db the floor on which the map opens when Link is elsewhere
;     +8: dw address of its key legend in the bank of DungeonMapLegends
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
;   +!floor_symbols: dw address of the floor's symbol records in
;     DungeonMapSymbols, ending with a $FFFF word
;   +!floor_map_bit: dw the dungeon's bit in its Map word $7EF368 and Compass
;     word $7EF364
; Each drawing in DungeonMapRooms is a cell's 4x4 BG2 tilemap words, row by row,
; in the bright palette 4. Palette 5 holds the dim colors, and palette 6 hides
; the rooms, leaving the cell and its grid lines.
; Each symbol record is !symbol_size bytes:
;   +0: db the symbol's screen X and Y
;   +2: db its OBJ characters in name table 2 while unrevealed, revealed by
;     the Compass, and collected ($FF omits the symbol in that state)
;   +5: db its quadrant's visited bit in its room's saved data, plus
;     !item_symbol for an item location rather than a lock or staircase arrow
;   +6: dw $F000 plus its room times 2, the address of that data
;   +8: dw the address and +10: dw the mask of its collected flag
!entry_size = 16
!world_counts = $100
!dungeon_rows = $102
!floor_record_size = 128
!highlight_stripes = 24
!box_y = 48
!room_area = 49
!floor_rooms = 51
!floor_drawings = 76
!floor_symbols = 101
!floor_map_bit = 103
!symbol_size = 12
!item_symbol = $80
!drawing_size = 32
; Each key legend in DungeonMapLegends is:
;   +0: db the dungeon's byte offset in !DungeonKeySlots (8 * row)
;   +!legend_icons: per key slot, db the byte offset of its icon in the
;     legend's tilemap rows, or $FF for none
;   +!legend_characters_size: dw the byte size of its characters
;   +!legend_rows: its BG3 tilemap rows, with blank icons
;   +!legend_characters: its 2bpp characters, from BG3 character $100
!legend_icons = 1
!legend_characters_size = 9
!legend_rows = 11
!legend_rows_size = (4*64)
!legend_characters = (!legend_rows+!legend_rows_size)
; The high byte of the palette bits added to a drawing's tilemap word to select
; palette 5 or 6.
!DimPalette = $04
!HiddenPalette = $08
; The room area is 20x20 tiles.
!room_area_tiles = 20

; The progress screens' and dungeon map pages' shared BG2 characters fill $000
; up to the room characters, which are followed by the dungeon map page's BG2
; tilemap, shared by both worlds, and the overworld progress BG2 tilemaps.
!RoomCharacterBase = $2A8
!room_characters = $98
!RoomCharactersVRAM = !RoomCharacterBase*16
!DungeonMapTilemap = $3400
!OverworldTilemaps = $3800
; Map symbols' OBJ characters in name table 2 from character $100, their
; number, and their attributes: priority 3, palette 5 (the cursor's), and name
; table 2.
!SymbolVRAM = $5000
!symbol_characters = 40
!SymbolAttributes = $3B

; Link's head: OBJ character $000 from his gameplay graphics, 16x16, left of his
; floor's box, as on the vanilla dungeon map.
!LinkHeadX = 16

; Link's position marker: four 8x8 corners in OAM slots 1 to 4, over the
; symbols, from one character in name table 2 after the staircase arrows, whose
; white corner pixel is at (1, 1). Its center is Link's body center scaled to
; his room's 32x32 cell, the top-left of whose grid is the room area's
; (ROOM_AREA in the patcher).
!LinkMarkerTile = $26
; On Link's other floors, his room's cell is marked by four 8x8 corners after
; the symbols, under them, from the next character, whose red L covers the inner
; pixel of the grid lines from the cell's top-left corner at (1, 1).
!LinkCellMarkerTile = $27
!RoomAreaX = 72
!RoomAreaY = 8

; The cursor's two characters, $05E and $05F, and its OBJ attributes: priority
; 3, palette 5. The map uses neither, and both exits reload them with the
; gameplay sprite graphics.
!CursorTile = $5E
!CursorAttributes = $3A
!CursorVRAM = $45E0
; CGRAM buffer address of OBJ palette 5.
!CursorPalette = $7EC6A0
; The offset of the portal markers' 3 colors in !PortalGraphics, and in the OBJ palettes, where
; they are the last of palette 6. The palette's others are the tower tops'.
!portal_colors = (2*32)
!portal_colors_offset = $DA

; The button hints: 16x16 objects from characters $180-$18D and $190-$19D in name
; table 2, with priority 3 and OBJ palette 3, in the last OAM slots, under all other
; objects. The map, except the flute menu's numbers, and the progress screens use
; none of these, and every exit reloads the characters and palette.
!button_hint_slots = 5
!ButtonHintSlot #= 128-!button_hint_slots
!ButtonHintAttributes = $37
; Y's character, and the one that replaces it while Y is held.
!ButtonHintY = $88
!ButtonHintPressedY = $8C
!ButtonHintTopVRAM = $5800
!ButtonHintBottomVRAM = $5900
; ButtonHints, written by the patcher: the characters' top row, then their bottom row,
; !button_hint_row_size bytes each, then the palette.
!button_hint_row_size = (14*32)
!button_hint_colors = (2*!button_hint_row_size)
!button_hints_size = (!button_hint_colors+32)

; Priority, BG3 palette 0, the HUD's transparent tile.
!TileBlank = $207F

; Added to a BG2 tilemap word in palette 2 to select palette 3, in which bright
; symbols appear faded and the gold Big Key gray.
!FadedPalette = $0400

; Dungeon progress BG2 tilemaps at $6000 and $6400 and BG3 tilemaps at $6800 and
; $6C00, and overworld progress BG2 tilemaps at $2000 and $2400, all 32x32.
!PageBG3SC = $68

; The dungeon map page's BG3 32x32 tilemap, in OBJ name table 2 past the item
; symbols' characters, which the map does not use and both exits reload. The
; key legend fills its tile rows 23 to 26, from characters at BG3 $100-$17F,
; which replace UI characters that the screens do not show and both exits
; reload.
!MapBG3Tilemap = $5400
!LegendVRAM = !MapBG3Tilemap+(23*32)
!LegendCharactersVRAM = $7800

org !free_space_bank_ac_start
ProgressCharacters:
assert ProgressCharacters == !ProgressCharacters
skip !RoomCharacterBase*32
assert pc() <= !free_space_bank_ac_end

org !free_space_bank_ae_start
ButtonHints:
assert ButtonHints == !ButtonHints
skip !button_hints_size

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
;   dw bit that reveals it in the saved Compass word ($7EF364): its dungeon's bit
;      for a dungeon location, or its world's for an overworld one
assert pc() <= !ProgressTable
org !ProgressTable
ProgressTable:
assert ProgressTable == !ProgressTable
skip $FC0

assert pc() <= !SelectProgressPage
org !SelectProgressPage
SelectProgressPage:
assert SelectProgressPage == !SelectProgressPage
    JSR UploadOpeningPage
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
    ORA.l .bg3sc-1,X
    STA.w $2109
    LDA.l .layers-1,X
    STA.b $1C
    STA.w $212C
    RTL

; By !ProgressScreen: the Light World page's BG2SC and BG3SC, and the main
; screen layers, without BG3 on the overworld progress screen.
.bg2sc
    db !OverworldTilemaps>>8, $60, !DungeonMapTilemap>>8
.bg3sc
    db !PageBG3SC, !PageBG3SC, !MapBG3Tilemap>>8
.layers
    db $12, $16, $16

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
    ; Save the room's flags, as on leaving it or dying, so that the screens
    ; count its loose keys as collected.
    JSL $82B861              ; FullyUpdateRoomFlags
    LDA.w $040C
    BMI .done                ; Not a dungeon
    TAX
    LDA.l DungeonMapTable+!dungeon_rows,X
    STA.l !LinkDungeon
    LDA.l DungeonMapTable+!dungeon_rows+1,X
    CLC
    ADC.b $A4
    STA.l !LinkFloor
    JSR FindLinkMarker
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
    LDA.w !ProgressState
    ASL
    TAX
    JSR (.states-2,X)
    ; Draw for the screen the state leaves shown, so that objects change in the
    ; same frame as the page.
    PHP
    JSR DrawObjects
    PLP
    RTL

; Each state's handler returns carry set while the map is visible.
.states
    dw FadeOutMap
    dw ShowScreen
    dw FadeOutScreen
    dw OpenPage
    dw FadeOutClose
    dw OpenLegend

; Fade toward !ProgressScreen, from which L and R select another screen. If that is the
; map, it fades back in.
FadeOutMap:
    LDA.l !NavigationPresses
    AND.b #$40               ; X, which the map handles
    BNE .return
    JSR TakeShoulders
    BEQ .dim
    LDX.w !ProgressScreen
    CPX.b #!screen_dungeon_map
    BNE .step
    DEX
.step
    JSR StepScreen
    BEQ .return
    STX.w !ProgressScreen
.dim
    JSR DimScreen
    BCS .done
    JSR LoadScreen
    LDA.w !ProgressScreen
    CMP.b #!screen_dungeon_map
    BNE .loaded
    JSR UploadDungeonMapPage
    JSR UploadDungeonMapLegend
    JSR ShowOpeningFloor
.loaded
    STZ.b $13
    INC.w !ProgressState
    CLC
.done
    RTS
.return
    STZ.w !ProgressState
    SEC
    RTS

; Control the screen, and brighten it after its input, so that a press before the first
; frame of the fade shows only its destination.
ShowScreen:
    JSR ControlScreen
    LDA.w !ProgressState
    CMP.b #!state_screen
    BNE .done
    JSR BrightenScreen
.done
    CLC
    RTS

; L and R move to the previous and next screen of the cycle, where the map is 0
; and 3, the overworld progress screen 1, and the dungeon progress screen 2. On
; the dungeon map page, L and R act as on the dungeon progress screen, and B, X, Up,
; and Down also act.
ControlScreen:
    %take_navigation_presses()
    BIT.b #$40               ; X
    BEQ .not_closed
    LDA.b #!state_fade_out_close
    STA.w !ProgressState
    RTS
.not_closed
    LDX.w !ProgressScreen
    CPX.b #!screen_dungeon_map
    BNE .progress
    DEX
    BIT.b #$30               ; L or R
    BNE .cycle
    BIT.b #$08               ; B
    BNE .close_page
    LDA.b $F4
    AND.b #$0C               ; Up or Down
    BEQ .done
    JMP SwitchFloor
.progress
    BIT.b #$30               ; L or R
    BNE .cycle
    CPX.b #!screen_dungeons
    BNE .switch
    BIT.b #$80               ; A
    BNE .open_page
    PHA
    LDA.b $F4
    AND.b #$0F               ; D-pad
    BEQ .moved
    JSR MoveCursor
.moved
    PLA
.switch
    AND.b #$04               ; Y
    BEQ .done
    LDA.w !ViewedArea
    EOR.b #$40
    STA.w !ViewedArea
    JSR ResetCursor
    BRA .switch_page
.cycle
    JSR StepScreen
    BEQ .map
    STX.w !ProgressScreen
    BRA .switch_page
.map
    INC.w !ProgressState
.done
    RTS
; The next NMI uploads the selected dungeon's key legend, the one after copies
; its map page to its tilemap, and OpenPage shows it in the frame after.
.open_page
    LDA.b #!state_open_legend
    STA.w !ProgressState
    BRA .switch_page
; Return to the dungeon progress screen, with the cursor still on the page's
; dungeon.
.close_page
    LDA.b #!screen_dungeons
    STA.w !ProgressScreen
.switch_page
    LDA.b #$24               ; Vanilla zoom SFX3, as on the map.
    STA.w $012F
    LDA.b #$15
    STA.b $17
    RTS

; The frame after A, once the NMI has uploaded the selected dungeon's key
; legend: copy its map page in the next NMI.
OpenLegend:
    LDA.b #!state_open_page
    STA.w !ProgressState
    LDA.b #$15
    STA.b $17
    CLC
    RTS

; Once the NMI has copied the selected dungeon's map page: show it, along with
; its opening floor's and key legend's stripes in the next NMI.
OpenPage:
    LDA.b #!screen_dungeon_map
    STA.w !ProgressScreen
    JSR ShowOpeningFloor
    LDA.b #$15
    STA.b $17
    LDA.b #!state_screen
    STA.w !ProgressState
    CLC
    RTS

; Dim with the objects still drawn, and close the map at the last step above blank, from
; which the closing stage blanks the screen and exits.
FadeOutClose:
    LDA.b $13
    SEC
    SBC.l MapFadeSteps
    BPL .store
    LDA.b #$00
.store
    STA.b $13
    CMP.l MapFadeSteps
    BCS .shown
    JSL !CloseMap
.shown
    CLC
    RTS

; A8/X8/Y8, no scratch. Return X at the cursor's entry in DungeonMapTable.
GetCursorEntry:
    LDA.w !ViewedArea
    AND.b #$40
    ASL
    PHA                      ; The viewed world's part
    LDA.l !SelectedDungeon
    ASL
    ASL
    ASL
    ASL
    ORA $01,S
    TAX
    PLA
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
    LDA.w !ViewedArea
    AND.b #$40
    ASL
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

; A8/X8/Y8. Set Link's position marker's center from the cell of his room $A0 in
; his floor's grid and his position $22, $20 in it, or X = 0 if his room is not
; in the grid. Uses $00-$04.
FindLinkMarker:
    LDA.l !LinkDungeon
    TAX
    LDA.l !LinkFloor
    JSR GetFloorRecord
    STZ.b $03                ; cell X
    STZ.b $04                ; cell Y
    LDY.b #!floor_rooms
.next_cell
    LDA.b [$00],Y
    CMP.b $A0
    BEQ .found
    INY
    CPY.b #!floor_rooms+25
    BEQ .none
    LDA.b $03
    CLC
    ADC.b #32
    CMP.b #5*32
    BCC .column
    LDA.b $04
    CLC
    ADC.b #32
    STA.b $04
    LDA.b #$00
.column
    STA.b $03
    BRA .next_cell
.none
    LDA.b #$00
    STA.l !LinkMarkerX
    RTS
.found
    REP #$20
    LDA.b $22
    AND.w #$01FF
    CLC
    ADC.w #$0008
    LSR
    LSR
    LSR
    LSR
    SEP #$20
    CLC
    ADC.b $03
    ADC.b #!RoomAreaX
    STA.l !LinkMarkerX
    REP #$20
    LDA.b $20
    AND.w #$01FF
    CLC
    ADC.w #$000C
    LSR
    LSR
    LSR
    LSR
    SEP #$20
    CLC
    ADC.b $04
    ADC.b #!RoomAreaY
    STA.l !LinkMarkerY
    RTS

; A8/X8/Y8. While the dungeon progress screen is shown or fading, draw the
; cursor in OAM slots 0 and 1. While Link's current dungeon's map page is, draw
; his head in slot 0 beside his floor's box, and while his floor is shown, his
; position marker in slots 1 to 4, and otherwise his cell's marker after the
; symbols. Draw each screen's button hints. Draw nothing once the map has control.
DrawObjects:
    LDA.w !ProgressState
    BEQ .done
    CMP.b #!state_fade_out_map
    BEQ .done
    LDX.w !ProgressScreen
    JSR DrawButtonHints
    LDA.w !ProgressScreen
    CMP.b #!screen_dungeons
    BEQ .cursor
    CMP.b #!screen_dungeon_map
    BEQ .map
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
.map
    JSR GetCursorEntry
    ; From OAM slot 5, draw each of the shown floor's symbols whose quadrant is
    ; shown, by a visit or the Map, and with the Compass, every item location's:
    ; its collected character once collected, its revealed character with the
    ; Compass, and its unrevealed character, a chest marker, otherwise. $04 is
    ; nonzero with the dungeon's Map and $08 with its Compass, and $06 is the
    ; OAM offset.
    PHX
    LDA.l !ShownFloor
    JSR GetFloorRecord
    PHB
    LDA.b #DungeonMapSymbols>>16
    PHA
    PLB
    REP #$30
    LDY.w #!floor_map_bit
    LDA.b [$00],Y
    PHA
    AND.l $7EF368
    STA.b $04
    PLA
    AND.l $7EF364
    STA.b $08
    LDA.w #$0014
    STA.b $06
    LDY.w #!floor_symbols
    LDA.b [$00],Y
    TAY
.next_symbol
    LDA.w $0000,Y
    CMP.w #$FFFF
    BEQ .symbols_done
    LDA.b $04
    BNE .shown
    LDA.b $08
    BEQ .check_visited
    LDA.w $0005,Y
    AND.w #!item_symbol
    BNE .shown
.check_visited
    LDX.w $0006,Y
    LDA.l $7E0000,X
    AND.w $0005,Y
    AND.w #$000F
    BEQ .skip_symbol         ; Quadrant not visited
.shown
    LDX.w $0008,Y
    LDA.l $7E0000,X
    AND.w $000A,Y
    BEQ .uncollected
    LDA.w $0004,Y
    BRA .draw_symbol
.uncollected
    LDA.b $08
    BEQ .unrevealed
    LDA.w $0003,Y
    BRA .draw_symbol
.unrevealed
    LDA.w $0002,Y
.draw_symbol
    AND.w #$00FF
    CMP.w #$00FF
    BEQ .skip_symbol         ; Spent lock or locked staircase arrow
    ORA.w #!SymbolAttributes<<8
    LDX.b $06
    STA.w $0802,X
    LDA.w $0000,Y
    STA.w $0800,X
    TXA
    LSR
    LSR
    TAX
    SEP #$20
    STZ.w $0A20,X            ; 8x8
    REP #$20
    LDA.b $06
    CLC
    ADC.w #$0004
    STA.b $06
.skip_symbol
    TYA
    CLC
    ADC.w #!symbol_size
    TAY
    BRA .next_symbol
.symbols_done
    SEP #$30
    PLB
    PLX
    TXA
    CMP.l !LinkDungeon
    BEQ .link_dungeon
    RTS
.link_dungeon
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
    LDA.l !LinkMarkerX
    BNE .marker
    RTS
.marker
    LDA.l !ShownFloor
    CMP.l !LinkFloor
    BEQ .position_marker
    ; On another floor, from OAM offset $06, after the symbols, draw the corners
    ; of the cell holding the marker's center: left corners at the cell's left
    ; - 1, right corners, flipped, 26 pixels right, and likewise for top and
    ; bottom. OBJ appear a line below their Y, as does BG2, scrolled by -1.
    LDA.l !LinkMarkerX
    SEC
    SBC.b #!RoomAreaX
    AND.b #$E0
    CLC
    ADC.b #!RoomAreaX-1
    STA.b $00
    LDA.l !LinkMarkerY
    SEC
    SBC.b #!RoomAreaY
    AND.b #$E0
    CLC
    ADC.b #!RoomAreaY-1
    STA.b $01
    REP #$10
    LDX.b $06
    LDA.b $00
    STA.w $0800,X
    STA.w $0808,X
    CLC
    ADC.b #26
    STA.w $0804,X
    STA.w $080C,X
    LDA.b $01
    STA.w $0801,X
    STA.w $0805,X
    CLC
    ADC.b #26
    STA.w $0809,X
    STA.w $080D,X
    LDA.b #!LinkCellMarkerTile
    STA.w $0802,X
    STA.w $0806,X
    STA.w $080A,X
    STA.w $080E,X
    LDA.b #!SymbolAttributes
    STA.w $0803,X
    ORA.b #$40               ; Horizontal flip
    STA.w $0807,X
    EOR.b #$C0               ; Vertical flip
    STA.w $080B,X
    ORA.b #$40               ; Both
    STA.w $080F,X
    REP #$20
    TXA
    LSR
    LSR
    TAX
    SEP #$20
    STZ.w $0A20,X            ; 8x8
    STZ.w $0A21,X
    STZ.w $0A22,X
    STZ.w $0A23,X
    SEP #$10
    RTS
.position_marker
    ; The white corner pixels bound a box 2d pixels wide and tall, centered on
    ; the pixel boundary at the marker's position, with d in $00 from the frame
    ; counter.
    LDA.b $1A
    LSR
    LSR
    AND.b #$07
    TAX
    LDA.l LinkMarkerSizes,X
    STA.b $00
    ; Left corners at X - d - 1, right corners, flipped, at X + d - 7.
    LDA.l !LinkMarkerX
    CLC
    SBC.b $00
    STA.w $0804
    STA.w $080C
    LDA.l !LinkMarkerX
    CLC
    ADC.b $00
    SEC
    SBC.b #$07
    STA.w $0808
    STA.w $0810
    ; Top corners at Y - d - 1, bottom corners, flipped, at Y + d - 7. OBJ
    ; appear a line below their Y, as does BG2, scrolled by -1.
    LDA.l !LinkMarkerY
    CLC
    SBC.b $00
    STA.w $0805
    STA.w $0809
    LDA.l !LinkMarkerY
    CLC
    ADC.b $00
    SEC
    SBC.b #$07
    STA.w $080D
    STA.w $0811
    LDA.b #!LinkMarkerTile
    STA.w $0806
    STA.w $080A
    STA.w $080E
    STA.w $0812
    LDA.b #!SymbolAttributes
    STA.w $0807
    ORA.b #$40               ; Horizontal flip
    STA.w $080B
    EOR.b #$C0               ; Vertical flip
    STA.w $080F
    ORA.b #$40               ; Both
    STA.w $0813
    STZ.w $0A21              ; 8x8
    STZ.w $0A22
    STZ.w $0A23
    STZ.w $0A24
    RTS

; Link's position marker's d by frame counter $1A / 4 in a 32-frame cycle:
; contracted for 8 frames, expanding over 8, expanded for 8, contracting over 8.
LinkMarkerSizes:
    db 5, 5, 6, 7, 8, 8, 7, 6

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
    LDA.b #$01               ; Stripes at $1002
    STA.b $14
    RTS

; A8/X8/Y8 with X at the cursor's entry, A a floor of its dungeon, and $08 the
; length of the stripes already queued at $1002. Append a stripe per tile row of
; the floor's room area, and end the stripes. Each cell's quadrants are bright
; if visited, and otherwise dim with the dungeon's Map and hidden without it.
; Preserves X. Uses $00-$0F:
;   $00-$02: the floor record
;   $03: the high byte of the palette bits of quadrants not visited
;   $04: VRAM address of the tile row
;   $06: tile row
;   $08: the row's last cell, exclusive
;   $0A: cell
;   $0C, $0E: palette bits of the cell's right and left quadrants in this row
AddRoomStripes:
    PHX
    JSR GetFloorRecord
    REP #$20
    LDY.b #!floor_map_bit
    LDA.b [$00],Y
    AND.l $7EF368
    SEP #$20
    BNE .map
    LDA.b #!HiddenPalette
    BRA .unvisited
.map
    LDA.b #!DimPalette
.unvisited
    STA.b $03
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
    AND.w #$0008
    BNE .left
    LDA.b $02                ; Palette bits from $03
.left
    AND.w #$FF00
    STA.b $0E
    LDA.b $0C
    AND.w #$0004
    BNE .right
    LDA.b $02
.right
    AND.w #$FF00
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
    SEP #$20
    LDA.b #$FF               ; End of the stripes
    STA.w $1002,Y
    SEP #$30
    PLX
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

; NMI, A8/X8/Y8, no scratch. While a dungeon map page opens, upload its key
; legend and then its page, a frame apart.
UploadOpeningPage:
    LDA.w !ProgressState
    CMP.b #!state_open_legend
    BNE .page
    JMP UploadDungeonMapLegend
.page
    CMP.b #!state_open_page
    BNE .done
    JMP UploadDungeonMapPage
.done
    RTS

; Forced blank or NMI, A8/X8/Y8, no scratch. DMA0 copies the selected dungeon's
; map page to the dungeon map page's tilemap.
UploadDungeonMapPage:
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
    RTS

; Forced blank or NMI, A8/X8/Y8, no scratch. DMA0 copies the selected dungeon's
; key legend: its tilemap rows, whose icons AddLegendIcons draws, and its
; characters, if any.
UploadDungeonMapLegend:
    JSR GetCursorEntry
    REP #$30
    LDA.l DungeonMapTable+8,X
    TAX
    CLC
    ADC.w #!legend_rows
    STA.w $4302
    LDA.w #!LegendVRAM
    STA.w $2116
    LDA.w #$1801
    STA.w $4300
    LDA.w #!legend_rows_size
    STA.w $4305
    SEP #$20
    LDA.b #$80
    STA.w $2115
    LDA.b #DungeonMapLegends>>16
    STA.w $4304
    LDA.b #$01
    STA.w $420B
    REP #$20
    TXA
    CLC
    ADC.w #!legend_characters
    STA.w $4302
    LDA.w #!LegendCharactersVRAM
    STA.w $2116
    LDA.l (DungeonMapLegends&$FF0000)+!legend_characters_size,X
    BEQ .done                ; A size of zero would copy 64 KiB.
    STA.w $4305
    SEP #$20
    LDA.b #$01
    STA.w $420B
.done
    SEP #$30
    RTS

; A8/X8/Y8. Show Link's floor on his current dungeon's page, and otherwise the
; dungeon's opening floor, after drawing its key legend's icons.
ShowOpeningFloor:
    JSR GetCursorEntry
    TXA
    CMP.l !LinkDungeon
    BNE .opening
    LDA.l !LinkFloor
    BRA .show
.opening
    LDA.l DungeonMapTable+7,X
.show
    PHA
    JSR AddLegendIcons
    PLA
    JMP HighlightFloor

; A8/X8/Y8 with X at the cursor's entry. Start the stripes at $1002 with one
; per icon of the dungeon's key legend, drawing its key slot's HUD tile, and set
; $08 to their length. Preserves X. Uses $00-$02.
AddLegendIcons:
    PHX
    REP #$20
    LDA.l DungeonMapTable+8,X
    STA.b $00
    SEP #$20
    LDA.b #DungeonMapLegends>>16
    STA.b $02
    STZ.b $08
    LDY.b #!legend_icons
.next_slot
    LDA.b [$00],Y
    CMP.b #$FF
    BEQ .skip
    LDX.b $08
    REP #$20
    AND.w #$00FF
    LSR
    CLC
    ADC.w #!LegendVRAM
    XBA                      ; Big-endian VRAM address
    STA.w $1002,X
    LDA.w #$0100             ; Big-endian length less one: one word
    STA.w $1004,X
    SEP #$20
    PHX
    TYA
    SEC
    SBC.b #!legend_icons     ; Slot
    CLC
    ADC.b [$00]              ; Byte offset in !DungeonKeySlots
    TAX
    JSL !GetKeySlotTile
    PLX
    STA.w $1006,X
    SEP #$20
    TXA
    CLC
    ADC.b #$06
    STA.b $08
.skip
    INY
    CPY.b #!legend_icons+8
    BNE .next_slot
    PLX
    RTS

; Fade toward the map, from which L and R return to a progress screen.
FadeOutScreen:
    LDA.l !NavigationPresses
    AND.b #$40               ; X, which the screen handles
    BNE .return
    JSR TakeShoulders
    BNE .enter
    JSR DimScreen
    BCS .hidden

    REP #$20
    STZ.b $E8
    STZ.b $EA
    SEP #$20
    JSL !ReloadWorldMap
    STZ.b $13
    STZ.w !ProgressState
    SEC
    RTS
.enter
    JSR SelectScreenFromMap
    LDA.b #$15
    STA.b $17
.return
    LDA.b #!state_screen
    STA.w !ProgressState
.hidden
    CLC
    RTS

; Dim one step. Return carry clear once the screen is in forced blank.
DimScreen:
    LDA.b $13
    SEC
    SBC.l MapFadeSteps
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
    ADC.l MapFadeSteps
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
    LDX.w #!RoomCharacterBase*32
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
    LDX.w #!OverworldTilemaps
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
    LDX.w #!room_characters*32
    STX.w $4305
    LDA.b #$01
    STA.w $420B
    LDX.w #!SymbolVRAM
    STX.w $2116
    LDX.w #(DungeonMapRoomGraphics+(!room_characters*32)+$60)&$FFFF
    STX.w $4302
    LDX.w #!symbol_characters*32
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
    LDX.w #!MapBG3Tilemap
    STX.w $2116
    LDX.w #$0400
.clear_map_bg3
    STA.w $2118
    DEX
    BNE .clear_map_bg3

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
    ; OBJ colors 4-11 take the key body colors from the HUD (KeySlotTiles).
    LDA.l $7EC312
    STA.l !CursorPalette+$08
    LDA.l $7EC302
    STA.l !CursorPalette+$0A
    LDA.l $7EC304
    STA.l !CursorPalette+$0C
    LDA.l $7EC32C
    STA.l !CursorPalette+$0E
    LDA.l $7EC32A
    STA.l !CursorPalette+$10
    LDA.l $7EC31A
    STA.l !CursorPalette+$12
    LDA.l $7EC324
    STA.l !CursorPalette+$14
    LDA.l $7EC33A
    STA.l !CursorPalette+$16
    ; The dungeon map rooms use palettes 4 to 6.
    LDX.w #$005E
.room_colors
    LDA.l DungeonMapRoomGraphics+(!room_characters*32),X
    STA.l $7EC580,X
    DEX
    DEX
    BPL .room_colors

    ; The first visible scanline is 1.
    LDA.w #$FFFF
    STA.b $E8
    STA.b $EA
    SEP #$30
    LDA.b #$00
    JSL LoadMarkerPalettes
    JSR ResetCursor
    JSL SelectProgressPage

; Draw each dungeon's and overworld area's seed-dependent cells. Uses scratch
; $00-$07.
; Entered by fallthrough from LoadScreen.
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
    AND.l $7EF364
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
skip !dungeon_rows+28

assert pc() <= !MapFadeSteps
org !MapFadeSteps
MapFadeSteps:
assert MapFadeSteps == !MapFadeSteps
skip 2

assert pc() <= !LoadButtonHints
org !LoadButtonHints
LoadButtonHints:
assert LoadButtonHints == !LoadButtonHints
    LDA.b $11
    CMP.b #$0A
    BEQ .done                ; The flute menu
    LDA.b #$80
    STA.w $2115
    LDA.b #ButtonHints>>16
    STA.w $4304
    REP #$20
    LDA.w #$1801
    STA.w $4300
    LDA.w #ButtonHints&$FFFF
    STA.w $4302
    LDY.b #$01
    LDA.w #!ButtonHintTopVRAM
    STA.w $2116
    LDA.w #!button_hint_row_size
    STA.w $4305
    STY.w $420B
    LDA.w #!ButtonHintBottomVRAM
    STA.w $2116
    LDA.w #!button_hint_row_size
    STA.w $4305
    STY.w $420B
    SEP #$20
.done
    RTL

assert pc() <= !DrawMapButtonHints
org !DrawMapButtonHints
DrawMapButtonHints:
assert DrawMapButtonHints == !DrawMapButtonHints
    LDA.b $11
    CMP.b #$0A
    BEQ .done                ; The flute menu
    LDX.b #$00
    JSR DrawButtonHints
.done
    RTL

; A8/X8/Y8, no scratch. Draw the button hints of the screen in X: a !ProgressScreen
; value, or 0 for the map. Y appears pressed while it is held.
DrawButtonHints:
    LDA.l .screens,X
    TAX
    LDY.b #$00
    REP #$20
.next_object
    LDA.l .objects,X
    BEQ .set_sizes
    STA.w $0800+(4*!ButtonHintSlot),Y
    LDA.l .objects+2,X
    CMP.w #!ButtonHintAttributes<<8|!ButtonHintY
    BNE .store
    LDA.b $F0
    AND.w #$0040             ; Y
    BEQ .released
    LDA.w #!ButtonHintAttributes<<8|!ButtonHintPressedY
    BRA .store
.released
    LDA.w #!ButtonHintAttributes<<8|!ButtonHintY
.store
    STA.w $0802+(4*!ButtonHintSlot),Y
    INX
    INX
    INX
    INX
    INY
    INY
    INY
    INY
    BRA .next_object
.set_sizes
    SEP #$20
    LDX.b #!button_hint_slots-1
    LDA.b #$02               ; 16x16
.next_size
    STA.w $0A20+!ButtonHintSlot,X
    DEX
    BPL .next_size
    RTS

; Each screen's offset in .objects, by !ProgressScreen.
.screens
    db .map-.objects, .overworld-.objects, .dungeons-.objects, .dungeon_map-.objects

; Each screen's objects, until a zero word: db X, Y, character, and attributes. L and R
; are two objects each. The buttons start 2 (L and R) or 1 (Y and B) pixels right of
; their objects' left edges and as many below their tops.
.objects
.map
    db 222, 3, $84, !ButtonHintAttributes   ; R
    db 238, 3, $86, !ButtonHintAttributes
    db 3, 206, !ButtonHintY, !ButtonHintAttributes ; Y
    dw $0000
.overworld
    db 28, 4, $80, !ButtonHintAttributes    ; L
    db 44, 4, $82, !ButtonHintAttributes
    db 196, 4, $84, !ButtonHintAttributes   ; R
    db 212, 4, $86, !ButtonHintAttributes
    db 36, 205, !ButtonHintY, !ButtonHintAttributes ; Y
    dw $0000
.dungeons
    db 28, 4, $80, !ButtonHintAttributes    ; L
    db 44, 4, $82, !ButtonHintAttributes
    db 36, 205, !ButtonHintY, !ButtonHintAttributes ; Y
    dw $0000
.dungeon_map
    db 238, 206, $8A, !ButtonHintAttributes ; B
    dw $0000

assert pc() <= !LeaveMap
org !LeaveMap
LeaveMap:
assert LeaveMap == !LeaveMap
    JSR SelectScreenFromMap
    LDA.b #!state_fade_out_map
    STA.w !ProgressState
    RTL

assert pc() <= !BrightenMap
org !BrightenMap
BrightenMap:
assert BrightenMap == !BrightenMap
    JSR BrightenScreen
    RTL

; A8/X8/Y8, A = L ($20) or R ($10). Select the next screen of the cycle from the map.
SelectScreenFromMap:
    LDX.b #!screen_overworld
    BIT.b #$10               ; R
    BNE .select
    LDX.b #!screen_dungeons
.select
    STX.w !ProgressScreen
    LDA.b #$24               ; Vanilla zoom SFX3, as for Y.
    STA.w $012F
    RTS

; A8/X8/Y8, A = L ($20) or R ($10), X = a progress screen. Return in X the next screen
; of the cycle, with Z set if it is the map.
StepScreen:
    LDY.b #$24               ; Vanilla zoom SFX3, as for Y.
    STY.w $012F
    BIT.b #$10               ; R
    BEQ .previous
    INX
    CPX.b #!screen_dungeons+1
    RTS
.previous
    DEX
    RTS

; A8, preserving X and Y. Take the presses of L ($20) and R ($10), leaving the others
; for the next screen that takes input. Return them in A, with Z set accordingly.
TakeShoulders:
    LDA.l !NavigationPresses
    PHA
    AND.b #$CF
    STA.l !NavigationPresses
    PLA
    AND.b #$30
    RTS

; OBJ palettes 0-4 and 7 come from gameplay's colors at $7EC300, before its own rain tint,
; except that the button hints replace palette 3 outside the flute menu, whose selected
; number cycles through palettes 0-3. Palettes 5 and 6 belong to the progress screens'
; cursor and the tower tops, except for palette 6's last 3 colors, the portal markers'.
assert pc() <= !LoadMarkerPalettes
org !LoadMarkerPalettes
LoadMarkerPalettes:
assert LoadMarkerPalettes == !LoadMarkerPalettes
    TAY
    REP #$20
    LDX.b #$FE
.next_color
    CPX.b #!portal_colors_offset
    BCC .not_portal
    CPX.b #$E0
    BCS .not_portal
    LDA.l !PortalGraphics+!portal_colors-!portal_colors_offset,X
    BRA .dim
.not_portal
    LDA.b $10
    CMP.w #$0A0E             ; The flute menu
    BEQ .gameplay_color
    CPX.b #$60
    BCC .gameplay_color
    CPX.b #$80
    BCS .gameplay_color
    LDA.l ButtonHints+!button_hint_colors-$60,X
    BRA .dim
.gameplay_color
    LDA.l $7EC400,X
.dim
    CPY.b #$00
    BEQ .store
    ; Subtract a quarter of each component.
    PHA
    LSR
    LSR
    AND.w #$1CE7
    EOR.w #$FFFF
    SEC
    ADC.b $01,S
    STA.b $01,S
    PLA
.store
    STA.l $7EC600,X
    DEX
    DEX
    CPX.b #!portal_colors_offset-2
    BNE .check_end
    LDX.b #$9E
.check_end
    CPX.b #$FE
    BNE .next_color
    SEP #$20
    INC.b $15
    RTL

assert pc() <= !free_space_bank_ae_end

org !free_space_bank_b3_start
DungeonMapPages:
assert DungeonMapPages == !DungeonMapPages
skip 13*$800
assert pc() <= !free_space_bank_b3_end

; The floor records, the rooms' drawings, the room characters followed by
; palettes 4 to 6 and the symbols' OBJ characters, and the floors' symbol
; records.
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
skip !room_characters*32+$60+(!symbol_characters*32)

assert pc() <= !DungeonMapSymbols
org !DungeonMapSymbols
DungeonMapSymbols:
assert DungeonMapSymbols == !DungeonMapSymbols
skip $1100
assert pc() <= !free_space_bank_b4_end

; The dungeons' key legends.
org !free_space_bank_b5_start
DungeonMapLegends:
assert DungeonMapLegends == !DungeonMapLegends
skip $6000
assert pc() <= !free_space_bank_b5_end
