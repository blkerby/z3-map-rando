; Healing Great Fairies (sprite $C8) refill Link's magic along with his health.
; When the healing cloud reaches Link, vanilla adds $A0 to the pending health in
; $7EF372. This stores $A0 there and $80 (a full meter) in the pending magic in
; $7EF373, in one 16-bit write. Storing keeps a pending refill from overflowing.
; The cloud waits only for health, and any remaining magic keeps refilling after
; Link is released.

lorom

org $9DC475 ; FairyCloud_ApproachLink, with A16
    LDA.w #$80A0
    BRA return_store_refills
assert pc() == $9DC47A

org $9DC47D
return_store_refills:
