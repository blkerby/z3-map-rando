; Pause-menu layout without Japanese text, mostly following ALTTPR:
; - The selected-item box shows only the icon, centered where the icon and its
;   two-row name were.
; - The "DO" box shows no action text. Boots, gloves, flippers, and Moon Pearl
;   form one row in its middle.
; - The progress window always shows the three pendants above the seven
;   crystals, without a heading.
; - The vanilla bottle selector submenu is kept unchanged.
;
; Menu tilemap addresses are in the WRAM buffer at $1000, 32 words per row.
lorom

!free_space_bank_a0_start = $A08400
!free_space_bank_a0_end = $A08600

!SelectedIcon = $11F2

; DrawEquippedYItem, UpdateBottleMenu, and DrawBottleSubmenu copy the selected
; slot's 2x2 icon (at Y) into the selected-item box. Move it down one row, into
; the box's middle two rows.
macro draw_selected_icon()
    LDA.w $0000,Y
    STA.w !SelectedIcon
    LDA.w $0002,Y
    STA.w !SelectedIcon+$02
    LDA.w $0040,Y
    STA.w !SelectedIcon+$40
    LDA.w $0042,Y
    STA.w !SelectedIcon+$42
endmacro

org $8DEB48
    %draw_selected_icon()
assert pc() == $8DEB60

org $8DE24B
    %draw_selected_icon()
assert pc() == $8DE263

org $8DF07E
    %draw_selected_icon()
assert pc() == $8DF096

; DrawEquippedYItem: skip the item name, which follows the selection ring.
org $8DEBB0
    JMP.w return_draw_equipped_y_item
org $8DECE6
return_draw_equipped_y_item:

; UpdateBottleMenu: skip the bottle name, which follows the bottle cursor.
org $8DE2C1
    BRA +
org $8DE2F1
+

; DrawAbilityText: keep the blank fill of the "DO" box, but skip the action
; text before drawing the box frame.
org $8DE6DB
    BRA +
org $8DE74C
+

; DrawAbilityIcons: skip the glove's replacement "lift" text.
org $8DE7FB
    BRA +
org $8DE817
+

; Draw the ability icons 3 rows higher than vanilla, in the middle of the
; "DO" box: boots, gloves, flippers, and Moon Pearl from left to right.
org $8DE7B9
    LDA.w #$1610 ; gloves
org $8DE7CF
    LDA.w #$1608 ; boots
org $8DE7E5
    LDA.w #$1618 ; flippers
org $8DECEB
    LDA.w #$1620 ; Moon Pearl (DrawMoonPearl)

; DrawProgressWindow chose between vanilla's pendant and crystal windows.
org $8DE9C8
hook_draw_progress_window:
    JSL DrawPendantsAndCrystals
    RTS

org !free_space_bank_a0_start

; Called with 8-bit A/X/Y. Returns with 8-bit A/X/Y, as vanilla's
; DrawProgressWindow does.
DrawPendantsAndCrystals:
    REP #$30

    ; Draw the 10x9-tile window with every pendant and crystal missing.
    LDX.w #$0012
.next_column
    LDA.l ProgressWindow+$00,X
    STA.w $12EA,X
    LDA.l ProgressWindow+$14,X
    STA.w $132A,X
    LDA.l ProgressWindow+$28,X
    STA.w $136A,X
    LDA.l ProgressWindow+$3C,X
    STA.w $13AA,X
    LDA.l ProgressWindow+$50,X
    STA.w $13EA,X
    LDA.l ProgressWindow+$64,X
    STA.w $142A,X
    LDA.l ProgressWindow+$78,X
    STA.w $146A,X
    LDA.l ProgressWindow+$8C,X
    STA.w $14AA,X
    LDA.l ProgressWindow+$A0,X
    STA.w $14EA,X
    DEX
    DEX
    BPL .next_column

    ; Draw each owned pendant's 2x2 icon over its missing icon.
    LDX.w #$000C
.next_pendant
    LDA.l $7EF374
    AND.l PendantIcons+$00,X
    BEQ .pendant_missing
    LDA.l PendantIcons+$02,X
    TAY
    LDA.l PendantIcons+$04,X
    STA.w $0000,Y
    INC A
    STA.w $0002,Y
    INC A
    STA.w $0040,Y
    INC A
    STA.w $0042,Y
.pendant_missing
    TXA
    SEC
    SBC.w #$0006
    TAX
    BPL .next_pendant

    ; Draw each owned crystal's blue 2x1 icon over its missing icon.
    LDX.w #$0018
.next_crystal
    LDA.l $7EF37A
    AND.l CrystalIcons+$00,X
    BEQ .crystal_missing
    LDA.l CrystalIcons+$02,X
    TAY
    LDA.w #$2D44
    STA.w $0000,Y
    LDA.w #$2D45
    STA.w $0002,Y
.crystal_missing
    DEX
    DEX
    DEX
    DEX
    BPL .next_crystal

    SEP #$30
    RTL

; Window rows at menu tilemap $12EA. Missing pendants use vanilla's gray
; pendant icon, and missing crystals use vanilla's gray crystal.
ProgressWindow:
    dw $28FB, $28F9, $28F9, $28F9, $28F9, $28F9, $28F9, $28F9, $28F9, $68FB
    dw $28FC, $24F5, $24F5, $24F5, $313B, $313C, $24F5, $24F5, $24F5, $68FC
    dw $28FC, $24F5, $24F5, $24F5, $313D, $313E, $24F5, $24F5, $24F5, $68FC
    dw $28FC, $24F5, $313B, $313C, $24F5, $24F5, $313B, $313C, $24F5, $68FC
    dw $28FC, $24F5, $313D, $313E, $24F5, $24F5, $313D, $313E, $24F5, $68FC
    dw $28FC, $24F5, $24F5, $24F5, $24F5, $24F5, $24F5, $24F5, $24F5, $68FC
    dw $28FC, $24F5, $3146, $3147, $3146, $3147, $3146, $3147, $24F5, $68FC
    dw $28FC, $3146, $3147, $3146, $3147, $3146, $3147, $3146, $3147, $68FC
    dw $A8FB, $A8F9, $A8F9, $A8F9, $A8F9, $A8F9, $A8F9, $A8F9, $A8F9, $E8FB

; Ownership mask in $7EF374, menu tilemap address, and top-left tilemap word.
; The other three tiles follow it in VRAM.
PendantIcons:
    dw $0001, $13B6, $252B ; Wisdom (red), right
    dw $0002, $13AE, $2D2B ; Power (blue), left
    dw $0004, $1332, $3D2B ; Courage (green), top

; Ownership mask in $7EF37A and menu tilemap address.
; The top row holds crystals 2, 4, and 6; the bottom row holds 1, 3, 5, and 7.
CrystalIcons:
    dw $0002, $14AC ; Crystal 1
    dw $0010, $146E ; Crystal 2
    dw $0040, $14B0 ; Crystal 3
    dw $0020, $1472 ; Crystal 4
    dw $0004, $14B4 ; Crystal 5
    dw $0001, $1476 ; Crystal 6
    dw $0008, $14B8 ; Crystal 7

assert pc() <= !free_space_bank_a0_end
