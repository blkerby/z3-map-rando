; Fortune tellers give hints from the seed's progression analysis instead of the
; vanilla inventory-based readings. The patcher writes the prices, the hint
; entries in FortuneHints, and the generated messages (see symbols.inc).
;
; The reading uses the first uncollected entry, or the next uncollected entry
; in the same step if the first was shown last. Readings also keep the
; different hint told before the last, for the world map's hint markers (see
; overworld_world_map.asm): the hints still active are always among those two. The payment message says to
; come back if another hint is available, or that this is all for now. With
; every entry collected, the reading says that nothing more is needed, and
; the payment message adds nothing.
;
; A price of $FFFF disables hints: the vanilla rupee check always fails, and
; the rejection shows the disabled message. A price of zero makes readings
; free: the payment message is replaced by its addition alone, if any.
;
; The vanilla state routines run with A8/X8/Y8, DB=$0D, and the sprite slot in
; X. These routines preserve X and use $00-$03 as scratch, as vanilla does.
lorom
incsrc "symbols.inc"

!free_space_bank_a0_start = $A0BC00
!free_space_bank_a0_end = $A0C000

; Static messages in data/english_messages.json.
!MessageNothingNeeded = $0190
!MessageHintsDisabled = $0191

org $8DC7DE
hook_reject_light_world_fortune:
    JSL ShowFortuneRejection
    RTS

org $8DC9CA
hook_reject_dark_world_fortune:
    JSL ShowFortuneRejection
    RTS

; Both worlds read the fortune here, in place of the vanilla reading.
org $8DC841
hook_read_fortune:
    JSL ShowFortune
    RTS

; Both worlds' payment states enter with the price in A16 and 8-bit X/Y.
org $8DCA1D
hook_show_fortune_payment:
    JML ShowFortunePayment
org $8DCA6D
return_finish_fortune_payment:

org !free_space_bank_a0_start

ShowFortuneRejection:
    LDY.w $0D90,X
    PHX
    TYX
    REP #$20
    LDA.l !FortunePrices,X
    PLX
    CMP.w #$FFFF
    SEP #$20
    BEQ .disabled
    ; Run hi-jacked instructions:
    LDA.b #$F0
    LDY.b #$00

    JML $85E1A7 ; ShowSolicitedMessage
.disabled
    LDA.b #!MessageHintsDisabled&$FF
    LDY.b #!MessageHintsDisabled>>8
    JML $85E1A7 ; ShowSolicitedMessage

ShowFortune:
    ; Run hi-jacked instructions:
    STZ.w $0DC0,X
    INC.w $0D80,X

    JSR FindFortuneHints
    LDA.b $00
    BEQ .nothing_needed
    CMP.l !LastFortuneHint
    BNE .record
    LDA.b $02
    BEQ .show_last
.record
    PHA
    LDA.l !LastFortuneHint
    STA.l !PreviousFortuneHint
    PLA
    STA.l !LastFortuneHint
.show_last
    ; Multiply the index by the entry size, 10.
    REP #$20
    LDA.l !LastFortuneHint
    AND.w #$00FF
    DEC A
    ASL A
    STA.b $00
    ASL A
    ASL A
    CLC
    ADC.b $00
    PHX
    REP #$10
    TAX
    LDA.l !FortuneHints+4,X
    SEP #$10
    PLX
    AND.w #$7FFF
    BRA .show
.nothing_needed
    REP #$20
    LDA.w #!MessageNothingNeeded
.show
    JSR ShowFortuneMessage
    RTL

ShowFortunePayment:
    SEP #$30
    JSR FindFortuneHints
    LDY.w $0D90,X
    REP #$20
    ; Each group of four messages by price index adds the next phrase.
    LDA.b $02
    BNE .alternate
    LDA.b $00
    BEQ .plain
    TYA
    ORA.w #$0008
    BRA .message_id
.alternate
    TYA
    ORA.w #$0010
    BRA .message_id
.plain
    ; A free reading with no remaining hints has no payment message.
    PHX
    TYX
    LDA.l !FortunePrices,X
    PLX
    CMP.w #$0000
    BEQ .done
    TYA
.message_id
    LSR A
    CLC
    ADC.w #!FirstFortuneMessage
    JSR ShowFortuneMessage
.done
    SEP #$30
    JML return_finish_fortune_payment

; Return the hint's index plus one in $00 and the alternate's in $02, or zero
; for none. Entry and exit are A8/X8/Y8.
FindFortuneHints:
    PHX
    REP #$30
    STZ.b $00
    STZ.b $02
    LDY.w #$0000
    ; The stack holds the index plus one of the entry at offset Y.
    PEA.w $0001
.next_entry
    TYX
    LDA.l !FortuneHints,X
    BEQ .done
    LDA.b $00
    BEQ .check_flag
    LDA.l !FortuneHints+4,X
    BMI .done ; The alternate must be in the hint's step.
.check_flag
    LDA.l !FortuneHints,X
    TAX
    LDA.l $7E0000,X
    TYX
    AND.l !FortuneHints+2,X
    BNE .collected
    LDA.b $01,S
    LDX.b $00
    BNE .alternate
    STA.b $00
.collected
    LDA.b $01,S
    INC A
    STA.b $01,S
    TYA
    CLC
    ADC.w #!FortuneHintSize
    TAY
    BRA .next_entry
.alternate
    STA.b $02
.done
    PLA
    SEP #$30
    PLX
    RTS

; Show the message in A16 with 8-bit X/Y. Return with A8.
ShowFortuneMessage:
    XBA
    TAY
    XBA
    SEP #$20
    JSL $85E219 ; ShowMessageUnconditional
    RTS

assert pc() <= !free_space_bank_a0_end
