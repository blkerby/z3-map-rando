; Prevent invalid overworld transitions when Link leaves the loaded area.
lorom
incsrc "symbols.inc"

!free_space_bank_a0_start = $A0F300
!free_space_bank_a0_end = $A0F400

; Bit 7 of the saved gameplay module marks a death with no safe revival point.
!SkipRevival = $80

; Exclusive upper bounds, in world pixels. Drowning restores old camera
; limits, so keep the loaded area's bounds separate from the camera.
!MinX = $7FF196
!MaxX = $7FF198
!MinY = $7FF19A
!MaxY = $7FF19C

; LoadGraphicsAndScreenSize has 16-bit A/X/Y and the Map16 mask in A.
org $82AA6E
hook_load_overworld_size:
    JSL CacheOverworldBounds

; LoadSpecialOverworld has 16-bit A and 8-bit X/Y. Camera limits are ready.
org $82E712
hook_load_special_overworld_camera:
    JSL CacheSpecialOverworldBounds
    NOP

; Player control has 8-bit A/X/Y. LoadChrHalfSlot overwrites X and the
; following camera routine loads A. Both checks preserve X/Y and scratch.
org $82A4C3
hook_update_overworld_camera:
    JML CheckLoadedOverworldArea
return_update_overworld_camera:

; ScrollToLand has updated both coordinates. A16 holds Y, X/Y are 8-bit,
; and $00/$02 hold the movement deltas for the camera.
org $82B4BC
hook_scroll_to_land:
    JML CheckDrowningPosition
return_scroll_to_land:

; Both handlers can exit through this RTS after switching to death mode.
org $82A4E2
return_exit_overworld_control:

; The bottle scan initializes 8-bit X and A. The no-Fairy path uses neither.
org $89F40B
hook_check_revival_fairy:
    JML CheckRevivalModule
return_check_revival_fairy:

org $89F42A
return_game_over_without_fairy:

org !free_space_bank_a0_start
CacheOverworldBounds:
    STA.w $070A                 ; Run hi-jacked instruction

    ; Ordinary areas are square. The Map16 mask is the last tile's origin.
    LDA.w $0708
    STA.l !MinY
    CLC
    ADC.w $070A
    ADC.w #$0010
    STA.l !MaxY
    LDA.w $070C
    ASL A
    ASL A
    ASL A
    STA.l !MinX
    CLC
    ADC.w $070A
    ADC.w #$0010
    STA.l !MaxX
    LDA.w $070A
    LSR A                       ; Run hi-jacked instruction
    RTL

CacheSpecialOverworldBounds:
    STA.w $0616                 ; Run hi-jacked instruction

    ; Include the full 256x224 viewport at maximum scroll.
    LDA.w $0604
    STA.l !MinX
    LDA.w $0606
    CLC
    ADC.w #$0100
    STA.l !MaxX
    LDA.w $0600
    STA.l !MinY
    LDA.w $0602
    CLC
    ADC.w #$00E0
    STA.l !MaxY
    SEP #$20                    ; Run hi-jacked instruction
    RTL

CheckLoadedOverworldArea:
    ; Link can change modules during player control. Only check $09/$00 and $0B/$00.
    REP #$20
    LDA.b $10
    CMP.w #$000B
    BEQ .check
    CMP.w #$0009
    BNE .continue
.check
    JSR CheckOverworldPosition
    BCS DieOutsideOverworldArea

.continue
    SEP #$20
    JSL $80E43A                 ; Run hi-jacked instruction
    JML return_update_overworld_camera

CheckDrowningPosition:
    JSR CheckOverworldPosition
    BCS .interrupted
    CMP.l $7EC184               ; Run hi-jacked instruction
    JML return_scroll_to_land
.interrupted
    SEP #$20
    STZ.b $4B                   ; End drowning invisibility before the death animation.
    BRA DieOutsideOverworldArea

; A16. Return carry set outside the area, or clear with Link's Y in A.
CheckOverworldPosition:
    LDA.b $22
    CMP.l !MinX
    BCC .outside
    CMP.l !MaxX
    BCS .outside
    LDA.b $20
    CMP.l !MinY
    BCC .outside
    CMP.l !MaxY
    RTS

.outside
    SEC
    RTS

DieOutsideOverworldArea:
    SEP #$20
    ; Mirror lethal damage at $8780D5, marking the saved module as unsafe.
    LDA.b $1C
    STA.l $7EC211
    LDA.b $1D
    STA.l $7EC212
    LDA.b $10
    ORA.b #!SkipRevival
    STA.w $010C
    LDA.b #$12
    STA.b $10
    LDA.b #$01
    STA.b $11
    LDA.b #$00
    STA.w $031F
    STA.l $7EF372
    STA.l $7EF36D
    JML return_exit_overworld_control

CheckRevivalModule:
    LDA.w $010C
    BMI .skip

    ; Run hi-jacked instructions:
    LDX.b #$00
    LDA.b #$06

    JML return_check_revival_fairy

.skip
    AND.b #$7F
    STA.w $010C
    JML return_game_over_without_fairy
assert pc() <= !free_space_bank_a0_end
