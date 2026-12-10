; Dark World digging game (area $68). The location's item is buried in one
; diggable cell of the field, chosen by the patcher. Digging that cell during a
; game spawns the item, whatever the number of digs, and plays the sound of a
; correctly ordered Turtle Rock peg. Other digs roll vanilla's consolation
; prizes, with nothing in place of the grand prize. Until the item is
; collected, the digging game guy's start message names the quadrant of the
; field holding it; afterward his offer acknowledges the win.
lorom
incsrc "symbols.inc"

!free_space_bank_a0_start = $A0F400
!free_space_bank_a0_end = $A0F500

!DiggingGameArea = $0068
; The location's collected flag ($40 in the area's overworld flags).
!DiggingGameAreaFlags = $7EF2E8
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

; Entry is A16/X16 with X the dug cell's offset in $7E2000. Every dig on
; diggable ground comes here before the shovel spawns any digging game prize.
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
    TXA
    CMP.l !DiggingGameSpot
    BNE .not_spot
    LDA.l !DiggingGameAreaFlags
    AND.w #$0040
    BNE .not_spot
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

; Entry is A8. Return the grand prize's index 4 for the item's cell, or a
; vanilla roll with nothing in place of the grand prize.
ChooseDiggingGamePrize:
    LDA.l !DiggingGameSpotDug
    BEQ .roll
    LDA.b #$2D ; SFX3.2D
    STA.w $012F
    LDA.b #$04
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
