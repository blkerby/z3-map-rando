; Load overworld sprites from the current area's generated list.
lorom
incsrc "symbols.inc"

!free_space_bank_a0_start = $A0F400
!free_space_bank_a0_end = $A0F440

!AreaSpritePointerOffset = 35
!BoulderSpawner = $F4
!SpriteMap = $7FDF80

; LoadOverworldSprites has set the area's origin and size, and is about to copy
; vanilla's sprite list to the sprite map. Registers are 8-bit.
org $89C4DA
hook_load_sprite_list:
    JSL LoadAreaSprites
    BRA return_finish_sprite_list
assert pc() == $89C4E0

; Returns the index registers to 8 bits.
org $89C55B
return_finish_sprite_list:

; Copy the sprite list of the current area's record to the sprite map, which
; holds sprite ID + 1 for each tile. Called with 8-bit registers; returns with
; 8-bit A and 16-bit X/Y. Clobbers A, X, Y, and $00-$07.
org !free_space_bank_a0_start
LoadAreaSprites:
    REP #$10
    LDA.w $040A
    JSR.w !ResolveOverworldAreaRecord

    LDY.w #!AreaSpritePointerOffset
    REP #$20
    LDA.b [$00],Y
    TAX
    SEP #$20
    INY
    INY
    LDA.b [$00],Y
    STA.b $02
    STX.b $00                   ; $00-$02 = sprite list pointer.

    LDY.w #$0000
.next_sprite
    REP #$20
    LDA.b [$00],Y
    TAX                         ; X = sprite map index.
    SEP #$20
    INX
    BEQ .done                   ; $FFFF ends the list.
    DEX
    INY
    INY
    LDA.b [$00],Y
    INY
    CMP.b #!BoulderSpawner
    BEQ .boulder_spawner
    INC A
    STA.l !SpriteMap,X
    BRA .next_sprite

.boulder_spawner
    INC.w $0FFD
    BRA .next_sprite

.done
    RTL
assert pc() <= !free_space_bank_a0_end
