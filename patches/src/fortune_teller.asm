; Fortune tellers give hints from the seed's progression analysis instead of the
; vanilla inventory-based readings. The patcher writes the prices, the hint
; entries in FortuneHints, and the generated messages (see symbols.inc).
;
; The hint is the first entry whose location is not collected, and the
; alternate is the next uncollected entry of the same step. Each reading
; toggles bit 6 of $7EF3C6, as in vanilla, and shows the alternate when the bit
; is set and an alternate exists. The payment message then also says to come
; back, or otherwise that there is nothing more for now. With every entry
; collected, the reading says that nothing more is needed, and the payment
; message adds nothing.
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
!MessageComeBackSoon = $0190
!MessageNothingNeeded = $0191
!MessageHintsDisabled = $0192
!MessageAllForNow = $0193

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
    LDA.l $7EF3C6
    EOR.b #$40
    STA.l $7EF3C6
    REP #$20
    AND.w #$0040
    BEQ .hint
    LDA.b $02
    BNE .show
.hint
    LDA.b $00
    BNE .show
    LDA.w #!MessageNothingNeeded
.show
    JSR ShowFortuneMessage
    RTL

ShowFortunePayment:
    SEP #$30
    JSR FindFortuneHints
    LDY.w $0D90,X
    REP #$20
    PHX
    TYX
    LDA.l !FortunePrices,X
    PLX
    CMP.w #$0000
    BNE .charge
    LDA.b $02
    BEQ .no_alternate
    LDA.w #!MessageComeBackSoon
    BRA .show
.no_alternate
    LDA.b $00
    BEQ .done
    LDA.w #!MessageAllForNow
    BRA .show
.charge
    ; Each group of four messages by price index adds the next phrase.
    LDA.b $02
    BNE .alternate
    LDA.b $00
    BEQ .plain
    TYA
    ORA.w #$0008
    BRA .variant
.alternate
    TYA
    ORA.w #$0010
.variant
    TAY
.plain
    TYA
    LSR A
    CLC
    ADC.w #!FirstFortuneMessage
.show
    JSR ShowFortuneMessage
.done
    SEP #$30
    JML return_finish_fortune_payment

; Return the hint's message ID in $00 and the alternate's in $02, or zero for
; none. Entry and exit are A8/X8/Y8.
FindFortuneHints:
    PHX
    REP #$30
    STZ.b $00
    STZ.b $02
    LDY.w #$0000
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
    LDA.l !FortuneHints+4,X
    AND.w #$7FFF
    LDX.b $00
    BNE .alternate
    STA.b $00
.collected
    TYA
    CLC
    ADC.w #$0006
    TAY
    BRA .next_entry
.alternate
    STA.b $02
.done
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
