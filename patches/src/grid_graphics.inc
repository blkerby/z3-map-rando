; Match the variant offsets in ItemIcons ($8DF649). Each entry contains
; the top and bottom pairs of BG3 tilemap words, including palette and flips.
GridIcons:
    dw $207F,$207F,$207F,$207F ; No bow
    dw $2803,$2804,$2805,$2806 ; Empty bow
    dw $2803,$2807,$2808,$2806 ; Bow and arrows
    dw $2803,$2804,$2805,$2806 ; Empty silvers bow
    dw $2803,$2809,$240A,$2806 ; Silver bow and arrows
    dw $207F,$207F,$207F,$207F ; No boomerang
    dw $2C0B,$2C0C,$2C0D,$2C0E ; Blue boomerang
    dw $240B,$240C,$240D,$240E ; Red boomerang
    dw $207F,$207F,$207F,$207F ; No hookshot
    dw $240F,$2410,$2411,$2412 ; Hookshot
    dw $207F,$207F,$207F,$207F ; No bombs
    dw $2C13,$2C14,$2C18,$6C18 ; Bombs
    dw $207F,$207F,$207F,$207F ; No powder
    dw $2419,$241A,$241B,$241C ; Mushroom
    dw $201D,$201E,$201F,$2020 ; Powder
    dw $207F,$207F,$207F,$207F ; No fire rod
    dw $2421,$2422,$2411,$2423 ; Fire rod
    dw $207F,$207F,$207F,$207F ; No ice rod
    dw $2C24,$2C25,$2C11,$2C26 ; Ice rod
    dw $207F,$207F,$207F,$207F ; No bombos
    dw $2827,$2828,$E828,$E827 ; Bombos
    dw $207F,$207F,$207F,$207F ; No ether
    dw $282D,$282E,$E82E,$E82D ; Ether
    dw $207F,$207F,$207F,$207F ; No quake
    dw $282F,$2830,$E830,$E82F ; Quake
    dw $207F,$207F,$207F,$207F ; No lamp
    dw $2431,$2432,$2551,$2552 ; Lamp
    dw $207F,$207F,$207F,$207F ; No hammer
    dw $2153,$2154,$2155,$2156 ; Hammer
    dw $207F,$207F,$207F,$207F ; No flute
    dw $2157,$2158,$2159,$215A ; Shovel
    dw $2D5B,$2D5C,$2D5D,$2D5E ; Flute (inactive)
    dw $2D5B,$2D5C,$2D5D,$2D5E ; Flute (active)
    dw $207F,$207F,$207F,$207F ; No net
    dw $3D5F,$3D60,$2961,$3D62 ; Net
    dw $207F,$207F,$207F,$207F ; No book
    dw $3D63,$3D64,$3D65,$3D66 ; Book of Mudora
    dw $207F,$207F,$207F,$207F ; No bottle
    dw $2019,$201A,$201B,$201C ; Mushroom
    dw $2967,$2968,$2D69,$2D6A ; Empty bottle
    dw $256B,$656B,$256C,$256D ; Red potion
    dw $3D6B,$7D6B,$3D6C,$3D6D ; Green potion
    dw $2D6B,$6D6B,$2D6C,$2D6D ; Blue potion
    dw $296E,$696E,$2D6F,$2D70 ; Fairy
    dw $2967,$2968,$2971,$2972 ; Bee
    dw $2967,$2968,$2971,$2972 ; Good bee
    dw $207F,$207F,$207F,$207F ; No somaria
    dw $2573,$2574,$2575,$2576 ; Cane of Somaria
    dw $207F,$207F,$207F,$207F ; No byrna
    dw $2D73,$2D74,$2D75,$2D76 ; Cane of Byrna
    dw $207F,$207F,$207F,$207F ; No cape
    dw $2577,$2578,$2579,$257A ; Cape
    dw $207F,$207F,$207F,$207F ; No mirror
    dw $207F,$207F,$207F,$207F ; Unused letter
    dw $2D7B,$2D7C,$2D7D,$2D7E ; Mirror

; BG3 2bpp, one word per scanline. Color 0 is transparent, 3 is the
; black outline. The first three characters form the selection ring.
GridTiles:
    dw $0000,$0000,$0000,$0000,$0000,$0101,$0303,$0607 ; $000
    dw $0000,$0000,$0F0F,$383F,$E0FF,$87FF,$1CFC,$70F0 ; $001
    dw $0C0F,$090F,$191F,$131F,$323E,$263E,$243C,$243C ; $002
    dw $7C7C,$C7FF,$80FF,$B8FF,$FE9F,$FFCF,$7F67,$3F33 ; $003
    dw $0000,$8080,$E0E0,$30F0,$18F8,$8CFC,$C4FC,$667E ; $004
    dw $1F19,$0F0C,$0706,$0303,$0101,$0000,$0000,$0000 ; $005
    dw $E2FE,$F2FE,$F37F,$F93F,$F99F,$F9CF,$736F,$3E3E ; $006
    dw $3F3F,$A1BF,$F1FF,$31FF,$2DFF,$DFFF,$A4FC,$66FE ; $007
    dw $1E1B,$7D7F,$FBCE,$F79F,$EFFB,$3E32,$1E16,$1C1C ; $008
    dw $3F3F,$BFA1,$FFF1,$3FF1,$3FED,$FFDF,$E4BC,$E67E ; $009
    dw $1F1A,$7F7D,$CFFA,$9FF7,$FBEF,$323E,$161E,$1C1C ; $00A
    dw $0000,$0000,$7F7F,$FFC0,$BFFF,$80FF,$C0FF,$7F7F ; $00B
    dw $0000,$0000,$F8F8,$FC0C,$FCE4,$1CF4,$1CF4,$1CF4 ; $00C
    dw $0101,$0000,$0000,$0000,$0000,$0000,$0000,$0000 ; $00D
    dw $9CF4,$9CF4,$9CF4,$9CF4,$9CF4,$9CF4,$CCFC,$7878 ; $00E
    dw $0000,$0000,$0000,$0000,$0101,$0101,$0101,$0707 ; $00F
    dw $3F3F,$3F21,$3F39,$3F25,$FFFD,$FF4F,$F878,$C040 ; $010
    dw $0F0C,$1F18,$3F35,$736F,$E6DE,$CCBC,$98F8,$F0F0 ; $011
    dw $C0C0,$8080,$8080,$0000,$0000,$0000,$0000,$0000 ; $012
    dw $0000,$0101,$0707,$1D1E,$323F,$213F,$6877,$407F ; $013
    dw $F0F0,$FF9F,$FF6D,$BF73,$4EFE,$84FC,$36CE,$1AE6 ; $014
    dw $506F,$506F,$407F,$607F,$203F,$303F,$1C1F,$0707 ; $018
    dw $0303,$0E0F,$181F,$101F,$303F,$607F,$C0FF,$80FF ; $019
    dw $C0C0,$70F0,$18F8,$48B8,$EC1C,$768E,$13EF,$19E7 ; $01A
    dw $80FF,$80FF,$C0FF,$7F7B,$1F10,$1F10,$1F18,$0F0F ; $01B
    dw $01FF,$61FF,$F39F,$FE1E,$F808,$F808,$F818,$F0F0 ; $01C
    dw $0F0F,$FBFD,$F3BD,$F9BE,$FCD7,$7F63,$FFD6,$F9BF ; $01D
    dw $F0F0,$7EDE,$CFBB,$D9B7,$03FF,$E6FE,$FC1C,$E6FE ; $01E
    dw $F0BF,$E0FF,$203F,$203F,$203F,$303F,$1C1F,$0707 ; $01F
    dw $738F,$7987,$39C7,$31CF,$01FF,$03FF,$0EFE,$F8F8 ; $020
    dw $0000,$0000,$0101,$0303,$0706,$0705,$0705,$0706 ; $021
    dw $7C7C,$C6FE,$A3DF,$25DB,$91EF,$8977,$C37F,$F69E ; $022
    dw $FC6C,$F898,$F0F0,$0000,$0000,$0000,$0000,$0000 ; $023
    dw $0000,$0000,$0000,$0303,$0706,$0705,$0705,$0706 ; $024
    dw $7F7F,$417F,$E3DD,$A3DD,$9DE3,$8977,$D76F,$FC9C ; $025
    dw $F868,$F898,$F0F0,$0000,$0000,$0000,$0000,$0000 ; $026
    dw $0707,$1F1C,$3F30,$7669,$6659,$E4DB,$C5BA,$C3BC ; $027
    dw $E0E0,$F838,$3CCC,$0EF6,$06FA,$7F83,$9F61,$C739 ; $028
    dw $0707,$1F1C,$3D32,$716E,$635C,$E3DC,$C7B8,$C7B8 ; $02D
    dw $E0E0,$F838,$3CCC,$0EF6,$06FA,$07FB,$03FD,$F30D ; $02E
    dw $0707,$1F1C,$3C33,$706F,$605F,$E0DF,$C6B9,$EF90 ; $02F
    dw $E0E0,$F838,$3CCC,$0EF6,$06FA,$07FB,$13ED,$3BC5 ; $030
    dw $0303,$0706,$0704,$1F1D,$303F,$203F,$3F37,$1E17 ; $031
    dw $C0C0,$E060,$E020,$F8B8,$0CFC,$04FC,$FCEC,$78E8 ; $032
    dw $1E17,$1E17,$1C17,$1C17,$1E17,$3E33,$203F,$3F3F ; $151
    dw $F828,$F828,$38E8,$78A8,$78A8,$7CCC,$04FC,$FCFC ; $152
    dw $0707,$0C0F,$191E,$323D,$243B,$203F,$303F,$181F ; $153
    dw $FCFC,$3EF6,$9F73,$CF39,$679F,$33CF,$01FF,$0DF3 ; $154
    dw $1C1F,$3E33,$7F61,$FFC1,$FF83,$FE86,$FCCC,$7878 ; $155
    dw $05FB,$01FF,$03FF,$86FE,$CCFC,$7878,$0000,$0000 ; $156
    dw $0000,$0000,$0000,$0000,$1C1C,$3D35,$7F67,$7E43 ; $157
    dw $3C3C,$667E,$4B77,$617F,$E1DF,$CBBF,$9E7E,$30F0 ; $158
    dw $FCC7,$FC87,$FF83,$FFA8,$FFB0,$FF98,$FFC1,$7F7F ; $159
    dw $60E0,$C0C0,$F070,$F010,$F030,$E060,$C0C0,$0000 ; $15A
    dw $0000,$0000,$0303,$0E0F,$1A1F,$303F,$2E39,$6877 ; $15B
    dw $0000,$7E7E,$C2FE,$0AFE,$A27E,$06FE,$84FC,$0CFC ; $15C
    dw $407F,$507F,$417F,$407F,$417F,$637F,$3E3E,$0000 ; $15D
    dw $08F8,$D8F8,$30F0,$10F0,$50F0,$B0F0,$E0E0,$0000 ; $15E
    dw $1F1F,$3F30,$7F65,$FFCA,$FF85,$FF8A,$FF85,$FFC0 ; $15F
    dw $C0C0,$F070,$F818,$FCAC,$FE56,$FFA3,$FF5D,$F735 ; $160
    dw $7F60,$3F3C,$1F1E,$333E,$637F,$477F,$4C7C,$7878 ; $161
    dw $EF6D,$DFDB,$BEB6,$FCEC,$F818,$F0F0,$0000,$0000 ; $162
    dw $3F3F,$607F,$407F,$4778,$4778,$407F,$407F,$407F ; $163
    dw $FCFC,$04FC,$04FC,$E41C,$E41C,$04FC,$04FC,$04FC ; $164
    dw $457F,$407F,$407F,$4F7F,$5F78,$4F7F,$607F,$3F3F ; $165
    dw $54FC,$04FC,$04FC,$FCFC,$F808,$FCFC,$04FC,$FCFC ; $166
    dw $0F0F,$1F18,$1F13,$1F10,$1F18,$3F37,$7C6C,$7858 ; $167
    dw $F0F0,$F818,$F8C8,$F808,$F818,$FCEC,$7E56,$7E6A ; $168
    dw $7050,$7050,$7050,$7050,$7C5C,$7F67,$3F38,$0F0F ; $169
    dw $3E22,$3E22,$3E22,$7E6A,$7E5A,$FEE6,$FC1C,$F0F0 ; $16A
    dw $0F0F,$1F18,$1F13,$1F10,$1F18,$3F37,$7C6C,$6F57 ; $16B
    dw $6758,$605F,$605F,$605F,$615E,$7867,$3F38,$0F0F ; $16C
    dw $E61A,$5EA2,$1EE2,$16EA,$26DA,$1EE6,$FC1C,$F0F0 ; $16D
    dw $0F0F,$1F18,$1F13,$1F10,$1F18,$3E37,$7C6F,$7F52 ; $16E
    dw $7F53,$7E55,$7E5B,$7C57,$7F5D,$7F67,$3F39,$0F0F ; $16F
    dw $FECA,$7EAA,$7EDA,$3EEA,$FE7A,$FE66,$FC5C,$F0F0 ; $170
    dw $7F5F,$7F59,$7E5D,$7457,$7F5D,$7F67,$3F38,$0F0F ; $171
    dw $FEE2,$FE22,$FE62,$7EE2,$FE5A,$FEE6,$FC1C,$F0F0 ; $172
    dw $0000,$0101,$0303,$0203,$0203,$0203,$0607,$0407 ; $173
    dw $FCFC,$86FE,$03FF,$31FF,$79FF,$59DF,$F17F,$61BF ; $174
    dw $0C0F,$1A1D,$313F,$637F,$C6FE,$8CFC,$98F8,$F0F0 ; $175
    dw $73BF,$7EFE,$C0C0,$0000,$0000,$0000,$0000,$0000 ; $176
    dw $0000,$F9F9,$8FFF,$E09F,$F8E7,$DEB9,$E7DE,$615F ; $177
    dw $E0E0,$B0F0,$10F0,$10F0,$38F8,$68B8,$C878,$88F8 ; $178
    dw $605F,$E0DF,$C0BF,$C0BF,$C0BF,$F1CE,$7F70,$1F1F ; $179
    dw $0CFC,$87FF,$41FF,$E33D,$FF63,$FE7E,$C0C0,$8080 ; $17A
    dw $0F0F,$181F,$333F,$677D,$CFFA,$9FF4,$9EF9,$9DF3 ; $17B
    dw $F0F0,$18F8,$CCFC,$E63E,$B35F,$79CF,$F98F,$F92F ; $17C
    dw $9BF6,$CFF8,$677D,$333F,$1E1F,$0407,$0407,$0707 ; $17D
    dw $F96F,$F3DF,$E6BE,$CCFC,$78F8,$20E0,$20E0,$E0E0 ; $17E
