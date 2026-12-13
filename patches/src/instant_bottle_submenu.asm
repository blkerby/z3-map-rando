; Open and leave the bottle submenu in the same frame that the item menu
; requests it, without the vanilla panel animations.
lorom

!free_space_bank_8d_start = $8DF2C9
!free_space_bank_8d_end = $8DF3C9

org $8DDD36
hook_run_item_menu_state:
    JMP HandleBottleTransitions

org !free_space_bank_8d_start

; Module0E_01_ItemMenu enters with DB=$8D, A/X/Y 8-bit, no live indices
; and $00-$0F scratch available. $DD39 dispatches on $0200 through
; JumpTableLocal, so the state handler returns here.
HandleBottleTransitions:
    INC.w $0206                ; Run hi-jacked instruction
    JSR.w $DD39
    LDA.w $0200
    CMP.b #$07
    BEQ .open_bottles
    CMP.b #$0B
    BEQ .leave_bottles
    RTS

; The grid already queued the menu upload. Draw the full panel just as
; when opening the inventory with a bottle equipped.
.open_bottles
    STZ.b $BD                  ; Don't carry the grid's input lock through the submenu.
    LDA.b #$0A
    STA.w $0200
    LDA.b #$01
    JSR.w $E3C8                ; GetPaletteMask
    JMP.w $EF67                ; DrawBottleSubmenu

.leave_bottles
    LDA.w $0202
    CMP.b #$10                 ; Only bottles owned and empty slots skipped.
    BEQ .open_bottles

    ; BottleMenu_RestoreMenu redraws both windows and queues the upload.
    ; Clear the one row between them that neither window covers.
    REP #$20
    LDX.b #$12
    LDA.w #$207F
.clear_gap
    STA.w $152A,X
    DEX
    DEX
    BPL .clear_gap
    SEP #$20
    JMP.w $E346                ; BottleMenu_RestoreMenu

assert pc() <= !free_space_bank_8d_end
