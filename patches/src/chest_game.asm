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
!OpenedChestGameChests = $7EF403
!MessageChestGameWon = $0192
!RoomDrawObjectData = $809B52
!GetRandomNumber = $8DBA71
; Vanilla prize receipts by index. The patcher writes the location's item at
; index 7, in place of the Heart Piece.
!ChestGamePrizes = $81EDA1

; Room drawing dispatches object $275 (minigame chest) through this table entry.
org $8186DA
    dw hook_draw_minigame_chest

; OpenMiniGameChest has 8-bit A/X/Y and DB = $80, with $72 holding the opened
; chest's tilemap offset. The Village of Outcasts game chooses its prize here.
org $81EE94
hook_choose_chest_game_prize:
    JML ChooseChestGamePrize

; ChestGameGuy_OfferGame has 8-bit A/X/Y. ShowSolicitedMessage takes the
; message ID's low byte in A and its high byte in Y.
org $9EEFBB
hook_offer_chest_game:
    JSL ChooseChestGameOffer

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
    LDA.l !ChestGamePrizes,X
    STX.b $C8
    STA.b $0C
    STZ.b $0D
    LDA.b #$01
    STA.b $14
    PLB
    SEC
    RTL

; Entry is A8/Y8. Return the offer's message ID, acknowledging a collected item.
ChooseChestGameOffer:
    LDA.w $0403
    AND.b #$40
    BEQ .offer_game
    LDA.b #!MessageChestGameWon&$FF
    LDY.b #!MessageChestGameWon>>8
    RTL
.offer_game
    ; Run hi-jacked instructions:
    LDA.b #$5E
    LDY.b #$01

    RTL

assert pc() <= !free_space_bank_a0_end
