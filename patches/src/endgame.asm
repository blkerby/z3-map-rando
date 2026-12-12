; Endgame settings: crystal requirements for Ganon's Tower, Ganon, and the
; Super Bomb (see docs/reference/gameplay.md#endgame). Fast Ganon's open Pyramid hole is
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
; crystals rather than crystals 5 and 6, and without the Smithy's rescue.
org $868A0A
hook_check_super_bomb_crystals:
    JSL CountCrystals
    CMP.l !CrystalRequirements+2
    BCC return_skip_super_bomb
    BRA return_spawn_super_bomb
org $868A1C
return_spawn_super_bomb:
org $868A4A
return_skip_super_bomb:

org $9EE164
hook_check_clerk_crystals:
    JSL CountCrystals
    CMP.l !CrystalRequirements+2
    BCC return_skip_super_bomb_message
    BRA return_select_super_bomb_message
org $9EE176
return_select_super_bomb_message:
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

; Build the empty arena before its tilemap is uploaded or collision is loaded.
org $82C2F3
hook_build_entrance_room:
    JSL BuildEntranceRoom

org $82A171
hook_finish_room_lighting:
    JSL SetEmptyArenaLighting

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

; A/X/Y are 8-bit and X is Ganon's sprite slot.
PrepareGanon:
    JSL CountCrystals
    CMP.l !CrystalRequirements+1
    BCC .absent
    JML $9D8D29 ; SpritePrep_Ganon_PrepareBattle

.absent
    STZ.w $0DD0,X
    RTL

BuildEntranceRoom:
    JSL $81873A ; Run hi-jacked instruction
    LDA.b $A0
    ORA.b $A1
    BNE .done
    JSL CountCrystals
    CMP.l !CrystalRequirements+1
    BCS .done

    STZ.b $AE     ; Skip the room tag that opens the Triforce door after victory.
    LDA.b #$1C   ; Suspense, as in the room beneath the arena.
    STA.w $0132

    REP #$30
    STZ.w $045A   ; Lit torch count.
    LDA.w #$0CCA
    STA.w $0540
    TAX
    JSR DrawUnlitTorch
    LDA.w #$0CF2
    STA.w $0542
    TAX
    JSR DrawUnlitTorch
    LDX.w #$155E  ; Decorative torch in the lower half of room $00.
    JSR DrawUnlitTorch

    ; The last phase's pit ring spans columns $23-$3C and rows $05-$1C.
    LDX.w #$02C6
    LDA.w #$01E9
.horizontal
    STA.l $7E2000,X
    STA.l $7E2080,X
    STA.l $7E2B00,X
    STA.l $7E2B80,X
    INX
    INX
    CPX.w #$02FA
    BNE .horizontal

    LDX.w #$03C6
.vertical
    LDA.w #$01E9
    STA.l $7E2000,X
    STA.l $7E2002,X
    STA.l $7E2030,X
    STA.l $7E2032,X
    TXA
    CLC
    ADC.w #$0080
    TAX
    CPX.w #$0DC6
    BNE .vertical
    SEP #$30
.done
    RTL

DrawUnlitTorch:
    LDA.l $80AA14
    STA.l $7E2000,X
    LDA.l $80AA16
    STA.l $7E2080,X
    LDA.l $80AA18
    STA.l $7E2002,X
    LDA.l $80AA1A
    STA.l $7E2082,X
    RTS

SetEmptyArenaLighting:
    JSL $9BECE4 ; Run hi-jacked instruction (PaletteLoad_SpriteAux2)
    LDA.b $A0
    ORA.b $A1
    BNE .done
    JSL CountCrystals
    CMP.l !CrystalRequirements+1
    BCS .done

    ; The fight uses a palette swap and partial darkness after both torches go out.
    STZ.w $0458 ; Disable the lamp cone.
    JSL $82FD04 ; AssertTranslucencySwap
    LDA.b #$08  ; Fixed-color target for the fight with both torches out.
    STA.l $7EC017
    JML $81FEC1 ; ApplyGrayscaleFixed_Parameterized
.done
    RTL

assert pc() <= !free_space_bank_a0_end
