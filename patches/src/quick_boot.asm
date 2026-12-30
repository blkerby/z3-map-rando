; Skip the title, file select, and name entry: start a new game in save slot 1
; as soon as the intro has initialized memory. Applied only for editor launches.
lorom
incsrc "symbols.inc"

!free_space_bank_a0_start = $A0AE60
!free_space_bank_a0_end = $A0AF00

; Intro_InitializeDefaultGFX has 8-bit A/X/Y and has finished clearing WRAM and
; loading the default graphics. The Triforce scene before file select also runs
; it, after saving and quitting or at the end of the attract sequence.
org $8CC265
hook_initialize_intro_graphics:
    JML StartNewGame

org !free_space_bank_a0_start
; Returns to Intro_InitializeDefaultGFX's caller, replacing the rest of the
; intro during boot (module $00). A/X/Y are 8-bit.
StartNewGame:
    ; Run hi-jacked instructions:
    STZ.w $0AA6
    INC.b $11

    LDA.b $10
    BEQ .boot
    RTL

.boot
    ; File select normally expands the enemy damage table into WRAM.
    JSL $82FBD5               ; DecompressEnemyDamageSubclasses

    ; Erase slot 1, as name entry does, then initialize it as a new save.
    REP #$30
    LDA.w #$0000
    TAX
.erase_next
    STA.l $700000,X
    INX
    INX
    CPX.w #$0500
    BNE .erase_next
    STZ.b $C8                 ; InitializeSaveFile reads both bytes of the slot index.
    SEP #$30
    JSL $8CDB3E               ; InitializeSaveFile

    ; InitializeSaveFile ends by returning to file select. Cancel its sound
    ; effect and raster request; CopySaveToWRAM sets the file-load module.
    STZ.w $012E
    STZ.w $0128
    STZ.b $00                 ; Slot 1's SRAM offset.
    STZ.b $01
    JSL $8CCEB2               ; CopySaveToWRAM
    JSL !EndRain
    RTL

assert pc() <= !free_space_bank_a0_end
