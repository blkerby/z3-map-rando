; Draw the HUD hearts with BG3 palette 6, whose color 3 the patcher sets to the
; customized heart color. Vanilla draws them with palette 1, whose red is also
; used by the "LIFE" label.
;
; Palette 6 is the text palette: text glyphs use its dark navy color 1 and white
; color 2, leaving color 3 free. The heart tiles use 1 for red, 2 for white, and
; 3 for black, so the patcher swaps their indices 1 and 3 (ui_graphics.asm).
; Black then shows as the (darkened) navy.
lorom

incsrc "symbols.inc"

; Empty, current-health, and refill-animation heart tilemap words.
org $8DFA1D
    dw $38A2, $38A2, $38A2
    dw $38A2, $38A1, $38A0
    dw $38A3, $38A4, $38A3, $38A0

; Darken palette 6's navy from #000070 to #000040, closer to the black
; it replaces in empty hearts.
org $9BD692
    dw $2000
