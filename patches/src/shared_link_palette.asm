; Move other objects off OBJ palette 7, which holds the colors of Link's sprite, so that a
; custom sprite's colors do not affect them. Unless noted, the replacement palettes match those
; used by SpriteSomething and ALTTPR, and each byte is an object's OAM attributes, with the
; palette in bits 1-3.

lorom

; The pendants raised at the Master Sword pedestal. A pendant's palette number modulo 4 also
; selects its speed from the two tables, which give each pendant its vanilla direction.
org $858933 ; MasterSword_InPedestal
    db $05
org $858938
    db $01
org $85893D
    db $07
org $858D21 ; MasterSword_SpawnPendantProp.speed_x
    db 4, 4, -4, 0
org $858D25 ; MasterSword_SpawnPendantProp.speed_y
    db -2, -2, -2, -4

; The running boy's body. These are exclusive-ORed with the attributes of his sprite.
org $85E9DA ; SpriteDraw_RunningBoy.oam_groups
    db $00
org $85E9EA
    db $40
org $85E9FA
    db $00
org $85EA0A
    db $40
org $85EA1A
    db $00
org $85EA2A
    db $00
org $85EA3A
    db $40
org $85EA4A
    db $40

; A Hoarder under a stone or bush. The mask drops the sprite's own palette, in favor of the
; one in the table. This uses palette 3, whose colors nearly match Link's, instead of palette 5
; as in SpriteSomething and ALTTPR: area $3A does not set palette 5, so the Hoarder's colors
; there would depend on the area Link came from.
org $86AA46 ; SpriteDraw_Hoarder.props
    db $07
org $86AA48
    db $07
org $86AA4A
    db $07
org $86AA4C
    db $07
org $86AA4E
    db $47
org $86AAAC
    db $F0

; Blind's maiden as a follower, by palette number.
org $89A8EB
    db $05

org $8DB383 ; SpriteData_OAMProp: sweeping lady
    db $07
org $8DB410 ; SpriteData_OAMProp: Blind's maiden in her cell
    db $4B
org $8DC322 ; ThiefHideoutGuy
    db $07

; Ending: a crystal maiden, the running boy, a bee, the desert thief's chests, and the ravens
; in the Lost Woods.
org $8EC8C3
    db $37
org $8ECE72 ; CreditsOAMGroup_RunningKid
    db $47
org $8ECE8A
    db $07
org $8ECE92
    db $07
org $8ECEA2
    db $47
org $8ECEAA
    db $07
org $8ECEBA
    db $47
org $8ECFBA
    db $76
org $8ED35A ; CreditsOAMGroup_DesertChests
    db $37
org $8ED362
    db $37
org $8ED36A
    db $37
org $8ED653
    db $09

; Ending: of the five Buzzblobs in the Lost Woods, the one with this index appears as Cukeman.
; Match none of them, since the scene's shade does not affect the palette given to his lips
; below.
org $8ED664
    db $FF

; Cukeman's lips. These are exclusive-ORed with the attributes of his sprite.
org $9AFA93 ; SpriteDraw_Cukeman.oam_groups
    db $0F
org $9AFAAB
    db $0F
org $9AFAC3
    db $0F
org $9AFADB
    db $0F
org $9AFAF3
    db $0F
org $9AFB0B
    db $0F
