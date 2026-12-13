; Custom English text in the dialogue font. IDs from !FirstCustomMessage
; select fixed messages, followed by the generated dungeon item receipts and
; fortune-teller messages. Vanilla
; start-menu IDs select text matching the available restart destinations. The
; maiden farewell depends on crystal progress. Other vanilla text is in bank $1C.
lorom
incsrc "symbols.inc"

!free_space_bank_aa_start = $AA8000
!free_space_bank_aa_end = $AA9000

'A' = $AA : 'B' = $AB : 'C' = $AC : 'D' = $AD : 'E' = $AE : 'F' = $AF
'G' = $B0 : 'H' = $B1 : 'I' = $B2 : 'J' = $B3 : 'K' = $B4 : 'L' = $B5
'M' = $B6 : 'N' = $B7 : 'O' = $B8 : 'P' = $B9 : 'Q' = $BA : 'R' = $BB
'S' = $BC : 'T' = $BD : 'U' = $BE : 'V' = $BF : 'W' = $C0 : 'X' = $C1
'Y' = $C2 : 'Z' = $C3 : ' ' = $FF : '?' = $C6 : '!' = $C7 : ',' = $C8
; Lowercase and added punctuation follow ENGLISH_GLYPHS in the patch catalog.
'a' = $00 : 'b' = $01 : 'c' = $02 : 'd' = $03 : 'e' = $04
'f' = $08 : 'g' = $09 : 'h' = $0A : 'i' = $0B : 'j' = $0C
'k' = $10 : 'l' = $11 : 'm' = $12 : 'n' = $13 : 'o' = $14
'p' = $18 : 'q' = $19 : 'r' = $1A : 's' = $1B : 't' = $1C
'u' = $20 : 'v' = $21 : 'w' = $22 : 'x' = $23 : 'y' = $24
'z' = $28 : '+' = $29 : ':' = $2A : ';' = $2B : '.' = $2C

; Text commands.
!Row2 = $F8
!Row3 = $F9
!WaitForKey = $FA
!Scroll = $F6
!End = $FB
!Arrow = $E4
!ChooseLowerTwo = $FE,$68

; The patcher supplies both glyph offsets and message pointers in ROM.
org $828022
hook_initialize_text_tables:
    BRA return_load_intro_palettes
org $82802A
return_load_intro_palettes:

org $9CFD6F
hook_open_gameplay_message:
    JSL PrepareGameplayMessage
    BEQ return_gameplay_message
org $9CFD82
return_gameplay_message:

org $85E21F
hook_open_sprite_message:
    JSL PrepareGameplayMessage
    BEQ return_sprite_message
org $85E24C
return_sprite_message:

org $85FA8E
hook_open_minimal_message:
    JSL PrepareGameplayMessage
    BEQ return_minimal_message
org $85FAA1
return_minimal_message:

; The parser owns 16-bit A/X/Y and $04-$07.
org $8EEE88
hook_parse_message:
    JML ResolveMessage
org $8EEE98
return_parse_message:

; X holds twice the glyph index. The decompressor adds the font base to A.
org $8EF521
    LDA.l !GlyphOffsets,X

; DecompressFontGFX builds the BG3 font used by the credits, file select, name
; entry, and Game Over menu. After copying a glyph's tiles, skip vanilla's merge
; of its extra columns and the 1-pixel left shift; the repacked font has no
; extra columns, and its digits, capitals, and small credits glyphs are already shifted.
org $8EF5F8
hook_copy_font_character:
    JMP.w return_copy_font_character
org $8EF6A3
return_copy_font_character:

; The cursor has advanced one 8-pixel tile. Skip the glyph's extra three columns
; so redrawing a character (including a choice arrow) only touches its own cell.
org $8EF372
hook_draw_message_character:
    BRA return_draw_message_character
org $8EF3D6
return_draw_message_character:

org !free_space_bank_aa_start

; A one-byte script entry contains only its terminator. The pointer after the
; last entry is the end of the stream. Custom IDs have no JSON entry.
; Callers use A8 and may use either index width. Preserve B, X and carry.
PrepareGameplayMessage:
    PHP
    REP #$30
    PHA
    PHX
    LDA.w $1CF0
    BEQ .show
    CMP.w #!FirstCustomMessage
    BCS .show
    ASL A
    TAX
    LDA.l !MessagePointers,X
    INC A
    CMP.l !MessagePointers+2,X
    BEQ .skip

.show
    PLX
    PLA
    PLP

    ; Run hi-jacked instructions:
    STZ.w $0223
    STZ.w $1CD8

    LDA.b #$02
    RTL

.skip
    PLX
    PLA
    PLP
    LDA.b #$00
    RTL

ResolveMessage:
    LDA.w $1CF0
    CMP.w #!FirstCustomMessage
    BCS .custom_id
    CMP.w #$0137
    BEQ .maiden_ending
    CMP.w #$0182
    BEQ .two_choices
    CMP.w #$0183
    BEQ .three_choices
    JMP .vanilla

.three_choices
    LDA.w #SpawnMessageHouseSanctuaryMountain
    BRA .custom

.custom_id
    CMP.w #!FirstFortuneMessage
    BCS .fortune
    CMP.w #!FirstReceiptMessage
    BCC .listed
    SBC.w #!FirstReceiptMessage
    ASL #6 ; each generated receipt occupies 64 bytes in this bank
    CLC
    ADC.w #!ReceiptMessages&$FFFF
    BRA .custom
.listed
    SEC
    SBC.w #!FirstCustomMessage
    ASL A
    TAX
    LDA.l CustomMessages,X
    BRA .custom
.fortune
    SBC.w #!FirstFortuneMessage
    ASL A
    TAX
    LDA.l !FortuneMessagePointers,X
    BRA .custom

.two_choices
    LDA.l $7EF3CA
    AND.w #$00FF
    BNE .pyramid
    LDA.l !SpawnVisitFlags
    BIT.w #$0002
    BEQ .sanctuary
    LDA.w #SpawnMessageHouseMountain
    BRA .custom

.sanctuary
    LDA.w #SpawnMessageHouseSanctuary
    BRA .custom

.pyramid
    LDA.w #SpawnMessageHousePyramid

.custom
    STA.b $04
    LDA.w #ResolveMessage>>16
    STA.b $06
    JML return_parse_message

.maiden_ending
    LDA.l !CrystalRequirements+1
    AND.w #$00FF
    TAX
    LDA.l $7EF37A
    AND.w #$007F
.count_crystals
    LSR A
    BCC .next_bit
    DEX
.next_bit
    CMP.w #$0000
    BNE .count_crystals

    CPX.w #$0001
    BMI .enough_crystals
    BEQ .last_crystal
    STX.w $1CF2 ; Packed dialogue number for {VAR:00}.
    BRA .vanilla
.enough_crystals
    LDA.w #MessageEnoughCrystals
    BRA .custom
.last_crystal
    LDA.w #MessageLastCrystal
    BRA .custom

.vanilla
    ; Run hi-jacked instructions:
    LDA.w $1CF0
    ASL A
    TAX

    LDA.l !MessagePointers,X

    ; Run hi-jacked instructions:
    STA.b $04
    LDA.w #$001C
    STA.b $06

    JML return_parse_message

; Indexed by message ID minus !FirstCustomMessage, in the order of symbols.inc.
CustomMessages:
    dw MessageLakeHyliaFairyOffer
    dw MessageLakeHyliaFairyWish
    dw MessageLakeHyliaFairyNoBottle
    dw MessageFairyBoomerangOffer, MessageFairyBoomerangMissing, MessageFairyBoomerangUpgrade, MessageFairyBoomerangReturn
    dw MessageFairyMailOffer, MessageFairyMailMissing, MessageFairyMailUpgrade, MessageFairyMailReturn
    dw MessageFairyShieldOffer, MessageFairyShieldMissing, MessageFairyShieldUpgrade, MessageFairyShieldReturn
    dw MessageFairySwordOffer, MessageFairySwordMissing, MessageFairySwordUpgrade, MessageFairySwordReturn
    dw MessageFairyBowOffer, MessageFairyBowMissing, MessageFairyBowUpgrade, MessageFairyBowReturn
    dw MessageFairyGlovesOffer, MessageFairyGlovesMissing, MessageFairyGlovesUpgrade, MessageFairyGlovesReturn
    dw MessageFairyBombsOffer, MessageFairyBombsMissing, MessageFairyBombsUpgrade, MessageFairyBombsReturn
    dw MessageFairyArrowsOffer, MessageFairyArrowsMissing, MessageFairyArrowsUpgrade, MessageFairyArrowsReturn
    dw MessageFairyClosed
    dw MessageWrongKeyYellow, MessageWrongKeyOrange, MessageWrongKeyGray, MessageWrongKeyTan
    dw MessageWrongKeyRed, MessageWrongKeyBlue, MessageWrongKeyDarkGray, MessageWrongKeyGreen

; Maiden dialogue uses instant text in the borderless lower window.
MessageLastCrystal:
    db $FC,$00, $FE,$6D,$01, $FE,$6B,$02
    db "Find the last", !Row2, "crystal. You", !Row3, "can do it!", !End

MessageEnoughCrystals:
    db $FC,$00, $FE,$6D,$01, $FE,$6B,$02
    db "You have enough", !Row2, "crystals now. Go", !Row3, "and fight Ganon!", !End

; Missing-key messages in HUD key-slot order (see KeySlotTiles in paired_keys.asm).
macro wrong_key_message(label, color)
MessageWrongKey<label>:
    db "This door needs", !Row2, "the <color> key.", !End
endmacro

%wrong_key_message(Yellow, "yellow")
%wrong_key_message(Orange, "orange")
%wrong_key_message(Gray, "gray")
%wrong_key_message(Tan, "tan")
%wrong_key_message(Red, "red")
%wrong_key_message(Blue, "blue")
%wrong_key_message(DarkGray, "dark gray")
%wrong_key_message(Green, "green")

; Start-menu labels substitute the saved player name in the house option.
macro spawn_message_house()
    db $FE, $6D, $00, $FC, $00, !Arrow, $FE, $6A
    db $D8, "s House" ; 's House
    db !Row2, " "
endmacro

SpawnMessageHouseSanctuary:
    %spawn_message_house()
    db "Sanctuary", $FE, $72, !End

SpawnMessageHouseMountain:
    %spawn_message_house()
    db "Mountain", $FE, $72, !End

SpawnMessageHouseSanctuaryMountain:
    %spawn_message_house()
    db "Sanctuary", !Row3, " "
    db "Mountain", $FE, $71, !End

SpawnMessageHousePyramid:
    %spawn_message_house()
    db "Pyramid", $FE, $72, !End

; Rows hold 19 characters. Choice text starts in column 4, after the arrow
; that the vanilla choice messages redraw in column 2.
MessageLakeHyliaFairyOffer:
    db "Throw in a", !Row2
    db "bottle and", !Row3
    db "your wishes", !WaitForKey, !Scroll
    db "will come true.", !Scroll
    db "  ", !Arrow, " Yes", !Scroll
    db "    No", !ChooseLowerTwo, !End

MessageLakeHyliaFairyWish:
    db "Wish for", !Row2
    db "  ", !Arrow, " Fairy", !Row3
    db "    Golden Bee", !ChooseLowerTwo, !End

MessageLakeHyliaFairyNoBottle:
    db "Come back when", !Row2
    db "you have an", !Row3
    db "empty bottle.", !End

MessageFairyClosed:
    db "Sorry, we", $D8, "re", !Row2
    db "closed.", !End

; Waterfall and Pyramid fairy messages for each item class: the offer, the
; missing prerequisite, and the reply after the item is thrown.
macro fairy_messages(class, name, prerequisite)
MessageFairy<class>Offer:
    db "Throw <name>?", !Row2
    db "  ", !Arrow, " Yes", !Row3
    db "    No", !ChooseLowerTwo, !End

MessageFairy<class>Missing:
    db "Come back when", !Row2
    db "you have", !Row3
    db "<prerequisite>.", !End

MessageFairy<class>Upgrade:
    db "I see you", !Row2
    db "dropped your", !Row3
    db "<name>.", !WaitForKey, !Scroll
    db "I will give", !Scroll
    db "you something", !Scroll
    db "better.", !End

MessageFairy<class>Return:
    db "I see you", !Row2
    db "dropped your", !Row3
    db "<name>.", !WaitForKey, !Scroll
    db "I will give it", !Scroll
    db "back.", !End
endmacro

%fairy_messages(Boomerang, "boomerang", "a boomerang")
%fairy_messages(Mail, "mail", "Blue Mail")
%fairy_messages(Shield, "shield", "a shield")
%fairy_messages(Sword, "sword", "a sword")
%fairy_messages(Bow, "bow", "a bow")
%fairy_messages(Gloves, "gloves", "gloves")
%fairy_messages(Bombs, "bombs", "bombs")
%fairy_messages(Arrows, "arrows", "arrows")

assert pc() <= !free_space_bank_aa_end

assert !ReceiptMessages>>16 == ResolveMessage>>16
assert !FortuneMessagePointers>>16 == ResolveMessage>>16
assert !FortuneMessageData>>16 == ResolveMessage>>16
