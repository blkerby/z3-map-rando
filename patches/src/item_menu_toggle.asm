; Switch between owned items in vanilla shared menu slots with the Y button.
; While the menu cursor is on such a slot, a Y badge replaces the top-right
; corner of the blinking selection ring.
lorom
incsrc "symbols.inc"

!free_space_bank_a0_start = $A0F060
!free_space_bank_a0_end = $A0F200

; LoadDefaultGraphics decompresses each common UI sheet here, then copies it to
; the current VRAM address. Sheet $69 holds BG3 tiles $100-$17F. Its Katakana
; tiles were used only by the menu's item names, which item_menu_layout.asm
; removes, so Katakana tile $150 receives the badge.
!SheetBuffer = $7F4000
!BadgeSheet = $69
!BadgeTileOffset = $0500
!SheetSize = $0800
!DecompressSpriteLow = $80E7A6
!LoadDefaultGraphicsRtl = $80E37A

org $8087EB
hook_initialize_inventory_cursor:
    JSL InitializeInventoryCursor

; LoadDefaultGraphics: replace the upload of sheet $69.
org $80E374
hook_upload_menu_sheet:
    JSL UploadBadgeSheet
    NOP
assert pc() == $80E379

; DrawEquippedYItem draws the selection ring's corners while the ring blinks
; on. Replace the top-right corner's write.
org $8DEB9E
hook_draw_selection_ring_corner:
    JSL DrawSelectionRingTopRight
    NOP
    NOP
assert pc() == $8DEBA4

org $8DDF38
hook_select_inventory_item:
    JML ToggleInventoryItem
org $8DDF3E
return_delete_inventory_item:
org $8DDF49
return_move_inventory_cursor:
org $8DDF88
return_draw_inventory_items:

org !free_space_bank_a0_start

; Given a slot in A, return the alternative selector with carry set.
; Grid can preview the choice without changing the live inventory.
GetSharedItem:
    assert GetSharedItem == !GetSharedItem
    CMP.b #$05
    BNE .ocarina
    LDA.l !InventoryTracking
    AND.b #$30
    CMP.b #$30
    BNE .unchanged
    LDA.l $7EF344
    EOR.b #$03
    BRA .changed
.ocarina
    CMP.b #$0D
    BNE .other
    ; A paused digging animation must finish with the shovel still selected.
    LDA.w $037A
    CMP.b #$01
    BEQ .unchanged
    LDA.l !InventoryTracking
    BIT.b #$04
    BEQ .unchanged
    AND.b #$03
    BEQ .unchanged
    LDA.l $7EF34C
    CMP.b #$01
    BNE .shovel
    LDA.l !InventoryTracking
    AND.b #$01
    BEQ .inactive
    LDA.b #$03
    BRA .changed
.inactive
    LDA.b #$02
    BRA .changed
.shovel
    LDA.b #$01
.changed
    SEC
    RTL
.unchanged
    LDA.b #$00
.other
    CLC
    RTL

; A is 16-bit zero during startup. Clear both cursor bytes before file load.
InitializeInventoryCursor:
    STA.l $701FFE              ; Run hi-jacked instruction
    STA.l !EmptySlot
    RTL

; A8 holds the cursor slot. No handler runs for item zero, so an idle
; Y-use flag (e.g. after failed Somaria) would otherwise persist indefinitely.
; Leave active animations to finish through $0304.
assert pc() <= !SelectEmptySlot
org !SelectEmptySlot
SelectEmptySlot:
    assert SelectEmptySlot == !SelectEmptySlot
    STA.l !EmptySlot
    STZ.w $0202

    ; UpdateHUDBuffer skips item zero. Blank the four icon tiles before
    ; the scrolling pause menu streams the HUD rows back into view.
    REP #$20
    LDA.w #$207F
    STA.l $7EC748
    STA.l $7EC74A
    STA.l $7EC788
    STA.l $7EC78A
    SEP #$20

    LDA.w $0301
    ORA.w $037A
    BNE .done
    LDA.b #$40
    TRB.b $3A
.done
    RTL

; A8 holds the new Shovel/Flute selector. Both use ID $08, so changing
; to Shovel bypasses HandleYItem's normal Flute cooldown cleanup.
assert pc() <= !SelectShovelOrFlute
org !SelectShovelOrFlute
SelectShovelOrFlute:
    assert SelectShovelOrFlute == !SelectShovelOrFlute
    STA.l $7EF34C
    CMP.b #$01
    BNE .done
    LDA.w $0304
    CMP.b #$08
    BNE .restore
    LDA.b #$40
    TRB.b $3A
.restore
    LDA.b #$01
.done
    RTL

assert pc() <= !ToggleSharedItem
org !ToggleSharedItem

; Menu Y and gameplay L+R share the same ownership and digging checks.
; A/X/Y are 8-bit. Only A and flags change. Return carry set on a switch,
; Z set for a shared slot that cannot switch, both clear for other slots.
ToggleSharedItem:
    assert ToggleSharedItem == !ToggleSharedItem
    LDA.w $0202
    JSL GetSharedItem
    BCC .done
    PHX
    LDX.w $0202
    CPX.b #$0D
    BNE .powder
    JSL !SelectShovelOrFlute
    BRA .selected
.powder
    STA.l $7EF344
.selected
    PLX
    SEC
    ORA.b #$00                 ; Return Z from the new selector, not X.
.done
    RTL

; The menu uses 8-bit A/X/Y. Preserve X/Y, DB, and the old cursor in $00.
ToggleInventoryItem:
    LDA.b $F4
    AND.b #$40
    BEQ .vanilla
    JSL ToggleSharedItem
    BEQ .draw
    BCC .vanilla
    LDA.b #$10
    STA.w $0207
    LDA.b #$20
    STA.w $012F
.draw
    JML return_draw_inventory_items
.vanilla
    ; Run hi-jacked instructions:
    LDA.b $F7
    AND.b #$10
    BEQ .move

    JML return_delete_inventory_item
.move
    JML return_move_inventory_cursor

; Called with 16-bit A/X/Y, A = the ring's top-left corner tilemap word, and
; Y = the selected slot's menu tilemap address. Must return the top-right
; corner word in A for the remaining corners.
DrawSelectionRingTopRight:
    ORA.w #$4000                ; Run hi-jacked instruction
    PHA

    LDA.w $0202
    AND.w #$00FF
    CMP.w #$0005
    BNE .ocarina
    LDA.l !InventoryTracking
    AND.w #$0030
    CMP.w #$0030
    BEQ .badge
    BRA .corner
.ocarina
    CMP.w #$000D
    BNE .corner
    LDA.l !InventoryTracking
    BIT.w #$0004
    BEQ .corner
    AND.w #$0003
    BEQ .corner
.badge
    LDA.w #!TileYBadge
    BRA .draw
.corner
    LDA.b $01,S
.draw
    ; Hi-jacked store. As in vanilla, the bank wrap addresses the corner at Y-$3C.
    STA.w $FFC4,Y
    PLA
    RTL

; Entry is A8/X8/Y8 with DB = $80, as for DecompressAndCopyManually.
UploadBadgeSheet:
    LDY.b #!BadgeSheet          ; Run hi-jacked instruction

    ; The decompressor returns with RTS, so enter it with a stacked return to
    ; LoadDefaultGraphics's RTL, which returns here.
    PHK
    PEA.w .decompressed-1
    PEA.w !LoadDefaultGraphicsRtl-1
    JML !DecompressSpriteLow

.decompressed
    REP #$30

    LDX.w #$000E
.copy_badge_row
    LDA.l YBadgeTile,X
    STA.l !SheetBuffer+!BadgeTileOffset,X
    DEX
    DEX
    BPL .copy_badge_row

    ; Copy the sheet to VRAM, as DecompressAndCopyManually does.
    LDX.w #$0000
.next_word
    LDA.l !SheetBuffer,X
    STA.w $2118
    INX
    INX
    CPX.w #!SheetSize
    BNE .next_word

    SEP #$30
    RTL

YBadgeTile:
    incsrc "y_badge_graphics.inc"

assert pc() <= !free_space_bank_a0_end
