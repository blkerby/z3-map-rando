; Optional: keep dashing and superspeed through overworld edge transitions,
; special overworld transitions, and underworld inter-room and intra-room
; transitions. Vanilla routes these through DeleteCertainAncillaeStopDashing,
; which clears the dash flag ($0372) along with the dash state and speed.
; Superspeed is the dash flag left set outside the dash state, so skipping the
; reset preserves both.
;
; The inter-room transition reaches the reset twice: once when it starts, and
; again when its final step falls through into ResetLampconeAndLink. The hook
; therefore identifies the transitions by module rather than by call site:
; - $09/$0B, submodule $00: HandleOverworldTransitions at the screen edge.
;   A mosaic edge transition calls the reset again in submodule $0D.
; - $09/$0B, submodule $17/$24: entering/leaving a special overworld area.
; - $07, submodule $01/$02: underworld intra-room/inter-room transitions.
; Entrances, stairs, falls, warps, and boss victories run in other modules.
lorom

!free_space_bank_82_start = $82F2B3
!free_space_bank_82_end = $82F2DF

; DeleteCertainAncillaeStopDashing: A is 8-bit. A zero result skips the reset.
org $828A12
hook_stop_dashing:
    JSR LoadDashFlagUnlessTransition

org !free_space_bank_82_start
LoadDashFlagUnlessTransition:
    LDA.b $10
    CMP.b #$07
    BEQ .underworld
    CMP.b #$09
    BEQ .overworld
    CMP.b #$0B
    BNE .reset

.overworld
    LDA.b $11
    BEQ .keep
    CMP.b #$0D
    BEQ .keep
    CMP.b #$17
    BEQ .keep
    CMP.b #$24
    BNE .reset

.keep
    LDA.b #$00
    RTS

.underworld
    LDA.b $11
    DEC A
    CMP.b #$02
    BCC .keep

.reset
    LDA.w $0372 ; Run hi-jacked instruction
    RTS

assert pc() <= !free_space_bank_82_end
