; The normal input locks and interface dispatcher still own the pause.
lorom

!free_space_bank_8d_start = $8DF1C9
!free_space_bank_8d_end = $8DF649

org $8287F4
hook_open_dungeon_inventory:
    JSL OpenInventory
    NOP

org $82A44A
hook_open_overworld_inventory:
    JSL OpenInventory
    NOP

org $8DDD2D
hook_handle_inventory:
    JSR HandleInventory

org !free_space_bank_8d_start

; Both player-control paths enter with A/X/Y 8-bit, scratch $00-$0F
; available and no live indices. Return the interface number in A.
OpenInventory:
    PHB
    PHK
    PLB
    STZ.w $0200
    JSR.w $DD5A                ; Clear and play the opening sound.
    JSR.w $DDAB                ; Draw the inventory.
    INC.w $0200
    STZ.b $BD
    LDA.b $F4
    PHA
    STZ.b $F4                  ; An empty inventory closes on any input.
    JSR.w $DE6E
    PLA
    STA.b $F4
    REP #$20
    LDA.w #$FF18
    STA.b $EA
    SEP #$20
    PLB
    JSR QueueInventoryScreen
    RTL

; Both transitions own the full $1000 buffer. Skip the normal graphics
; and compact HUD transfers for this VBlank. Return interface $01 in A.
QueueInventoryScreen:
    LDA.b #$22
    STA.w $0116
    LDA.b #$01
    STA.b $17
    STA.w $0710
    RTS

HandleInventory:
    JSR.w $DD36                ; Run hi-jacked instruction
    LDA.w $0200
    CMP.b #$07
    BEQ .open_bottles
    CMP.b #$0B
    BEQ .leave_bottles
    CMP.b #$05
    BNE .done
    JSR.w $DFAF                ; Commit the equipped item.
    STZ.b $EA
    STZ.b $EB
    JSR.w $DFC8                ; Rebuild the HUD and return to gameplay.

    ; Replace the entire menu, including any queued bottle redraw.
    ; The dispatcher has no live indices. Preserve DB across MVN.
    REP #$30
    LDA.w #$207F
    LDX.w #$01FE
.clear
    STA.w $1000,X
    STA.w $1200,X
    STA.w $1400,X
    STA.w $1600,X
    DEX
    DEX
    BPL .clear
    PHB
    LDA.w #$0149
    LDX.w #$C700
    LDY.w #$1080               ; HUD starts at row 2.
    MVN $7E,$7E
    PLB
    SEP #$30
    JMP QueueInventoryScreen
.done
    RTS

; The grid already queued the menu upload. Draw the full panel just as
; when opening the inventory with a bottle equipped. DB=$8D, A/X/Y are
; 8-bit and the dispatcher has no live indices or $00-$0F scratch.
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

; Shorten the opening and closing sweeps (SFX3.11 and SFX3.12) to suit the
; instant transitions. The bomb shop guy's breathing shares these sounds.
org $9A9501
    db $12                     ; SFX3.11 sweep duration
org $9A9506
    db $10                     ; SFX3.11 sweep slide length
org $9A9508
    db $04                     ; SFX3.11 tail duration
org $9A950B
    db $03                     ; SFX3.11 tail slide length

org $9A9510
    db $12                     ; SFX3.12 sweep duration
org $9A9515
    db $10                     ; SFX3.12 sweep slide length
org $9A9517
    db $04                     ; SFX3.12 tail duration
org $9A951A
    db $03                     ; SFX3.12 tail slide length
