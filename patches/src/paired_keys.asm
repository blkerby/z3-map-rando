; The patcher gives each modeled door a bit in the save file. Chest records
; and loose-key rooms name that bit, as do both native faces of a locked door.
; The HUD replaces the vanilla key counter with a 3x3-minus-bottom-right grid
; showing each dungeon's small keys in paired_keys.json order.
lorom
incsrc "symbols.inc"

!free_space_bank_a0_start = $A0B930
!free_space_bank_a0_end = $A0BC00
!OwnedKeys = $7EF390
!SpentKeys = $7EF398

; LoadDefaultGraphics decompresses each common UI sheet here, then copies it to
; the current VRAM address. Sheet $6A holds BG3 tiles $00-$7F, including the
; vanilla key tile $71; unused Hiragana slots $15-$17 receive the color-2 key,
; uncollected 2x2 dot, and spent checkmark tiles.
!SheetBuffer = $7F4000
!KeySheet = $6A
!VanillaKeyTileOffset = $0710
!KeyColor2TileOffset = $0150
!KeyDotTileOffset = $0160
!KeyCheckTileOffset = $0170
!SheetSize = $0800
!DecompressSpriteLow = $80E7A6
!LoadDefaultGraphicsRtl = $80E37A

!TileBlank = $207F
!TileKeyDot = $2816
!TileKeyCheck = $2817

; LoadDefaultGraphics: replace the upload of sheet $6A.
org $80E36A
hook_upload_key_sheet:
    JSL UploadKeySheet
    NOP
assert pc() == $80E36F

org $81EC07
hook_open_key_chest:
    JSL ReadChestItem

; Both loose-key paths have just incremented the HUD count in A8.
org $86D192
hook_collect_loose_key:
    JSL CollectLooseKey
org $85FC83
hook_collect_torch_key:
    JSL CollectLooseKey

org $81CF59
hook_unlock_small_key_door:
    JML CheckPairedKey
org $81CF19
return_check_big_key:
org $81CF6B
return_unlock_door:
org $81CF41
return_leave_door_locked:
org $81CF36
return_display_missing_key:

; Shift floor indicator and HUD timer right 1 tile to stay under the hearts.
org $8AFD48
    STA.l $7EC7F4
org $8AFD4D
    STA.l $7EC836
org $8AFD52
    STA.l $7EC834
org $8AFD59
    STA.l $7EC7F6
org $8AFD9F
    STA.l $7EC7F4,X
org $8AFDA6
    STA.l $7EC834,X
org $8AFDB5
    STA.l $7EC7F4
org $8AFDB9
    STA.l $7EC834
org $8AFDBD
    STA.l $7EC7F6
org $8AFDC1
    STA.l $7EC836
org $8AFE25
    STA.l $7EC7F4,X
org $8AFE2C
    STA.l $7EC834,X

; Shift the HUD hearts right 1 tile and everything left of keys left 1 tile.
org $8DF151
    LDA.b #$7EC76A>>0

; Silver arrow icon.
org $8DFB2B
    STA.l $7EC71C
org $8DFB31
    STA.l $7EC71D
org $8DFB37
    STA.l $7EC71E
org $8DFB3D
    STA.l $7EC71F

; Equipped item box icon.
org $8DFB94
    STA.l $7EC748
org $8DFB9C
    STA.l $7EC74A
org $8DFBA4
    STA.l $7EC788
org $8DFBAC
    STA.l $7EC78A

; Full and current heart bases.
org $8DFBC2
    LDA.b #$7EC76A>>0
org $8DFBEE
    LDA.b #$7EC76A>>0

; Half-magic 1/2 label and magic gauge.
org $8DFC3A
    STA.l $7EC702
org $8DFC41
    STA.l $7EC704
org $8DFC48
    STA.l $7EC706
org $8DFC5E
    STA.l $7EC744
org $8DFC65
    STA.l $7EC784
org $8DFC6C
    STA.l $7EC7C4
org $8DFC73
    STA.l $7EC804

; Rupee, bomb, and arrow digits.
org $8DFC88
    STA.l $7EC74E
org $8DFC94
    STA.l $7EC750
org $8DFCA0
    STA.l $7EC752
org $8DFCB8
    STA.l $7EC756
org $8DFCC4
    STA.l $7EC758
org $8DFCDC
    STA.l $7EC75C
org $8DFCE8
    STA.l $7EC75E

; Replace the vanilla key counter in UpdateHUDBuffer with the 8-slot key grid.
org $8DFCEC
hook_draw_hud_keys:
    JSL DrawHUDKeys
    SEP #$30
    RTS

; Shifted HUDTemplate ($14A bytes). Key slots (cols 17-19) start blank.
org $8DFE97
    ; Row 0 ($7EC700)
    dw $207F, $2850, $A856, $2852, $285B, $285B, $285C, $207F
    dw $3CA8, $207F, $207F, $2C88, $2C89, $207F, $20A7, $20A9
    dw $207F, $207F, $207F, $207F, $207F, $207F, $207F, $288B
    dw $288F, $24AB, $24AC, $688F, $688B, $207F, $207F, $207F
    ; Row 1 ($7EC740)
    dw $207F, $2854, $207F, $2858, $207F, $207F, $285D, $207F
    dw $207F, $207F, $207F, $207F, $207F, $207F, $207F, $207F
    dw $207F, $207F, $207F, $207F, $207F, $207F, $207F, $207F
    dw $207F, $207F, $207F, $207F, $207F, $207F, $207F, $207F
    ; Row 2 ($7EC780)
    dw $207F, $2854, $304E, $2858, $207F, $207F, $285D, $207F
    dw $207F, $207F, $207F, $207F, $207F, $207F, $207F, $207F
    dw $207F, $207F, $207F, $207F, $207F, $207F, $207F, $207F
    dw $207F, $207F, $207F, $207F, $207F, $207F, $207F, $207F
    ; Row 3 ($7EC7C0)
    dw $207F, $2854, $305E, $2859, $A85B, $A85B, $A85C, $207F
    dw $207F, $207F, $207F, $207F, $207F, $207F, $207F, $207F
    dw $207F, $207F, $207F, $207F, $207F, $207F, $207F, $207F
    dw $207F, $207F, $207F, $207F, $207F, $207F, $207F, $207F
    ; Row 4 ($7EC800)
    dw $207F, $2854, $305E, $6854, $207F, $207F, $207F, $207F
    dw $207F, $207F, $207F, $207F, $207F, $207F, $207F, $207F
    dw $207F, $207F, $207F, $207F, $207F, $207F, $207F, $207F
    dw $207F, $207F, $207F, $207F, $207F, $207F, $207F, $207F
    ; Row 5 ($7EC840, 5 words)
    dw $207F, $A850, $2856, $E850, $207F
assert pc() == $8DFFE1

org !free_space_bank_a0_start

; A/X/Y are 8-bit. Grant the pending chest or boss key at item receipt.
CollectReceiptKey:
    assert CollectReceiptKey == !CollectReceiptKey
    PHX
    PHY
    LDA.l !KeyReceipt
    JSR CollectPairedKey
    STA.l !KeyReceipt
    SEP #$20
    PLY
    PLX
    RTL

; A/X/Y are 16-bit. The big chest lock is checked after this lookup.
ReadChestItem:
    LDA.l !ChestKeyDoors,X
    STA.l !KeyReceipt
    LDA.l $81E96E,X ; Run hi-jacked instruction
    RTL

; A/X/Y are 8-bit. The native routine still needs its sprite index for
; the room pickup flag and the torch's sound. The message routine uses A8.
CollectLooseKey:
    STA.l $7EF36F ; Run hi-jacked instruction
    PHX
    PHY
    LDX.b $A0
    LDA.l !LooseKeyDoors,X
    JSR CollectPairedKey
    STA.w $1CF0
    SEP #$20
    JSL $9CFD69 ; PrepAndDisplayMessage
    PLY
    PLX
    RTL

; A8 = door index. Return its A16 receipt message, record ownership, and redraw HUD.
CollectPairedKey:
    PHA
    JSR GetKeyMask
    ORA.l !OwnedKeys,X
    STA.l !OwnedKeys,X
    JSL DrawHUDKeys
    INC.b $16
    PLA
    REP #$20
    AND.w #$00FF
    CLC
    ADC.w #!FirstPairedKeyMessage
    RTS

; A8/X8/Y8. Return the byte offset in X and the bit mask in A.
GetKeyMask:
    PHA
    LSR #3
    TAY
    PLA
    AND.b #$07
    TAX
    LDA.l KeyMasks,X
    TYX
    RTS

KeyMasks:
    db $01,$02,$04,$08,$10,$20,$40,$80

; A/X/Y are 16-bit. X is the collision tile used by the opening animation.
; Y is twice the door slot. Opposite faces within a room share its save bit.
; $00 held the tile coordinate and is dead after the vanilla collision lookup.
CheckPairedKey:
    PHX
    LDA.b $A0
    ASL #3
    STA.b $00
    TYA
    AND.w #$0006
    ORA.b $00
    LSR
    TAX
    SEP #$20
    LDA.l !PairedKeyLocks,X
    CMP.b #$FF
    BEQ .big_key
    SEP #$10
    PHA
    JSR GetKeyMask
    PHA
    AND.l !OwnedKeys,X
    BEQ .missing
    PLA
    ORA.l !SpentKeys,X
    STA.l !SpentKeys,X
    PLA
    JSL DrawHUDKeys
    INC.b $16
    REP #$30
    PLX
    JML return_unlock_door

.big_key
    REP #$20
    PLX
    JML return_check_big_key

.missing
    PLA
    PLA
    STA.b $00
    REP #$30
    PLX
    LDA.w $04B8
    BNE .latched
    INC.w $04B8

    ; The door's slot in the current dungeon's HUD row selects the message
    ; naming its key color. Each row starts at a multiple of 8.
    PHX
    SEP #$30
    LDA.w $040C
    ASL #2
    TAX
    LDA.b $00
.find_slot
    CMP.l !DungeonKeySlots,X
    BEQ .found_slot
    INX
    BRA .find_slot
.found_slot
    REP #$30
    TXA
    AND.w #$0007
    CLC
    ADC.w #!FirstWrongKeyMessage
    PLX
    JML return_display_missing_key
.latched
    JML return_leave_door_locked

; Entry is A8/X8/Y8 with DB = $80, as for DecompressAndCopyManually.
UploadKeySheet:
    LDY.b #!KeySheet ; Run hi-jacked instruction

    ; The decompressor returns with RTS, so enter it with a stacked return to
    ; LoadDefaultGraphics's RTL, which returns here.
    PHK
    PEA.w .decompressed-1
    PEA.w !LoadDefaultGraphicsRtl-1
    JML !DecompressSpriteLow

.decompressed
    REP #$30

    ; Build tile $15 (color-2 key) by swapping the bitplanes of vanilla tile $71.
    LDX.w #$000E
.swap_key_row
    LDA.l !SheetBuffer+!VanillaKeyTileOffset,X
    XBA
    STA.l !SheetBuffer+!KeyColor2TileOffset,X
    DEX
    DEX
    BPL .swap_key_row

    ; Install tiles $16 (2x2 white dot) and $17 (white checkmark).
    LDX.w #$001E
.copy_icon_row
    LDA.l HUDKeyIconTiles,X
    STA.l !SheetBuffer+!KeyDotTileOffset,X
    DEX
    DEX
    BPL .copy_icon_row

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

; 2bpp tiles (plane 0, plane 1 per row) using color 2 (white in palette 2).
HUDKeyIconTiles:
    ; Tile $16: 2x2 centered block of white pixels.
    db $00,$00, $00,$00, $00,$00, $00,$18, $00,$18, $00,$00, $00,$00, $00,$00
    ; Tile $17: white checkmark.
    db $00,$00, $00,$02, $00,$06, $00,$4C, $00,$68, $00,$38, $00,$10, $00,$00

; Update the 8-slot key grid in the HUD buffer ($7EC700).
; Preserves P, A, X, Y, DB, and scratch RAM.
DrawHUDKeys:
    PHP
    REP #$30
    PHA
    PHX
    PHY
    SEP #$30

    LDA.l $7EF36F
    CMP.b #$FF
    BEQ .hide
    LDA.l $7E040C
    CMP.b #$1C
    BCS .hide

    ; Row byte offset = ($040C / 2) * 8 = $040C * 4.
    ASL #2
    PHA ; $01,s = base offset into !DungeonKeySlots

    LDY.b #$00
.next_slot
    TYA
    CLC
    ADC $01,s
    TAX
    LDA.l !DungeonKeySlots,X
    CMP.b #$FF
    BEQ .blank

    PHY ; $01,s = slot index, $02,s = base offset
    JSR GetKeyMask
    PHA ; $01,s = bit mask, $02,s = slot index, $03,s = base offset
    AND.l !SpentKeys,X
    BNE .spent
    LDA $01,s
    AND.l !OwnedKeys,X
    BNE .owned
    PLA
    PLY
    REP #$20
    LDA.w #!TileKeyDot
    BRA .store

.spent
    PLA
    PLY
    REP #$20
    LDA.w #!TileKeyCheck
    BRA .store

.owned
    PLA
    PLY
    REP #$30
    TYA
    ASL A
    TAX
    LDA.l KeySlotTiles,X
    BRA .store_16

.blank
    REP #$20
    LDA.w #!TileBlank

.store
    REP #$10
.store_16
    PHA
    TYA
    ASL A
    TAX
    LDA.l HUDKeyOffsets,X
    TAX
    PLA
    STA.l $7EC700,X
    SEP #$30
    INY
    CPY.b #$08
    BNE .next_slot

    PLA
    BRA .done

.hide
    REP #$20
    LDA.w #!TileBlank
    STA.l $7EC722
    STA.l $7EC724
    STA.l $7EC726
    STA.l $7EC762
    STA.l $7EC764
    STA.l $7EC766
    STA.l $7EC7A2
    STA.l $7EC7A4

.done
    REP #$30
    PLY
    PLX
    PLA
    PLP
    RTL

; Row-major collected-key tilemap words: yellow, orange, light gray, tan, red,
; blue, dark gray, green.
KeySlotTiles:
    dw $2871, $2071, $2015, $3415, $3471, $2C71, $3015, $3C71

; Offsets within $7EC700 for the 3x3-minus-bottom-right grid at cols 17-19.
HUDKeyOffsets:
    dw $0022, $0024, $0026, $0062, $0064, $0066, $00A2, $00A4

assert pc() <= !free_space_bank_a0_end
