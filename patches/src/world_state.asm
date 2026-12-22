; Preserve world context through death and save-and-quit. Normal overworld
; destinations synchronize it before graphics and bunny initialization;
; interiors and special areas retain their entrance's context. Loading an area
; also marks it explored for the overworld map.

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
hook_load_overworld_world_state:
    JML SynchronizeLoadedOverworldWorld
    NOP
return_load_overworld_graphics:

org !free_space_bank_a0_start
SynchronizeLoadedOverworldWorld:
    PHP
    PHA
    LDA.b $8A
    CMP.b #$80
    BCS .finish
    AND.b #$40
    STA.l $7EF3CA

    LDX.b $8A
    LDA.l $7EF280,X
    ORA.b #!AreaExplored
    STA.l $7EF280,X

    LDA.b $8A
    CMP.b #$03
    BNE .check_pyramid

    LDA.l !SpawnVisitFlags
    ORA.b #$02
    STA.l !SpawnVisitFlags
    BRA .finish

.check_pyramid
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
