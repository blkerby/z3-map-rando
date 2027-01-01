lorom

org $859599
    db $40 ; DesertStatue_Activate: frames of rumbling before sliding.

org $8595BA
return_desert_statue_step:

org $8595FB
return_desert_statue_exit:

; DesertStatue_Moving, A8/X8, X = sprite slot. Repeat only the movement
; and tile collision logic, so each statue can turn between pixel steps.
org $8595DA
hook_desert_statue_movement:
    JSL $8684BD             ; Get16BitSpriteCoords_long refreshes $0FD8-$0FDB for collision.
    LDA.b #$01
    STA.w $02E4             ; Keep Link immobilized.
    EOR.w $0E80,X           ; Toggle the step counter between 1 and 0.
    STA.w $0E80,X
    BNE return_desert_statue_step

    INC.w $0ED0,X
    LDA.w $0ED0,X
    CMP.b #$82
    BNE return_desert_statue_exit

    STA.w $0D80,X           ; A negative state marks a finished statue.
    STZ.w $02E4
assert pc() == return_desert_statue_exit
