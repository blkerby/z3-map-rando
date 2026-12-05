; Speed up message display:
; - Draw every message at speed 0, a whole row per frame, by ignoring the
;   parameter of the text-speed command.
; - Limit the input cooldown at page breaks to two frames. Message endings
;   use the full 28-frame cooldown.
lorom

; RenderText_SetSpeed: the parameter was loaded into A; zero the speed and the
; current draw delay instead of storing it.
org $8EFACC
hook_set_text_speed:
    STZ.w $1CD6
    STZ.w $1CD5

; RenderText_PauseForInput reloads the full cooldown after advancing a page.
org $8EFB7C
hook_wait_for_page_input:
    LDA.w $1CE9
    BEQ return_accept_page_input
    CMP.b #$02
    BCC .count_down
    LDA.b #$02

.count_down
    ; Run hi-jacked instructions:
    DEC A
    STA.w $1CE9
    CMP.b #$01

    BEQ return_play_text_ready_chime
    RTS
assert pc() == $8EFB90

org $8EFB90
return_accept_page_input:

; The message terminator's ready chime also returns to the renderer.
org $8EFBB4
return_play_text_ready_chime:
