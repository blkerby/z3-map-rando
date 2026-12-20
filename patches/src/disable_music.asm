; Optional: silence background music while keeping sound effects.
;
; Songs still play at zero volume, so the SPC keeps reporting the current song
; on port 0. The title card and the dungeon prize fanfare wait on that report,
; and keep their timing. Sound effects write their voice volumes directly and
; are unaffected.
lorom

; VolumeModulation_final_volume scales every music voice's volume by the
; master volume $59. Replace its "mov y,$59 : mul ya" with a call that scales
; by zero except for songs that serve as sound effects.
org $9A8534
base $1166
arch spc700
hook_scale_music_voice_volume:
    call MusicFinalVolume
assert pc() == $1169
base off
arch 65816

; Unused_Function is unreferenced by the SPC driver.
org $9A86B5
base $12E7
arch spc700
MusicFinalVolume:
    mov y,$59
    cmp $04,#$08               ; Mirror warp.
    beq .keep
    cmp $04,#$13               ; Dungeon prize fanfare.
    beq .keep
    cmp $04,#$93               ; Prize fanfare, with vanilla's left pan bit.
    beq .keep
    mov y,#$00
.keep
    mul ya
    ret
assert pc() <= $12FF
base off
arch 65816
