; Track item ownership independently of the pause-menu selection and ammunition,
; keep shield receipts from lowering the held shield, and select the first
; bottle when it is received.
lorom
incsrc "symbols.inc"

!free_space_bank_a0_start = $A09900
!free_space_bank_a0_end = $A09A00

org $898635
hook_receive_inventory_item:
    JML GrantTrackedInventoryItem
org $89863C
return_receive_inventory_item:

org $86D178
hook_return_stolen_shield:
    JSL ReturnStolenShield
    RTS

org $88D395
hook_activate_ocarina:
    JSL ActivateTrackedOcarina
    NOP #2

org $85E4D7
hook_give_mushroom:
    JSL GiveTrackedMushroom
    NOP #2

org $89894C
hook_receive_bottle:
    JSL SelectFirstBottle

; Unused Mushroom entry of the vanilla bottle icons, which !GivenMushroom
; selects, in the gray palette 4.
org $8DF779
    dw $3044,$3045,$3046,$3047

org !free_space_bank_a0_start

; A/X/Y are 8-bit, DB is the receipt-table bank, Y is the receipt, and
; $00-$02 is its destination.
; Preserve X/Y/DB and scratch RAM; only the vanilla inventory write uses $00.
GrantTrackedInventoryItem:
    CPY.b #$0C
    BNE +
    LDA.b #$80
    BRA .track
+   CPY.b #$2A
    BNE +
    LDA.b #$40
    BRA .track
+   CPY.b #$29
    BNE +
    LDA.b #$28
    BRA .track
+   CPY.b #$0D
    BNE +
    LDA.b #$10
    BRA .track
+   CPY.b #$13
    BNE +
    LDA.b #$04
    BRA .track
+   CPY.b #$14
    BNE +
    LDA.l !InventoryTracking
    BIT.b #$01
    BNE .active_ocarina
    LDA.b #$02
    BRA .track
+   CPY.b #$4A
    BNE .grant
    LDA.l !InventoryTracking
    AND.b #$FC
    ORA.b #$01
    STA.l !InventoryTracking
.active_ocarina
    LDA.b #$03
    STA.b [$00]
    JML return_receive_inventory_item
.track
    ORA.l !InventoryTracking
    STA.l !InventoryTracking
.grant
    CPY.b #$0B
    BEQ .bow
    CPY.b #$3A
    BEQ .bow
    CPY.b #$3B
    BNE .write
    LDA.b #$C0
    BRA .track_bow
.bow
    LDA.b #$80
.track_bow
    ORA.l !BowTracking
    STA.l !BowTracking
.write
    ; Run hi-jacked instructions:
    LDA.w !ItemReceiptValues,Y
    BMI .done

    ; A progressive shield's tier follows !HighestShield, which can be below a
    ; bought shield; never lower the held shield.
    CPY.b #$04
    BCC .store
    CPY.b #$07
    BCS .store
    CMP.b [$00]
    BCC .done
.store
    STA.b [$00]
.done
    JML return_receive_inventory_item

; A is 8-bit and X is the Pikit's slot. Return its stolen shield without
; lowering one received while it was held. Preserve X/Y/DB and scratch RAM.
ReturnStolenShield:
    LDA.w $0E30,X
    CMP.l $7EF35A
    BCC .done
    STA.l $7EF35A
.done
    RTL

; Both event hooks use 8-bit A and preserve X/Y/DB and scratch RAM.
ActivateTrackedOcarina:
    LDA.l !InventoryTracking
    AND.b #$FC
    ORA.b #$01
    STA.l !InventoryTracking

    ; Run hi-jacked instructions:
    LDA.b #$03
    STA.l $7EF34C

    RTL

; Select Powder if owned, otherwise the given Mushroom.
GiveTrackedMushroom:
    LDA.l !InventoryTracking
    AND.b #$DF
    STA.l !InventoryTracking
    AND.b #$10
    BEQ .no_powder
    LDA.b #$02
    BRA .select
.no_powder
    LDA.b #!GivenMushroom
.select
    STA.l $7EF344
    RTL

; A is 8-bit and holds the new bottle's contents, X its 8-bit slot. A is free
; afterward. Select the first bottle on receipt so the pause menu and Grid
; show it before the pause menu's own selection runs.
SelectFirstBottle:
    STA.l $7EF35C,X            ; Run hi-jacked instruction
    LDA.l $7EF34F
    BNE .done
    TXA
    INC
    STA.l $7EF34F
.done
    RTL

assert pc() <= !free_space_bank_a0_end
