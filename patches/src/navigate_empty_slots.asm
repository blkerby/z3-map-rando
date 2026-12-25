; Remember empty selections outside $0202 so gameplay sees no equipped item.
lorom
incsrc "symbols.inc"

!free_space_bank_8d_start_1 = $8DE81A
!free_space_bank_8d_end_1 = $8DE87A
!free_space_bank_8d_start_2 = $8DE902
!free_space_bank_8d_end_2 = $8DE922

org $8DDE2D
hook_restore_inventory_cursor:
    JSR RestoreCursor
    BRA return_draw_inventory_cursor
org $8DDE35
return_draw_inventory_cursor:

org $8DDE38
hook_draw_inventory_bottles:
    JSR GetMenuSlot

org $8DDE88
hook_enter_inventory_selection:
    BRA return_draw_selection
org $8DDE90
return_draw_selection:

org $8DDE98
hook_enter_inventory_bottles:
    JSR GetMenuSlot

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
    JSR CloseInventory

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

org $8DE3A8
hook_search_inventory:
    JMP ResolveSelection
org $8DE3AC
return_clear_selection:
org $8DE3B6
return_search_owned_items:

org !free_space_bank_8d_start_1

; SearchForEquippedItem enters with 8-bit registers and the OR of all
; inventory bytes in A. Resume normal selection when the remembered item
; arrives, or after quickswap equips an owned item. If the equipped item was
; used up, remember its slot instead of moving to another item.
ResolveSelection:
    CMP.b #$00                 ; Run hi-jacked instruction
    BNE .items
    STA.l !EmptySlot
    JMP return_clear_selection
.items
    LDA.l !EmptySlot
    BEQ .search
    LDX.w $0202
    BNE .clear
    TAX
    LDA.l $7EF33F,X
    BEQ .done
    STX.w $0202
.clear
    LDA.b #$00
    STA.l !EmptySlot
.search
    LDA.w $0202
    BNE KeepSelection
    JMP return_search_owned_items
.done
    RTS

; Both pause speeds commit $0202 before drawing the HUD. The caller
; loads the sound ID next and has no live indices.
CloseInventory:
    STA.w $0200                ; Run hi-jacked instruction
; Entered by fallthrough from CloseInventory.
KeepSelection:
    JSR.w $DEB0                ; CheckForHavingItem
    BCS .done
    TXA
    JSL !SelectEmptySlot
.done
    RTS

; While paused the cursor owns $0202. Clear the remembered slot here
; since closing through the bottle submenu bypasses CloseInventory.
RestoreCursor:
    LDA.l !EmptySlot
    BEQ .done
    STA.w $0202
    LDA.b #$00
    STA.l !EmptySlot
.done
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
; Entered by fallthrough from MoveRight.
SetMenuSlot:
    PLX
    STA.w $0202
    RTS

assert pc() <= !free_space_bank_8d_end_2
