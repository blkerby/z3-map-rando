; Speed up message display:
; - Draw every message at speed 0, a whole row per frame, by ignoring the
;   parameter of the text-speed command.
; - Remove the input cooldown ($1CE9) at page breaks, message endings, and
;   choice prompts. Each routine plays the "ready" chime on its first frame and
;   accepts a newly pressed button from that frame on. Vanilla reloads the
;   cooldown after each press, which arms the chime for the next stop.
lorom

; Replaces the countdown that follows the cooldown check (LDA $1CE9 : BEQ).
macro ready_for_input(check_input)
    STZ.w $1CE9
    LDA.b #$24 ; SFX3.24
    STA.w $012F
    BRA <check_input>
endmacro

; RenderText_Choose2LowOr3
org $8EF709
hook_wait_for_lower_choice:
    %ready_for_input(return_check_lower_choice)

org $8EF718
return_check_lower_choice:

; RenderText_Choose3
org $8EF872
hook_wait_for_three_way_choice:
    %ready_for_input(return_check_three_way_choice)

org $8EF881
return_check_three_way_choice:

; RenderText_Choose1or2
org $8EF8EA
hook_wait_for_upper_choice:
    %ready_for_input(return_check_upper_choice)

org $8EF8F9
return_check_upper_choice:

; RenderText_SetSpeed: the parameter was loaded into A; zero the speed and the
; current draw delay instead of storing it.
org $8EFACC
hook_set_text_speed:
    STZ.w $1CD6
    STZ.w $1CD5

; RenderText_PauseForInput
org $8EFB81
hook_wait_for_page_input:
    %ready_for_input(return_check_page_input)

org $8EFB90
return_check_page_input:

; RenderText_Terminate
org $8EFBAC
hook_wait_for_closing_input:
    %ready_for_input(return_check_closing_input)

org $8EFBBB
return_check_closing_input:
