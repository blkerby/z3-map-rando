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
    dw $3019,$301A,$301B,$301C ; Mushroom given to the Witch (!GivenMushroom)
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
