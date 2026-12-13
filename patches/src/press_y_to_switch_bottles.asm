; Keep the bottle panel open while the main grid owns cursor movement.
lorom
incsrc "symbols.inc"

!free_space_bank_8d_start = $8DE87A
!free_space_bank_8d_end = $8DE8DA

org $8DDD54
hook_bottle_menu:
    dw HandleBottleMenu

; Use the forward search even if Up is pressed with Y.
org $8DE13D
hook_bottle_cycle:
    BRA return_bottle_cycle
org $8DE153
return_bottle_cycle:

org $8DEBA4
hook_bottle_selection_ring:
    JSR DrawBottleBadge

org !free_space_bank_8d_start

; The bank $8D dispatcher enters with 8-bit A/X/Y and no live scratch.
; ItemMenu_YItemSelection handles Start, the input lock, both movement
; settings and the grid redraw. It requests state $07 on the bottle slot.
HandleBottleMenu:
    JSR.w $DF15
    LDA.w $0200
    CMP.b #$05
    BEQ .done
    CMP.b #$07
    BEQ .stay

    ; Leaving the slot keeps state $0A until we start closing the panel.
    INC.w $0200
    STZ.w $0205
.done
    RTS

.stay
    LDA.b #$0A
    STA.w $0200
    LDA.b $F4
    BIT.b #$40
    BEQ .draw
    JSR.w $E134                ; Skip missing bottles, wrap and play the move sound.
.draw
    JMP.w $E17F                ; UpdateBottleMenu draws the selected bottle.

; The shared ring renderer has drawn the top-right corner. Y points at
; the 2x2 icon, A holds the corner word, and A/X/Y are 16-bit.
DrawBottleBadge:
    CPY.w #$1408
    BNE .done
    PHA
    PHX
    PHY
    LDX.w #$0003
    LDY.w #$0002
.count
    LDA.l $7EF35C,X
    AND.w #$00FF
    BEQ .next
    DEY
    BEQ .badge
.next
    DEX
    BPL .count
    BRA .restore
.badge
    LDA.w #!TileYBadge
    STA.w $13CC                ; Bottle icon + two columns and one row up.
.restore
    PLY
    PLX
    PLA
.done
    ORA.w #$8000               ; Run hi-jacked instruction
    RTS

assert pc() <= !free_space_bank_8d_end
