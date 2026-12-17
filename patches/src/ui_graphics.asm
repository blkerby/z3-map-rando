; Load the common BG3 UI characters (vanilla sheets $6A, $6B and $69: the HUD,
; menu font and kana) with one DMA from characters the patcher composes, instead
; of decompressing each sheet. The patcher adds the HUD key tiles, the swapped
; heart colors, the Y badge, and Grid quickswap's characters when Grid is
; enabled.
lorom
incsrc "symbols.inc"

!free_space_bank_af_start = $AF8000
!free_space_bank_af_end = $AF9830

; LoadDefaultGraphics: replace the uploads of sheets $6A, $6B and $69.
org $80E362
hook_upload_ui_sheets:
    SEP #$20                   ; Run hi-jacked instruction
    JSL UploadUiCharacters
    BRA return_upload_ui_sheets
org $80E379
return_upload_ui_sheets:

org !free_space_bank_af_start
UiCharacters:
assert UiCharacters == !UiCharacters
skip $1800

assert pc() <= !UploadUiCharacters
org !UploadUiCharacters
UploadUiCharacters:
    PHP
    SEP #$20
    LDA.b #$80
    STA.w $2115
    LDA.b #UiCharacters>>16
    STA.w $4304
    REP #$20
    LDA.w #$7000
    STA.w $2116
    LDA.w #$1801
    STA.w $4300
    LDA.w #UiCharacters&$FFFF
    STA.w $4302
    LDA.w #$1800
    STA.w $4305
    SEP #$20
    LDA.b #$01
    STA.w $420B
    PLP
    RTL
assert UploadUiCharacters == !UploadUiCharacters

assert pc() <= !free_space_bank_af_end
