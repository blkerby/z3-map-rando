; Optional: lower the volume of the rain ambience, its thunder, and earthquake
; rumbles.
lorom

; Left and right voice volumes of the rain ambience.
!OutdoorRainVolume = $20        ; Vanilla $50.
!IndoorRainVolume = $14         ; Vanilla $32.

; Fraction of vanilla volume kept by each note of the rumble. Asar rounds
; intermediate results, so the fraction is applied as a multiply then a divide.
!RumbleVolumeNumerator = 2
!RumbleVolumeDenominator = 5

; SFX1 ambience is two looping voices, one per stereo side, each with a
; duration byte followed by left and right volume bytes.
org $9A9A05
    db !OutdoorRainVolume      ; SFX1 $01: outdoor rain, left voice.
org $9A9A16
    db !OutdoorRainVolume      ; SFX1 $02: outdoor rain, right voice.
org $9A9A2A
    db !IndoorRainVolume       ; SFX1 $03: indoor rain, left voice.
org $9A9A3B
    db !IndoorRainVolume       ; SFX1 $04: indoor rain, right voice.

; HandleInput_SFX1: SFX1 command $80 sets the fade timer, and each tick until
; it expires writes half the timer to both ambience voices' volumes. Only
; outdoor ambience fades, so start the fade at the outdoor rain volume.
assert !OutdoorRainVolume*2 <= $FF
org $9A874A
    db !OutdoorRainVolume*2    ; Operand of MOV A,#$78.

; SFX2 $35 (earthquake rumble) after its instrument selection. The rain's
; thunder, SFX2 $36, is a 4-tick silent lead-in that continues into this data,
; and SFX2 $35 plays SFX2 $36 alongside itself as a delayed second voice. Each
; note is a duration byte, a volume byte, and a note byte.
org $9A9019
    db $08, $40*!RumbleVolumeNumerator/!RumbleVolumeDenominator, $8E
    db $08, $4E*!RumbleVolumeNumerator/!RumbleVolumeDenominator, $8D
    db $0C, $64*!RumbleVolumeNumerator/!RumbleVolumeDenominator, $8C
    db $12, $7C*!RumbleVolumeNumerator/!RumbleVolumeDenominator, $8D
    db $0C, $58*!RumbleVolumeNumerator/!RumbleVolumeDenominator, $8B
    db $12, $5C*!RumbleVolumeNumerator/!RumbleVolumeDenominator, $89
    db $0C, $62*!RumbleVolumeNumerator/!RumbleVolumeDenominator, $8B
    db $08, $2C*!RumbleVolumeNumerator/!RumbleVolumeDenominator, $8C
    db $0C, $44*!RumbleVolumeNumerator/!RumbleVolumeDenominator, $89
    db $18, $60*!RumbleVolumeNumerator/!RumbleVolumeDenominator, $8B
    db $08, $44*!RumbleVolumeNumerator/!RumbleVolumeDenominator, $8C
    db $30, $4E*!RumbleVolumeNumerator/!RumbleVolumeDenominator, $8B
assert pc() == $9A903D
