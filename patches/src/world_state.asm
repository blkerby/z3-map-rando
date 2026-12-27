; Preserve world context through death and save-and-quit, and record visits
; that activate spawns. As in vanilla, loading an overworld area leaves
; the world flag ($7EF3CA) alone, so glitches such as Fake Flute can make it
; differ from the area's world.

lorom
incsrc "symbols.inc"

!free_space_bank_a0_start = $A0F500
!free_space_bank_a0_end = $A0F580

; Skip both the pre-Agahnim world reset and its forced-human override.
org $89F520
hook_recover_world_after_death:
    BRA return_continue_death_recovery

org $89F538
return_continue_death_recovery:

; Recovery has 8-bit A/X/Y. Only A and flags change, as in the displaced
; load; X/Y, scratch RAM, and the stack are untouched.
org $89F544
hook_recover_followers:
    JML ClearFollowersAfterRecovery
return_check_death_followers:

; All callers have 8-bit A/X/Y. Preserve A and flags around bookkeeping;
; X is clobbered, as by the displaced LDX. No scratch RAM or data-bank changes.
; This shared loader covers scrolling, exits, flute travel, and mirror warps.
org $82AA07
hook_record_overworld_spawn_visit:
    JML RecordOverworldSpawnVisit
    NOP
return_load_overworld_graphics:

; Old Man preparation reaches this point only in his home room ($00E4).
; A/X/Y are 8-bit. The displaced load restores A and N/Z. No scratch RAM.
org $9EE8FC
hook_initialize_old_man_at_home:
    JSL RecordMountainVisit
    NOP

org !free_space_bank_a0_start
RecordMountainVisit:
    LDA.l !SpawnVisitFlags
    ORA.b #$02
    STA.l !SpawnVisitFlags

    ; Run hi-jacked instructions:
    LDA.b #$02
    STA.w $0E80,X

    RTL

RecordOverworldSpawnVisit:
    PHP
    PHA
    LDA.b $8A
    CMP.b #$5B
    BNE .finish

    ; Only entering the main part of the Pyramid area activates its spawn, not
    ; the disconnected part at the bottom. Link must be at or above Y=$02D8,
    ; relative to the area's physical top edge.
    REP #$20
    LDA.l !AreaToAnchor+$1B
    AND.w #$0038
    XBA
    LSR A
    LSR A
    CLC
    ADC.w #$02D8
    CMP.b $20
    SEP #$20
    BCC .finish

    LDA.l !SpawnVisitFlags
    ORA.b #$04
    STA.l !SpawnVisitFlags

.finish
    PLA
    PLP

    ; Run hi-jacked instructions:
    LDX.b $8A
    STZ.w $0412

    JML return_load_overworld_graphics

ClearFollowersAfterRecovery:
    LDA.b $B0
    CMP.b #$01
    BEQ .clear
    LDA.b $1B
    BEQ .clear
    LDA.w $040C
    CMP.b #$FF
    BNE .finish

.clear
    LDA.b #$00
    STA.l $7EF3CC

.finish
    LDA.l $7EF3CC ; Run hi-jacked instruction
    JML return_check_death_followers
assert pc() <= !free_space_bank_a0_end
