; Make spike and cactus tiles damage Link while overworld boulders are active.
; Vanilla tests the no-menu flag $0FFC with a 16-bit load, which also includes the
; boulder-spawner flag $0FFD. Each rewrite tests only $0FFC and takes the same 13 bytes,
; so the branch targets after it stay in place. A 16-bit BIT of $0402 moves bit 7 of
; $0403 into N without changing A.

lorom

org $87DD9A ; TileBehavior_Spike
    LDA.w $0FFC
    AND.w #$00FF
    BNE return_spike_no_damage
    BIT.w $0402
    BPL return_spike_damage
return_spike_no_damage:
assert pc() == $87DDA7
org $87DDAC
return_spike_damage:

org $87DDB3 ; TileBehavior_SpikeFloor
    LDA.w $0FFC
    AND.w #$00FF
    BNE return_spike_floor_no_damage
    BIT.w $0402
    BMI return_spike_floor_no_damage
assert pc() == $87DDC0
org $87DDC9
return_spike_floor_no_damage:
