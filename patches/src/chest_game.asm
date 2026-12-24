; Village of Outcasts chest game (room $0106). The location's item is in one of
; the 16 chests, chosen by the patcher. Opened chests are saved and stay open on
; later visits. Opening the last closed chest clears the saved bits, so all
; chests are closed on the next visit, when the next game can start. The other
; chests, and the winning chest once its item is collected, roll vanilla's
; prizes, with 100 rupees in place of the Heart Piece. The winning chest plays
; the sound of a correctly ordered Turtle Rock peg, and the chest game guy's
; offer acknowledges the win.
lorom
incsrc "symbols.inc"

!free_space_bank_81_start = $81B53C
!free_space_bank_81_end = $81B560
!free_space_bank_a0_start = $A0BE00
!free_space_bank_a0_end = $A0C000

!ChestGameRoom = $0106
; Saved bits of opened chests, indexed like ChestGamePositions.
!OpenedChestGameChests = $7EF488
!MessageChestGameWon = $0192
!MessageChestGameRetry = $0199
!MessageChestGameLeave = $019A
!ChestGameWarned = $7ECC9E
!RoomDrawObjectData = $809B52
!GetRandomNumber = $8DBA71
; Vanilla prize receipts by index. The patcher writes the location's item at
; index 7, in place of the Heart Piece.
!ChestGamePrizes = $81EDA1

; Room drawing dispatches object $275 (minigame chest) through this table entry.
org $8186DA
    dw hook_draw_minigame_chest

; OpenMiniGameChest has 16-bit A/X/Y here, with A holding the opened chest's
; tilemap offset. X indexes the room tilemap at the chest itself. Only the stripe
; offset in $0C needs the $0100, which cancels the $FF00 that BuildChestStripes
; adds from the iris table.
org $81EDFC
    TAX
    CLC
    ADC.w #$0100
    STA.b $0C
assert pc() == $81EE03

; OpenMiniGameChest has 8-bit A/X/Y and DB = $80, with $72 holding the opened
; chest's tilemap offset. The Village of Outcasts game chooses its prize here.
org $81EE94
hook_choose_chest_game_prize:
    JML ChooseChestGamePrize

org $87E9B7
hook_leave_south_door:
    JSL CheckChestGameExit

org $88C563
hook_play_receipt_fanfare:
    JSL PlayReceiptFanfare
    NOP

; ChestGameGuy_OfferGame has 8-bit A/X/Y. ShowSolicitedMessage takes the
; message ID's low byte in A and its high byte in Y.
org $9EEFB3
hook_offer_chest_game:
    STZ.w $0D80,X
    JSL ChooseChestGameOffer
    BCS return_chest_game_over
    BRA return_offer_chest_game
org $9EEFBF
return_offer_chest_game:

; ChestGameGuy_HandlePayment has 8-bit A/X/Y here, having just taken the payment.
org $9EEFD7
hook_start_chest_game:
    JSL StartChestGame
    NOP

; With no credits left, return the host to the offer state.
org $9EEFF9
hook_finish_chest_game:
    BRA hook_offer_chest_game
org $9EEFFD
return_chest_game_over:

org !free_space_bank_81_start
hook_draw_minigame_chest:
    JSL DrawMinigameChest
    RTS
assert pc() <= !free_space_bank_81_end

org !free_space_bank_a0_start

; Tilemap offsets of the chests' top-left tiles, in the room's object order.
ChestGamePositions:
    dw $148E, $1496, $149E, $14A6, $14AE
    dw $168E, $1696, $169E, $16A6, $16AE
    dw $188E, $1896, $18A6, $18AE
    dw $1A8E, $1AAE

ChestGameBits:
    dw $0001, $0002, $0004, $0008, $0010, $0020, $0040, $0080
    dw $0100, $0200, $0400, $0800, $1000, $2000, $4000, $8000

; Entry is A16/X16/Y16, with X the closed chest's offset in RoomDrawObjectData
; and Y its tilemap offset. Draw the chest like RoomDraw_Rightwards2x2, open if
; it is a saved opened chest of the chest game. Its tiles then take the
; hookable tile type $27 of ordinary opened chests, where opening one in place
; sets type $02; both are solid.
DrawMinigameChest:
    LDA.b $A0
    CMP.w #!ChestGameRoom
    BNE .draw
    PHX
    TYA
    LDX.w #$001E
.find_chest
    CMP.l ChestGamePositions,X
    BEQ .found_chest
    DEX #2
    BRA .find_chest
.found_chest
    LDA.l ChestGameBits,X
    PLX
    AND.l !OpenedChestGameChests
    BEQ .draw
    ; The open chest's tiles (obj14A4) follow the closed chest's (obj149C).
    TXA
    CLC
    ADC.w #$0008
    TAX
.draw
    LDA.l !RoomDrawObjectData+0,X
    STA.b [$BF],Y
    LDA.l !RoomDrawObjectData+2,X
    STA.b [$CB],Y
    LDA.l !RoomDrawObjectData+4,X
    STA.b [$C2],Y
    LDA.l !RoomDrawObjectData+6,X
    STA.b [$CE],Y
    INY #4
    RTL

; Record the opened chest and choose its prize, then finish like
; FinalizeChestGamePrize, returning to OpenChestForItem's caller. $C8 holds the
; previous prize's index, which vanilla's roll avoids repeating from index 2 up.
ChooseChestGamePrize:
    REP #$30
    LDA.b $72
    LDX.w #$001E
.find_chest
    CMP.l ChestGamePositions,X
    BEQ .found_chest
    DEX #2
    BRA .find_chest
.found_chest
    LDA.l !OpenedChestGameChests
    ORA.l ChestGameBits,X
    CMP.w #$FFFF
    BNE .save_opened
    LDA.w #$0000
.save_opened
    STA.l !OpenedChestGameChests
    TXA
    LSR A
    SEP #$30
    CMP.l !ChestGameWinningChest
    BNE .roll_prize
    LDA.b #$40
    BIT.w $0403
    BNE .roll_prize
    TSB.w $0403
    LDX.b #$07
    LDA.b #$2D ; SFX3.2D
    BRA .finish

.roll_prize
    JSL !GetRandomNumber
    AND.b #$07
    TAX
    CPX.b #$02
    BCC .check_item_index
    CPX.b $C8
    BNE .check_item_index
    INC A
    AND.b #$07
    TAX
.check_item_index
    CPX.b #$07
    BNE .play_chest_sound
    LDX.b #$00
.play_chest_sound
    LDA.b #$0E ; SFX3.0E

.finish
    STA.w $012F
    ; Warn again if Link tries to leave after this chest.
    LDA.b #$00
    STA.l !ChestGameWarned
    LDA.l !ChestGamePrizes,X
    STX.b $C8
    STA.b $0C
    STZ.b $0D
    LDA.b #$01
    STA.b $14
    PLB
    SEC
    RTL

; The host enters with $04C4 = $FF before payment or zero after a round.
; Carry set routes the message past the payment prompt.
ChooseChestGameOffer:
    LDY.b #$01
    LDA.w $04C4
    BNE .first_offer
    REP #$20
    LDA.l !OpenedChestGameChests
    SEP #$20
    BEQ .all_open
    LDA.b #!MessageChestGameRetry&$FF
    CLC
    RTL
.all_open
    LDA.b #$61 ; Game's over
    SEC
    RTL
.first_offer
    LDA.w $0403
    AND.b #$40
    BEQ .offer_game
    LDA.b #!MessageChestGameWon&$FF
    CLC
    RTL
.offer_game
    LDA.b #$5E
    CLC
    RTL

; A/X/Y are 8-bit. Paying renews the exit warning, as does opening
; a chest.
StartChestGame:
    LDA.b #$00
    STA.l !ChestGameWarned

    ; Run hi-jacked instructions:
    LDA.b #$02
    STA.w $04C4

    RTL

; A/X/Y are 8-bit. Only the winning receipt uses prize index 7 in this
; room. The receipt animation has already credited any rupees.
PlayReceiptFanfare:
    LDA.b $1B
    BEQ .play
    REP #$20
    LDA.b $A0
    CMP.w #!ChestGameRoom
    SEP #$20
    BNE .play
    LDA.b $C8
    CMP.b #$07
    BEQ .skip
.play
    JSL $8DBB67 ; CalculateLinkSFXPan
    ORA.b #$0F ; SFX3.0F
    STA.w $012F
.skip
    RTL

; A/X/Y are 8-bit. The Chest Game occupies the left half of the supertile
; and the Brewery the right. $04C4 is $FF until the first payment of a visit,
; which also initializes !ChestGameWarned.
CheckChestGameExit:
    REP #$20
    LDA.b $A0
    CMP.w #!ChestGameRoom
    SEP #$20
    BNE .leave
    LDA.b $23
    AND.b #$01
    BNE .leave
    LDA.w $04C4
    BMI .leave
    LDA.w $0403
    AND.b #$40
    ORA.l !ChestGameWarned
    BNE .leave
    INC A
    STA.l !ChestGameWarned
    LDA.b #!MessageChestGameLeave&$FF
    LDY.b #!MessageChestGameLeave>>8
    JML $85E219 ; ShowMessageUnconditional
.leave
    JML $82B6A6 ; HandleEdgeTransitionMovementSouth_Down16

assert pc() <= !free_space_bank_a0_end
