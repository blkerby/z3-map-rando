; ALTTPR-compatible ammo capacity: $7EF370/$7EF371 hold the bomb/arrow
; capacities directly instead of indexes into the vanilla CapacityUpgrades
; tables. Starting capacities and pickup sizes come from the seed settings.
lorom
incsrc "symbols.inc"

!free_space_bank_a0_start = $A0FB00
!free_space_bank_a0_end = $A0FC00

!MaxCapacity = 99

!RefreshItemIcon = $8DDB7F

; HUD refill compares current ammo against the capacity byte directly.
org $8DDC27
hook_refill_bomb:
    JSL RefillBomb
    BRA return_refill_bomb
org $8DDC3A
return_refill_bomb:

org $8DDC49
hook_check_arrow_refill_capacity:
    LDA.l $7EF377
    CMP.l $7EF371
    BRA return_check_arrow_refill_capacity
org $8DDC55
return_check_arrow_refill_capacity:

; Shop purchases compare the loaded capacity byte against current ammo.
org $9EE19D
hook_check_bomb_shop_capacity:
    BRA return_check_bomb_shop_capacity
org $9EE1A4
return_check_bomb_shop_capacity:

org $9EF2B6
hook_check_shop_arrow_capacity:
    BRA return_check_shop_arrow_capacity
org $9EF2BD
return_check_shop_arrow_capacity:

org $9EF2F7
hook_check_shop_bomb_capacity:
    BRA return_check_shop_bomb_capacity
org $9EF2FE
return_check_shop_bomb_capacity:

org !free_space_bank_a0_start

; Entry is A8/X8/Y8 with receipt $51 (bombs) or $53 (arrows) in Y.
; Raise the capacity and queue the same amount of ammo. Preserve X/Y/DB.
UpgradeCapacity:
assert UpgradeCapacity == !UpgradeCapacity
    PHX
    ; Bit 1 of the receipt selects the bomb or arrow byte of each pair.
    TYA
    AND.b #$02
    LSR A
    TAX
    LDA.l $7EF370,X
    CLC
    ADC.l CapacityUpgradeSizes,X
    CMP.b #!MaxCapacity+1
    BCC .store
    LDA.b #!MaxCapacity
.store
    STA.l $7EF370,X
    LDA.l $7EF375,X
    CLC
    ADC.l CapacityUpgradeSizes,X
    STA.l $7EF375,X
    PLX
    RTL

; Called from the HUD refill after taking one bomb from the refill queue, with
; A8/X8/Y8 and DB=$8D. When bombs go from none to some, refresh the item icon
; so bombs become equipped if no other Y item is.
RefillBomb:
    LDA.l $7EF343
    CMP.l $7EF370
    BEQ .done
    INC A
    STA.l $7EF343
    DEC A
    BNE .done
    JSL !RefreshItemIcon
.done
    RTL

assert pc() <= !CapacityUpgradeSizes
org !CapacityUpgradeSizes
CapacityUpgradeSizes:
assert CapacityUpgradeSizes == !CapacityUpgradeSizes
    skip 2

assert pc() <= !free_space_bank_a0_end
