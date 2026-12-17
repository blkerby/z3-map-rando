; ALTTPR controls and hook locations (github.com/KatDevsGames/z3randomizer,
; quickswap.asm and hooks.asm). Start and the normal menu locks take priority.
lorom
incsrc "symbols.inc"

!free_space_bank_a0_start = $A0FF00
!free_space_bank_a0_end = $A10000

!PendingShoulder = $7ECC9F
!RefreshItemIcon = $8DDB7F

org $8287FB
hook_underworld_map_input:
    JSL HandleQuickswap

org $82A451
hook_overworld_map_input:
    JSL HandleQuickswap

org !free_space_bank_a0_start

; Both callers use 8-bit A/X/Y. The player-control dispatcher has no live
; direct-page scratch across the interface checks. RefreshItemIcon uses
; $00-$0F, restores DB and updates both $0303 and the HUD from $0202.
HandleQuickswap:
    LDA.b $F6
    AND.b #$30
    BNE .swap
    JMP .map
.swap
    PHX
    LDX.w $0202
    BNE .equipped
    CMP.b #$30                 ; Nothing to toggle on a blank slot.
    BEQ .restore
    LDA.l !EmptySlot
    TAX
    BEQ .restore
.equipped
    PHY
    CMP.b #$30
    BEQ .together

    ; A staggered L+R undoes the first step by moving in the opposite
    ; direction. Further taps while holding one button stay on this slot.
    LDA.b $F2
    AND.b #$30
    CMP.b #$30
    BNE .single
    LDA.l !PendingShoulder
    BEQ .together
    BRA .step
.single
    STA.l !PendingShoulder
.step
    LDY.b #$14
.search
    LDA.b $F6
    BIT.b #$10
    BEQ .previous
.next
    CPX.b #$14
    BNE .advance
    LDX.b #$00
.advance
    INX
    BRA .check
.previous
    DEX
    BNE .check
    LDX.b #$14
.check
    LDA.l $7EF33F,X
    BNE .equip
    DEY
    BNE .search
    BRA .done

.equip
    STX.w $0202
    LDA.b $F2
    AND.b #$30
    CMP.b #$30
    BNE .refresh
.together
    LDA.b #$00
    STA.l !PendingShoulder
    CPX.b #$10
    BEQ .bottle
    JSL !ToggleSharedItem
    BRA .refresh

.bottle
    ; Bottles are contiguous. Wrap at the first unused slot or after #4.
    LDA.l $7EF34F
    AND.b #$03
    TAX
    INX
    LDA.l $7EF35B,X
    BNE .found
    LDX.b #$01
.found
    TXA
    STA.l $7EF34F

.refresh
    LDA.b #$20
    STA.w $012F
    JSL !RefreshItemIcon
.done
    PLY
.restore
    PLX
.map
    ; Run hi-jacked instructions:
    LDA.b $F6
    AND.b #$40

    RTL

assert pc() <= !free_space_bank_a0_end
