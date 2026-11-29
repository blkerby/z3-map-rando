; Speed up message display:
; - Draw every message at speed 0, a whole row per frame, by ignoring the
;   parameter of the text-speed command.
; - Shorten the input cooldown at each pause and at the end of a message
;   ($1CE9) from 28 frames to 10. The "ready" chime still plays as the counter
;   reaches 1, and advancing still requires a new button press.
lorom

!InputCooldown = $0A

; RenderText_SetSpeed: the parameter was loaded into A; zero the speed and the
; current draw delay instead of storing it.
org $8EFACC
hook_set_text_speed:
    STZ.w $1CD6
    STZ.w $1CD5

; RenderText_PauseForInput: cooldown after a press advances past a pause.
org $8EFBA1
hook_reset_pause_input_cooldown:
    LDA.b #!InputCooldown

; RenderText_Terminate: cooldown after a press closes the message.
org $8EFBC6
hook_reset_terminate_input_cooldown:
    LDA.b #!InputCooldown

; RenderText_InitialSettings: cooldown at the start of each message.
org $8EFD20
hook_initialize_input_cooldown:
    db !InputCooldown
