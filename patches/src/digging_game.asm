; Dark World digging game (area $68). The location's item is buried in one
; diggable cell of the 16x8 field, chosen by the patcher. Digging that cell
; during a game spawns the item, whatever the number of digs, and plays the
; sound of a correctly ordered Turtle Rock peg. An empty item counts as
; collected as soon as its cell is dug. Other digs roll vanilla's consolation
; prizes, with nothing in place of the grand prize. The field's other cells dug
; during a game are saved and stay dug on later visits until the item is
; collected. The item's cell is never saved, so it can be dug again if the item
; was left behind. Until the item is collected, the digging game guy's start
; message names the quadrant of the field holding it; afterward his offer
; acknowledges the win.
lorom
incsrc "symbols.inc"

!free_space_bank_a0_start = $A09300
!free_space_bank_a0_end = $A09500

!DiggingGameArea = $0068
; The field's top-left Map16 cell in the area.
!DiggingGameFieldColumn = 9
!DiggingGameFieldRow = 9
; The location's collected flag ($40 in the area's overworld flags).
!DiggingGameAreaFlags = $7EF2E8
; Index 8 of the outdoor heart-piece items is area $68.
!DiggingGameItem = !OverworldItems+8
; Saved bits of dug field cells: one word per field row, with bit N for the
; row's column N.
!DugDiggingGameCells = $7EF478
; Nonzero when the last dug cell was the item's cell, in a game without the
; item spawned yet.
!DiggingGameSpotDug = $7ECC91
!MessageDiggingGameHintNorthwest = $0193
!MessageDiggingGameWon = $0197
!GetRandomNumber = $8DBA71

; OverworldTileAction_Diggable has 16-bit A/X/Y, with X the dug cell's offset
; in $7E2000. Replace vanilla's Haunted Grove flute check with a routine that
; also checks the digging game's cell.
org $9BBE49
hook_check_dug_cell:
    JSL CheckDugCell
    BRA return_check_dug_cell
assert pc() <= $9BBE58

org $9BBE58
return_check_dug_cell:

; Overworld_HandleOverlaysAndBombDoors has 8-bit A/X/Y after building the
; area's Map16 grid and applying its event overlay, before restoring a bombed
; entrance.
org $82ECB8
hook_restore_bombable_entrance:
    JSL RestoreDugDiggingGameCells
    NOP #2
assert pc() == $82ECBE

; DiggingGameGuy_Idle has 8-bit A/X/Y. ShowSolicitedMessage takes the message
; ID's low byte in A and its high byte in Y.
org $9DFC72
hook_offer_digging_game:
    JSL ChooseDiggingGameOffer

; DiggingGameGuy_OfferGame has 8-bit A/X/Y after taking the payment.
org $9DFCA2
hook_start_digging_game:
    JSL ChooseDiggingGameStart

; SpawnDiggingGamePrize has 8-bit A/X/Y after its field check, and dispatches on
; the roll ANDed with 7.
org $9DFD67
hook_choose_digging_game_prize:
    JSL ChooseDiggingGamePrize

; The grand prize is rolled only for the item's cell, which needs no dig count
; or chance check.
org $9DFD90
    BRA return_spawn_digging_game_grand_prize

org $9DFDA6
return_spawn_digging_game_grand_prize:

org !free_space_bank_a0_start

DiggingGameFieldBits:
    dw $0001, $0002, $0004, $0008, $0010, $0020, $0040, $0080
    dw $0100, $0200, $0400, $0800, $1000, $2000, $4000, $8000

; Entry is A16/X16 with X the dug cell's offset in $7E2000, which must be
; preserved. Every dig on diggable ground comes here before the shovel spawns
; any digging game prize.
CheckDugCell:
    ; Run hi-jacked instructions:
    LDA.b $8A
    CMP.w #$002A ; OW 2A
    BNE .not_flute_spot
    CPX.w #$0492
    BNE .not_flute_spot
    STX.w $04B2
.not_flute_spot

    CMP.w #!DiggingGameArea
    BNE .not_spot
    LDA.l !DiggingGameAreaFlags
    AND.w #$0040
    BNE .not_spot
    TXA
    CMP.l !DiggingGameSpot
    BEQ .spot

    ; Save other cells of the field dug during a game.
    LDA.w $03FC
    AND.w #$00FF
    BEQ .not_spot
    TXA
    AND.w #$007F
    LSR A
    SEC
    SBC.w #!DiggingGameFieldColumn
    CMP.w #$0010
    BCS .not_spot
    ASL A
    PHX
    TAX
    LDA.l DiggingGameFieldBits,X
    PHA
    LDA.b 3,S
    ASL A
    XBA
    AND.w #$00FF
    SEC
    SBC.w #!DiggingGameFieldRow
    CMP.w #$0008
    BCS .outside_field
    ASL A
    TAX
    LDA.b 1,S
    ORA.l !DugDiggingGameCells,X
    STA.l !DugDiggingGameCells,X
.outside_field
    PLA
    PLX
    BRA .not_spot

.spot
    LDA.l $7FFE00
    AND.w #$00FF
    BNE .not_spot
    LDA.w #$0001
    BRA .store
.not_spot
    LDA.w #$0000
.store
    SEP #$20
    STA.l !DiggingGameSpotDug
    REP #$20
    RTL

; Entry is A8/X8/Y8 after the area's Map16 grid is built. Until the item is
; collected, redraw the saved dug cells of the field. $00-$09 are free.
RestoreDugDiggingGameCells:
    LDA.b $8A
    CMP.b #!DiggingGameArea
    BNE .done
    LDA.l !DiggingGameAreaFlags
    AND.b #$40
    BNE .done

    REP #$30
    LDX.w #$0000
.next_row
    PHX
    LDA.l !DugDiggingGameCells,X
    STA.b $00
    ; Each field row is a $80-byte Map16 row; X counts two bytes per row.
    TXA
    ASL #6
    CLC
    ADC.w #(!DiggingGameFieldRow*$80)+(!DiggingGameFieldColumn*2)
    STA.b $02
.next_cell
    LSR.b $00
    BCC .next_column
    LDX.b $02
    JSL !DigDynamicTerrain
.next_column
    INC.b $02
    INC.b $02
    LDA.b $00
    BNE .next_cell
    PLX
    INX #2
    CPX.w #$0010
    BCC .next_row
    SEP #$30

.done
    ; Run hi-jacked instructions:
    LDX.b $8A
    LDA.l $7EF280,X

    RTL

; Entry is A8. Return the grand prize's index 4 for the item's cell, or a
; vanilla roll with nothing in place of the grand prize. An empty item is
; collected in place, returning nothing's index 5.
ChooseDiggingGamePrize:
    LDA.l !DiggingGameSpotDug
    BEQ .roll
    LDA.b #$2D ; SFX3.2D
    STA.w $012F
    LDA.l !DiggingGameItem
    CMP.b #!NothingReceipt
    BEQ .collect_nothing
    LDA.b #$04
    RTL
.collect_nothing
    LDA.l !DiggingGameAreaFlags
    ORA.b #$40
    STA.l !DiggingGameAreaFlags
    LDA.b #$05
    RTL
.roll
    JSL !GetRandomNumber
    AND.b #$07
    CMP.b #$04
    BNE .done
    INC A
.done
    RTL

; Entry is A8/Y8. Return the offer's message ID, acknowledging a collected item.
ChooseDiggingGameOffer:
    LDA.l !DiggingGameAreaFlags
    AND.b #$40
    BEQ .offer_game
    LDA.b #!MessageDiggingGameWon&$FF
    LDY.b #!MessageDiggingGameWon>>8
    RTL
.offer_game
    ; Run hi-jacked instructions:
    LDA.b #$85
    LDY.b #$01

    RTL

; Entry is A8/Y8. Return the start message's ID, naming the item's quadrant
; until it is collected.
ChooseDiggingGameStart:
    LDA.l !DiggingGameAreaFlags
    AND.b #$40
    BEQ .hint
    ; Run hi-jacked instructions:
    LDA.b #$86
    LDY.b #$01

    RTL
.hint
    LDA.l !DiggingGameQuadrant
    CLC
    ADC.b #!MessageDiggingGameHintNorthwest&$FF
    LDY.b #!MessageDiggingGameHintNorthwest>>8
    RTL

assert pc() <= !free_space_bank_a0_end
