; Move one cell per press while retaining the owned-item search on entry.
lorom
incsrc "symbols.inc"

!free_space_bank_8d_start_1 = $8DE81A
!free_space_bank_8d_end_1 = $8DE87A
!free_space_bank_8d_start_2 = $8DE902
!free_space_bank_8d_end_2 = $8DE922

!OpeningSlot = $7ECCA0
!OpeningSelection = $7ECCA1

org $8DDDAB
hook_initialize_inventory_cursor:
    JSR SaveEquippedItem

; Each vertical step has already moved five slots. Return before the
; ownership check would repeat the step.
org $8DDEFA
hook_move_inventory_up:
    RTS

org $8DDF0F
hook_move_inventory_down:
    RTS

org $8DDF26
hook_close_inventory_on_selection:
    JSR RestoreItemIfEmpty

org $8DDF65
hook_move_inventory_left:
    JSR MoveLeft

org $8DDF70
hook_move_inventory_right:
    JSR MoveRight

; The caller compares A with $10 to enter the bottle submenu.
org $8DDF93
hook_select_bottle_slot:
    JSR GetMenuSlot

org $8DE100
hook_leave_bottles_left:
    JSR MoveLeft

org $8DE10B
hook_leave_bottles_right:
    JSR MoveRight

org !free_space_bank_8d_start_1

; All three callers use 8-bit A/X/Y and DB=$8D. SearchForEquippedItem
; initializes X. Keep the selector too for slots that can change in-menu.
SaveEquippedItem:
    LDA.w $0202
    STA.l !OpeningSlot
    BEQ .search
    TAX
    LDA.l $7EF33F,X
    STA.l !OpeningSelection
.search
    JMP.w $E399                ; Run hi-jacked instruction

; Both menu modes pass here before UpdateHUD maps $0202 to $0303.
; A holds the closing state. The caller loads the sound ID next.
RestoreItemIfEmpty:
    STA.w $0200                ; Run hi-jacked instruction
    PHX
    JSR.w $DEB0                ; CheckForHavingItem
    BCS .done
    LDA.l !OpeningSlot
    STA.w $0202
    CMP.b #$05                 ; Mushroom/Powder
    BEQ .restore
    CMP.b #$0D                 ; Shovel/Ocarina
    BEQ .restore
    CMP.b #$10                 ; Bottle
    BNE .done
.restore
    TAX
    LDA.l !OpeningSelection
    STA.l $7EF33F,X
.done
    PLX
    RTS

; With no bottles, leave the cursor on the empty cell in the main grid.
GetMenuSlot:
    LDA.w $0202                ; Run hi-jacked instruction
    CMP.b #$10
    BNE .done
    LDA.l $7EF34F
    BEQ .done
    LDA.b #$10
.done
    RTS

assert pc() <= !free_space_bank_8d_end_1

org !free_space_bank_8d_start_2

; Only horizontal input uses these tables. Vertical movement and the initial
; owned-item search still use the vanilla steps through all twenty slots.
MoveLeft:
    PHX
    LDX.w $0202
    LDA.l !MenuLeft,X
    BRA SetMenuSlot

MoveRight:
    PHX
    LDX.w $0202
    LDA.l !MenuRight,X
SetMenuSlot:
    PLX
    STA.w $0202
    RTS

assert pc() <= !free_space_bank_8d_end_2
