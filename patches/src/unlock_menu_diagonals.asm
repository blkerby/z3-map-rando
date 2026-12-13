lorom

; After the Start check, skip the $BD release lock. The direction tests
; already use new presses in $F4, so holding one direction won't repeat
; it or block a press on the other axis.
org $8DDF22
hook_inventory_cursor_input:
    BEQ return_inventory_cursor_input
org $8DDF33
return_inventory_cursor_input:
