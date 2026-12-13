; Flip the white corner pixel and its two black neighbors to form a
; centered 2x2 square with a black outline and transparent corners.
!Placeholder = "$3D7F,$7D7F,$BD7F,$FD7F"

; Match the variant offsets in ItemIcons ($8DF649). Each entry contains
; the top and bottom pairs of BG3 tilemap words, including palette and flips.
GridIcons:
    dw !Placeholder            ; No bow
    dw $280D,$2804,$2805,$2824 ; Empty bow
    dw $2803,$2807,$2808,$2806 ; Bow and arrows
    dw $280D,$2804,$2805,$2824 ; Empty silvers bow
    dw $2803,$2809,$240A,$2806 ; Silver bow and arrows
    dw !Placeholder            ; No boomerang
    dw $2C0B,$2C0C,$207F,$2C0E ; Blue boomerang
    dw $240B,$240C,$207F,$240E ; Red boomerang
    dw !Placeholder            ; No hookshot
    dw $240F,$2410,$2411,$2412 ; Hookshot
    dw !Placeholder            ; No bombs
    dw $2C13,$2C14,$2C18,$6C18 ; Bombs
    dw !Placeholder            ; No powder
    dw $2419,$241A,$241B,$241C ; Mushroom
    dw $201D,$201E,$201F,$2020 ; Powder
    dw !Placeholder            ; No fire rod
    dw $2421,$2422,$2411,$2423 ; Fire rod
    dw !Placeholder            ; No ice rod
    dw $2C21,$2C25,$2C11,$2C26 ; Ice rod
    dw !Placeholder            ; No bombos
    dw $2827,$2828,$E828,$E827 ; Bombos
    dw !Placeholder            ; No ether
    dw $282D,$282E,$E82E,$E82D ; Ether
    dw !Placeholder            ; No quake
    dw $282F,$2830,$E830,$E82F ; Quake
    dw !Placeholder            ; No lamp
    dw $2431,$2432,$2551,$2552 ; Lamp
    dw !Placeholder            ; No hammer
    dw $2153,$2154,$2155,$2156 ; Hammer
    dw !Placeholder            ; No flute
    dw $2157,$2158,$2159,$215A ; Shovel
    dw $2D5B,$2D5C,$2D5D,$2D5E ; Flute (inactive)
    dw $2D5B,$2D5C,$2D5D,$2D5E ; Flute (active)
    dw !Placeholder            ; No net
    dw $3D5F,$3D60,$2961,$3D62 ; Net
    dw !Placeholder            ; No book
    dw $3D63,$3D64,$3D65,$3D66 ; Book of Mudora
GridBottleIcons:
    dw !Placeholder            ; No bottle
    dw $2019,$201A,$201B,$201C ; Mushroom
    dw $2967,$2968,$2D69,$2D6A ; Empty bottle
    dw $256B,$656B,$256C,$256D ; Red potion
    dw $3D6B,$7D6B,$3D6C,$3D6D ; Green potion
    dw $2D6B,$6D6B,$2D6C,$2D6D ; Blue potion
    dw $296E,$696E,$2D6F,$2D70 ; Fairy
    dw $2967,$2968,$2971,$2972 ; Bee
    dw $2967,$2968,$2971,$2972 ; Good bee
    dw !Placeholder            ; No somaria
    dw $2573,$2574,$2575,$2576 ; Cane of Somaria
    dw !Placeholder            ; No byrna
    dw $2D73,$2D74,$2D75,$2D76 ; Cane of Byrna
    dw !Placeholder            ; No cape
    dw $2577,$2578,$2579,$257A ; Cape
    dw !Placeholder            ; No mirror
    dw $207F,$207F,$207F,$207F ; Unused letter
    dw $2D7B,$2D7C,$2D7D,$2D7E ; Mirror

; BG3 2bpp, one word per scanline. Color 0 is transparent, 3 is the
; black outline. The first three characters form the selection ring.
GridTiles:
    dw $0000,$0000,$0000,$0000,$0101,$0203,$0407,$080F ; $000
    dw $0000,$0F0F,$303F,$C0FF,$07FF,$38F8,$40C0,$8080 ; $001
    dw $111F,$121E,$243C,$243C,$447C,$4878,$4878,$4878 ; $002
    dw $3838,$477F,$80FF,$B8FF,$F697,$7949,$3C24,$1F13 ; $003
    dw $0000,$0000,$C0C0,$20E0,$10F0,$88F8,$447C,$243C ; $004
    dw $0F09,$0704,$0302,$0101,$0000,$0000,$0000,$0000 ; $005
    dw $A2BE,$929E,$D25E,$E92F,$F99F,$794F,$322E,$1C1C ; $006
    dw $1F1F,$213F,$D1DF,$31FF,$2DFF,$DAFA,$A4FC,$64FC ; $007
    dw $0E0B,$3537,$7B4E,$F59D,$6E7A,$1E12,$1C14,$0808 ; $008
    dw $1F1F,$3F21,$DFD1,$3FF1,$3FED,$FADA,$E4BC,$E47C ; $009
    dw $0F0A,$3735,$4F7A,$9DF5,$7A6E,$121E,$141C,$0808 ; $00A
    dw $0000,$0000,$3F3F,$7F40,$BFFF,$80FF,$407F,$3F3F ; $00B
    dw $0000,$0000,$F0F0,$F808,$FCE4,$1CF4,$1CF4,$1CF4 ; $00C
    dw $3838,$477F,$80FF,$B8FF,$F697,$7949,$3C24,$1E12 ; $00D
    dw $9CF4,$9CF4,$9CF4,$9CF4,$9CF4,$9CF4,$4878,$3030 ; $00E
    dw $0000,$0000,$0000,$0000,$0000,$0101,$0101,$0303 ; $00F
    dw $1F1F,$3F21,$1F19,$3F25,$BFBD,$FA4A,$F070,$C040 ; $010
    dw $0704,$0F08,$1F15,$322E,$645C,$C8B8,$90F0,$6060 ; $011
    dw $8080,$8080,$0000,$0000,$0000,$0000,$0000,$0000 ; $012
    dw $0000,$0000,$0303,$0D0E,$121F,$213F,$2837,$407F ; $013
    dw $6060,$F292,$FF6D,$BE72,$4CFC,$84FC,$34CC,$1AE6 ; $014
    dw $506F,$506F,$407F,$203F,$203F,$101F,$0C0F,$0303 ; $018
    dw $0101,$0607,$080F,$101F,$101F,$203F,$407F,$80FF ; $019
    dw $8080,$60E0,$10F0,$48B8,$E818,$748C,$12EE,$19E7 ; $01A
    dw $80FF,$80FF,$407F,$3F3B,$1F10,$1F10,$0F08,$0707 ; $01B
    dw $01FF,$61FF,$F29E,$FC1C,$F808,$F808,$F010,$E0E0 ; $01C
    dw $0606,$4B4D,$F3BD,$E9AE,$7C57,$3F23,$7F56,$E9AF ; $01D
    dw $A0A0,$74D4,$CEBA,$D9B7,$02FE,$E4FC,$F818,$E4FC ; $01E
    dw $F0BF,$607F,$203F,$203F,$203F,$101F,$0C0F,$0303 ; $01F
    dw $728E,$7987,$39C7,$31CF,$01FF,$02FE,$0CFC,$F0F0 ; $020
    dw $0000,$0000,$0000,$0101,$0302,$0705,$0705,$0302 ; $021
    dw $3838,$447C,$A2DE,$25DB,$91EF,$8977,$C27E,$F49C ; $022
    dw $F868,$F090,$6060,$0000,$0000,$0000,$0000,$0000 ; $023
    dw $223E,$929E,$D25E,$E92F,$F99F,$794F,$322E,$1C1C ; $024
    dw $3E3E,$417F,$635D,$A3DD,$9DE3,$8977,$D66E,$F898 ; $025
    dw $F868,$F090,$6060,$0000,$0000,$0000,$0000,$0000 ; $026
    dw $0303,$0F0C,$1F10,$3629,$6659,$645B,$C5BA,$C3BC ; $027
    dw $C0C0,$F030,$38C8,$0CF4,$06FA,$7E82,$9F61,$C739 ; $028
    dw $0303,$0F0C,$1D12,$312E,$635C,$635C,$C7B8,$C7B8 ; $02D
    dw $C0C0,$F030,$38C8,$0CF4,$06FA,$06FA,$03FD,$F30D ; $02E
    dw $0303,$0F0C,$1C13,$302F,$605F,$605F,$C6B9,$EF90 ; $02F
    dw $C0C0,$F030,$38C8,$0CF4,$06FA,$06FA,$13ED,$3BC5 ; $030
    dw $0101,$0302,$0704,$0F0D,$101F,$203F,$1F17,$1E17 ; $031
    dw $8080,$C040,$E020,$F0B0,$08F8,$04FC,$F8E8,$78E8 ; $032
    dw $1E17,$1E17,$1C17,$1C17,$1E17,$1E13,$203F,$1F1F ; $151
    dw $F828,$F828,$38E8,$78A8,$78A8,$78C8,$04FC,$F8F8 ; $152
    dw $0303,$0407,$090E,$121D,$243B,$203F,$101F,$080F ; $153
    dw $C8C8,$3CF4,$9E72,$CF39,$669E,$32CE,$01FF,$0DF3 ; $154
    dw $0C0F,$1E13,$3F21,$7F41,$FE82,$FC84,$7848,$3030 ; $155
    dw $05FB,$01FF,$02FE,$84FC,$4878,$3030,$0000,$0000 ; $156
    dw $0000,$0000,$0000,$0000,$0808,$1C14,$3D25,$7E43 ; $157
    dw $1818,$243C,$4A76,$213F,$615F,$CABE,$9474,$20E0 ; $158
    dw $7C47,$FC87,$FF83,$FFA8,$FFB0,$FF98,$7F41,$3E3E ; $159
    dw $40C0,$8080,$E060,$F010,$E020,$C040,$8080,$0000 ; $15A
    dw $0000,$0000,$0101,$0607,$0A0F,$101F,$2E39,$2837 ; $15B
    dw $0000,$3C3C,$C2FE,$0AFE,$A27E,$04FC,$84FC,$08F8 ; $15C
    dw $407F,$507F,$417F,$407F,$417F,$223E,$1C1C,$0000 ; $15D
    dw $08F8,$D0F0,$20E0,$10F0,$50F0,$A0E0,$4040,$0000 ; $15E
    dw $0F0F,$1F10,$3F25,$7F4A,$FF85,$FF8A,$FF85,$7F40 ; $15F
    dw $8080,$E060,$F010,$F8A8,$FC54,$FEA2,$FF5D,$E725 ; $160
    dw $3F20,$1F1C,$0F0E,$131E,$233F,$447C,$4878,$3030 ; $161
    dw $C745,$8E8A,$9C94,$F8E8,$F010,$E0E0,$0000,$0000 ; $162
    dw $1F1F,$203F,$407F,$4778,$4778,$407F,$407F,$407F ; $163
    dw $F8F8,$04FC,$04FC,$E41C,$E41C,$04FC,$04FC,$04FC ; $164
    dw $457F,$407F,$407F,$4F7F,$5F78,$4F7F,$203F,$1F1F ; $165
    dw $54FC,$04FC,$04FC,$F8F8,$F808,$F8F8,$04FC,$F8F8 ; $166
    dw $0707,$0F08,$1F13,$1F10,$0F08,$1F17,$3828,$7050 ; $167
    dw $E0E0,$F010,$F8C8,$F808,$F010,$F8E8,$7C54,$3E2A ; $168
    dw $7050,$7050,$7050,$7050,$7858,$3F27,$1F18,$0707 ; $169
    dw $3E22,$3E22,$3E22,$3E2A,$7E5A,$FCE4,$F818,$E0E0 ; $16A
    dw $0707,$0F08,$1F13,$1F10,$0F08,$1F17,$3828,$6F57 ; $16B
    dw $6758,$605F,$605F,$605F,$615E,$3827,$1F18,$0707 ; $16C
    dw $E61A,$5EA2,$1EE2,$16EA,$26DA,$1CE4,$F818,$E0E0 ; $16D
    dw $0707,$0F08,$1F13,$1F10,$0F08,$1E17,$3C2F,$7F52 ; $16E
    dw $7F53,$7E55,$7E5B,$7C57,$7F5D,$3F27,$1F19,$0606 ; $16F
    dw $FECA,$7EAA,$7EDA,$3EEA,$DE5A,$FC64,$F858,$A0A0 ; $170
    dw $7656,$7F59,$7655,$7457,$7F5D,$3F27,$1F18,$0707 ; $171
    dw $FEE2,$FE22,$FE62,$7EE2,$FE5A,$FCE4,$F818,$E0E0 ; $172
    dw $0000,$0000,$0101,$0203,$0203,$0203,$0203,$0407 ; $173
    dw $7878,$84FC,$02FE,$31FF,$49CF,$49CF,$D15F,$61BF ; $174
    dw $0407,$0A0D,$111F,$223E,$447C,$88F8,$90F0,$6060 ; $175
    dw $72BE,$4CCC,$8080,$0000,$0000,$0000,$0000,$0000 ; $176
    dw $0000,$7070,$8FFF,$E09F,$7867,$DEB9,$675E,$615F ; $177
    dw $4040,$A0E0,$10F0,$10F0,$30F0,$68B8,$C878,$88F8 ; $178
    dw $605F,$605F,$C0BF,$C0BF,$C0BF,$714E,$3F30,$0F0F ; $179
    dw $08F8,$86FE,$41FF,$E33D,$FE62,$DC5C,$8080,$0000 ; $17A
    dw $0707,$080F,$131F,$273D,$4F7A,$9FF4,$9EF9,$9DF3 ; $17B
    dw $E0E0,$10F0,$C8F8,$E43C,$B25E,$79CF,$F98F,$F92F ; $17C
    dw $9BF6,$4F78,$273D,$131F,$0E0F,$0407,$0407,$0303 ; $17D
    dw $F96F,$F2DE,$E4BC,$C8F8,$70F0,$20E0,$20E0,$C0C0 ; $17E
    dw $0000,$0000,$0000,$0000,$0000,$0000,$0101,$0302 ; $17F
