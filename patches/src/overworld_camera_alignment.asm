; Align the camera before the main scroll or while a mosaic transition is black.
lorom
incsrc "symbols.inc"

!free_space_bank_a0_start = $A0F580
!free_space_bank_a0_end = $A0F900
!free_space_bank_82_start = $82F720
!free_space_bank_82_end = $82F724

; HandleOverworldTransitions has 8-bit A/X/Y, X=direction bit and Y=direction
; table offset. $00 holds the same direction bit; $02-$05 are scratch.
org $82A932
hook_prepare_overworld_transition:
    JML PrepareAlignedOverworldTransition

; The source area is still on the stack here; the destination is in $8A.
; Replace the vanilla area-only choice with the same rule used by preparation.
org $82A9D9
hook_select_overworld_transition:
    PLA                        ; Run hi-jacked instruction
    JML SelectPreparedOverworldTransition

; Ordinary transitions skip phase $05; use it to wait for source-side preloading.
; Mosaic phase $13 still dispatches to vanilla StartOverworldScrollTransition.
org $82A30E
    dw hook_preload_overworld_transition

org $82AAD9
hook_run_overworld_transition_scroll:
    JML RunAlignedOverworldScroll

org $82ADA8
hook_blank_overworld_mosaic:
    JSL AlignMosaicOverworldCamera

; OverworldScrollTransition has already saved DB and selected bank $82.
; Preserve X/Y and widths, then run its displaced frame counter/direction load.
org $82BF3C
hook_begin_overworld_transition_scroll:
    JSL SnapAlignedOverworldCamera
    NOP
    NOP

org !free_space_bank_82_start
hook_preload_overworld_transition:
    JML PreloadOverworldTransitionCamera
assert pc() <= !free_space_bank_82_end

org !free_space_bank_a0_start
PrepareAlignedOverworldTransition:
    REP #$30
    PHX
    PHY
    LDA.w #$0000
    STA.l !TransitionCameraSnap

    ; An item used on the crossing frame can already own $11. Let vanilla
    ; increment it at $82A9BA, (e.g. blue potion $09 -> flute menu $0A).
    LDA.b $11
    AND.w #$00FF
    BNE .ready

    TYX
    LDA.w $0700
    CLC
    ADC.l $82A72B,X
    LSR A
    TAX
    LDA.l !SlotToArea,X
    AND.w #$00FF
    ORA.l $7EF3CA
    AND.w #$00FF
    TAX
    LDA.b $8A
    AND.w #$00FF
    JSR CheckOverworldMosaicTransition
    BCS .ready

    LDY.b $00
    JSR GetOverworldCameraTarget
    STA.l !TransitionCameraTarget
    PLY
    PLX
    STY.w $0418                ; Retain the original direction table offset.
    STX.w $0410
    SEP #$30
    LDA.b #$05
    STA.b $11
    JML PreloadOverworldTransitionCamera

.ready
    PLY
    PLX
    SEP #$30

    ; Run hi-jacked instructions:
    STY.b $02
    STZ.b $03

    JML $82A936

; X is the destination ID and Y the direction bit, both 16-bit.
; Return the clamped camera position in A and its perpendicular axis in X.
GetOverworldCameraTarget:
    TXA
    AND.w #$003F
    TAX
    LDA.l $82A73B,X             ; Destination large/small flag.
    AND.w #$00FF
    PHA
    TXA
    JSL !GetPhysicalAreaAnchor
    ASL A
    TAX

    CPY.w #$0004
    BCS .vertical_transition
    LDA.l $82A7BB,X
    STA.b $04
    PLA
    BEQ .small_y
    LDA.w #$031E
    BRA .have_y_span
.small_y
    LDA.w #$011E
.have_y_span
    LDX.w #$0006
    BRA .check_bounds

.vertical_transition
    LDA.l $82A83B,X
    STA.b $04
    PLA
    BEQ .small_x
    LDA.w #$0300
    BRA .have_x_span
.small_x
    LDA.w #$0100
.have_x_span
    LDX.w #$0000

.check_bounds
    CLC
    ADC.b $04
    CMP.b $E2,X
    BCC .done
    LDA.b $04
    CMP.b $E2,X
    BCS .done
    LDA.b $E2,X
.done
    RTS

; A/X are the 16-bit source/destination IDs. Preserve A/X/Y and scratch RAM;
; return carry set for vanilla mosaic boundaries, an active rain boundary,
; mismatched half-add layering, or a crossing without a scrolling asset schedule.
; Logic relies on MOSAIC_AREAS in crates/generator/src/graph.rs covering every
; ordinary crossing that can return carry set.
CheckOverworldMosaicTransition:
    PHA
    AND.w #$003F
    BEQ .mosaic
    TXA
    AND.w #$00BF
    BEQ .mosaic
    LDA.l !GeneratedBG1Enabled
    AND.w #$00FF
    BEQ .scroll

    JSL !GetRainContext
    BEQ .destination_ready
    CMP.w #$0003                ; A storm tint shows no rain.
    LDA.w #$0001
    BCC .destination_ready
    DEC A
.destination_ready
    PHA
    PHX
    LDA.b $05,S                ; Source ID below destination ID and rain state.
    TAX
    JSL !GetRainContext
    BEQ .source_ready
    CMP.w #$0003
    LDA.w #$0001
    BCC .source_ready
    DEC A
.source_ready
    PLX
    EOR.b $01,S
    BEQ .same_rain
    PLA
.mosaic
    PLA
    SEC
    RTS
.same_rain
    PLA
    ; Source and destination must agree on half-add composition ($01); mismatched
    ; half-add boundaries use mosaic instead of 1:1 BG1 scrolling.
    TXA
    JSL !GetAreaBackgroundLayering
    CMP.w #$0001
    BEQ .dest_half_add
    LDA.w #$0000
.dest_half_add
    PHA
    LDA.b $03,S                ; Source ID below destination half-add flag.
    JSL !GetAreaBackgroundLayering
    CMP.w #$0001
    BEQ .src_half_add
    LDA.w #$0000
.src_half_add
    EOR.b $01,S
    BEQ .same_layering
    PLA
    BRA .mosaic
.same_layering
    PLA
.scroll
    ; Scroll only if the destination has an asset schedule for this source.
    ; Glitches can cross borders which the patcher treats as closed.
    PHX
    PHY
    LDA.b $00
    PHA
    LDA.b $02
    PHA
    LDA.b $04
    PHA
    LDA.b $06
    PHA

    SEP #$20
    TXA
    JSR.w !ResolveOverworldAreaRecord
    REP #$20
    LDY.w #$0003
    LDA.b [$00],Y
    STA.b $03
    INY
    INY
    SEP #$20
    LDA.b [$00],Y
    STA.b $05                  ; $03-$05 = source-to-schedule lookup.

    LDY.w #$0000
.next_source
    LDA.b [$03],Y
    CMP.b #$FF
    BEQ .search_done           ; Equality leaves carry set for mosaic.
    CMP.b $0D,S                ; Source ID below saved registers and scratch.
    BEQ .found
    INY
    INY
    INY
    INY
    BRA .next_source
.found
    CLC
.search_done
    REP #$20

    ; Restore scratch in reverse order, keeping carry.
    PLA
    STA.b $06
    PLA
    STA.b $04
    PLA
    STA.b $02
    PLA
    STA.b $00
    PLY
    PLX
    PLA
    RTS

SelectPreparedOverworldTransition:
    STA.l !OverworldAssetSchedule ; Source area for the scrolling schedule.
    REP #$30
    AND.w #$00FF
    PHX
    PHA
    LDA.b $8A
    AND.w #$00FF
    TAX
    PLA
    JSR CheckOverworldMosaicTransition
    PLX
    SEP #$30
    BCS .mosaic
    JML $82A9F3
.mosaic
    JML $82A9E4

PreloadOverworldTransitionCamera:
    REP #$30
    LDX.w #$0000
    LDA.w $0418
    CMP.w #$0004
    BCS .have_axis
    LDX.w #$0006
.have_axis
    ; Finish both source-camera axes before changing the active room identity.
    LDA.l !BackgroundDeltaY
    BNE .wait

    LDA.l !TransitionCameraTarget
    SEC
    SBC.b $E2,X
    STA.l !TransitionCameraSnap
    BEQ .begin_setup
    LDA.b $18
    AND.w #$00FF
    BNE .wait                  ; Finish any queued source stripe before preloading.
    JSL !PreloadAlignedTransitionEdge
.begin_setup
    REP #$30
    LDA.w $0418
    TAY
    LDA.w $0410
    STA.b $00
    TAX
    SEP #$30
    STZ.b $11
    STY.b $02
    STZ.b $03
    JML $82A936                 ; Begin vanilla setup with the source still active.

.wait
    SEP #$30
    JML $82A929                 ; Return through the transition handler's RTS.

RunAlignedOverworldScroll:
    JSL $87E68F                 ; Run hi-jacked instruction

    PHP
    REP #$30
    PHX
    LDA.b $11
    AND.w #$00FF
    CMP.w #$0006
    BNE .scroll
    LDA.w $0126
    AND.w #$00FF
    BNE .scroll
    LDA.l !TransitionCameraSnap
    BPL .positive
    CMP.w #$FFFE
    BCS .check_bg1_clear
    LDA.w #$FFFE
    BRA .align
.positive
    CMP.w #$0003
    BCC .check_bg1_clear
    LDA.w #$0002
.align
    STA.b $04
    LDA.l !TransitionCameraSnap
    SEC
    SBC.b $04
    STA.l !TransitionCameraSnap

    LDX.w #$0000
    LDA.w $0418
    AND.w #$00FF
    CMP.w #$0002
    BCC .have_axis
    LDX.w #$0006
.have_axis
    LDA.b $04
    JSR ApplyOverworldCameraAlignment
    PLX
    PLP
    JML $82A929                 ; Hold the main scroll counter and asset schedule.

.check_bg1_clear
    JSL !PreparePendingBG1Clear
    BCC .scroll
    PLX
    PLP
    JML $82A929                 ; Hold one frame for the transparent BG1 clear.

.scroll
    PLX
    PLP
    JML $82AADD

SnapAlignedOverworldCamera:
    PHP
    REP #$30
    PHX
    LDA.w $0126
    AND.w #$00FF
    BNE .done
    LDA.b $11
    AND.w #$00FF
    CMP.w #$0006
    BNE .done
    LDA.l !TransitionCameraSnap
    BEQ .begin_bg1

    LDX.w #$0000
    LDA.w $0418
    AND.w #$00FF
    CMP.w #$0002
    BCC .have_axis
    LDX.w #$0006
.have_axis
    LDA.l !TransitionCameraSnap
    JSR ApplyOverworldCameraAlignment
.begin_bg1
    JSL !BeginBG1ScrollTransition
.done
    PLX
    PLP

    ; Run hi-jacked instructions:
    INC.w $0126
    LDA.w $0418

    RTL

; Only phase $0D crosses a room edge. The overlay and destination edge are
; built in later phases. Entry is A8/X8/Y8 and scratch $04-$05 is free.
AlignMosaicOverworldCamera:
    LDA.b $11
    CMP.b #$0D
    BNE .blank
    PHX
    PHY
    LDY.w $0410
    REP #$30
    LDA.b $8A
    AND.w #$00FF
    TAX
    JSR GetOverworldCameraTarget
    SEC
    SBC.b $E2,X
    BEQ .aligned
    JSR ApplyOverworldCameraAlignment
.aligned
    SEP #$30
    PLY
    PLX
.blank
    ; Run hi-jacked instructions:
    LDA.b #$80
    STA.b $13

    RTL

; A is the signed delta; X selects horizontal (0) or vertical (6). A/X/Y are
; 16-bit. Clobbers A/X and $04; preserves Y and register widths.
ApplyOverworldCameraAlignment:
    STA.b $04
    LDA.b $E2,X
    CLC
    ADC.b $04
    STA.b $E2,X

    ; Visible scrolls preload the source strips. Mosaics stream the destination under blank.
    CPX.w #$0006
    BEQ .finalize_y
    CLC
    ADC.w $011A
    STA.w $011E
    BRA .finalized
.finalize_y
    CLC
    ADC.w $011C
    STA.w $0122
.finalized
    LDA.b $E0,X
    CLC
    ADC.b $04
    STA.b $E0,X

    CPX.w #$0006
    BEQ .delta_y
    LDX.w #$0004
    BRA .shift_triggers
.delta_y
    LDX.w #$0000
.shift_triggers
    ; Keep the follow point fixed on screen when the camera is aligned.
    LDA.w $0618,X
    CLC
    ADC.b $04
    STA.w $0618,X
    LDA.w $061A,X
    CLC
    ADC.b $04
    STA.w $061A,X

    CPX.w #$0000
    BEQ .store_delta
    LDX.w #$0001
.store_delta
    SEP #$20
    LDA.b $04
    STA.l !BackgroundDeltaY,X
    STA.w $069E,X
    REP #$20
    RTS
assert pc() <= !free_space_bank_a0_end
