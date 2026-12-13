lorom

; After the Start check, skip the $BD release lock. The direction tests
; already use new presses in $F4, so holding one direction won't repeat
; it or block a press on the other axis.
org $8DDF22
hook_inventory_cursor_input:
    BEQ return_inventory_cursor_input
org $8DDF33
return_inventory_cursor_input:

; After moving vertically, test the horizontal presses in $F4 too.
; Each axis uses its normal movement routine, including empty-slot handling.
org $8DDF52
hook_inventory_after_up:
    BRA return_inventory_horizontal_input
org $8DDF5D
hook_inventory_after_down:
    NOP
    NOP
assert pc() == $8DDF5F
return_inventory_horizontal_input:

; Even without a horizontal press, the vertical step may have moved the
; cursor. Compare against the original slot in $00 for sound and blinking.
org $8DDF6E
hook_inventory_without_horizontal_input:
    BEQ return_inventory_compare_slot
org $8DDF77
return_inventory_compare_slot:
