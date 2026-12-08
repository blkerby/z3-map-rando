; Endgame settings: crystal requirements for Ganon's Tower, Ganon, and the
; Super Bomb (see docs/gameplay.md#endgame). Fast Ganon's open Pyramid hole is
; set up in new_game.asm. The patcher writes the counts to
; !CrystalRequirements.
lorom
incsrc "symbols.inc"

!free_space_bank_a0_start = $A0BD00
!free_space_bank_a0_end = $A0BE00

; The orbiting-crystal sequence at Ganon's Tower needs enough crystals rather
; than all seven.
org $899B7B
hook_check_tower_crystals:
    JSL CountCrystals
    CMP.l !CrystalRequirements
    BCC return_skip_tower_cutscene
org $899B6D
return_skip_tower_cutscene:

; The Super Bomb appears in the shop, and the clerk mentions it, with enough
; crystals rather than crystals 5 and 6. Both still require the Smithy's rescue.
org $868A0A
hook_check_super_bomb_crystals:
    JSL CountCrystals
    CMP.l !CrystalRequirements+2
    BCC return_skip_super_bomb
org $868A4A
return_skip_super_bomb:

org $9EE164
hook_check_clerk_crystals:
    JSL CountCrystals
    CMP.l !CrystalRequirements+2
    BCC return_skip_super_bomb_message
org $9EE178
return_skip_super_bomb_message:

; Agahnim's room tag runs his post-fight exit once his room records the kill.
; Vanilla skips it once the Pyramid hole is open, which happens only after
; Agahnim 2. Check Agahnim 2's own kill (room $0D's saved boss bit) instead, so
; that a hole opened from the start (Fast Ganon) leaves both exits intact.
org $81C74E
    LDA.l $7EF01B
    AND.b #$08

; Ganon's sprite prep, after the defeated-boss check.
org $8688D2
hook_prepare_ganon_battle:
    JSL PrepareGanon

org !free_space_bank_a0_start

; A/X/Y are 8-bit. Returns the number of crystals owned in A. Preserves X/Y and
; scratch RAM.
CountCrystals:
    PHX
    LDX.b #$00
    LDA.l $7EF37A
    AND.b #$7F
.next
    LSR A
    BCC .counted
    INX
.counted
    CMP.b #$00
    BNE .next
    TXA
    PLX
    RTL

; A/X/Y are 8-bit and X is Ganon's sprite slot. With enough crystals, prepare
; the battle as in vanilla. Otherwise Ganon is absent, and the ring of floor
; tiles that he breaks in his last phase falls away at once, so that Link can
; drop out of the room. Preserves X/Y and scratch RAM.
PrepareGanon:
    JSL CountCrystals
    CMP.l !CrystalRequirements+1
    BCC .absent
    JML $9D8D29 ; SpritePrep_Ganon_PrepareBattle

.absent
    STZ.w $0DD0,X
    PHX
    ; Room $00 has no overlords of its own, so slots 0-3 are free. Spawn the
    ; four falling-tile overlords from Ganon's tables of types and positions,
    ; in Link's quadrant as Ganon does.
    LDX.b #$03
.next_overlord
    LDA.l $9D90C4,X
    STA.w $0B00,X
    LDA.l $9D90C8,X
    STA.w $0B08,X
    LDA.b $23
    STA.w $0B10,X
    LDA.l $9D90CC,X
    STA.w $0B18,X
    LDA.b $21
    STA.w $0B20,X
    STZ.w $0B28,X
    STZ.w $0B30,X
    DEX
    BPL .next_overlord
    PLX
    RTL

assert pc() <= !free_space_bank_a0_end
