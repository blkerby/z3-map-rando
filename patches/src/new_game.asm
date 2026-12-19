; New saves begin with the configured inventory, resources, and Zelda progress.
; A new save first loads at Link's House, or at the start location when the
; patcher provides one. Restart choices use the saved world, or the Light World
; until the Pyramid is visited.
lorom
incsrc "symbols.inc"

!free_space_bank_a0_start_1 = $A0F900
!free_space_bank_a0_end_1 = $A0FB00
!free_space_bank_a0_start_2 = $A08318
!free_space_bank_a0_end_2 = $A08380
!free_space_bank_b0_start = $B0815C
!free_space_bank_b0_end = $B081AD

; InitializeSaveFile has 16-bit A/X/Y and X holds the selected SRAM slot's
; offset. Set progress before vanilla calculates the save checksum.
org $8CDBBC
hook_initialize_save_checksum:
    JSL InitializeGameState

; File loading and spawn dispatch have 8-bit A/X/Y. The vanilla loaders
; clobber these registers; no additional direct-page scratch is used.
org $8280A2
hook_select_starting_location:
    JML SelectStartingLocation

org $828496
hook_load_selected_spawn:
    JML LoadSelectedSpawn

; After the arrival iris opens, Link walks out of the exit's doorway unless he
; arrives from Agahnim's room ($A0 = $0020). Arriving at the start location
; ($A0 = $FFFF) also skips the walk. A is 8-bit.
org $829946
hook_select_doorway_walk:
    JML SelectDoorwayWalk
org $829950
return_walk_from_doorway:
org $82995A
return_skip_doorway_walk:

; Module08_02_LoadAndAdvance has 8-bit A once the screen is built and returns
; to the module dispatcher. X and Y are not used.
org $82EB20
hook_select_overworld_arrival:
    JSL SelectOverworldArrival
    RTS

; LoadSpecialOverworld has 8-bit A/X/Y after loading the special area's exit
; record, then reads $A0 with 16-bit A.
org $82E670
hook_load_special_overworld_position:
    JSL LoadSpecialStartPosition

; Module09_1C has faded into the next area, with 8-bit A, and Link walks in
; from the edge. X and Y are not used.
org $82B0DA
hook_select_special_entry_walk:
    JSL SelectSpecialEntryWalk

; Zelda and the Old Man must not substitute a checkpoint for a dungeon retry.
org $89F5AF
hook_select_dungeon_death_spawn:
    BRA return_check_death_dungeon
org $89F5B7
return_check_death_dungeon:

org $82D6EB
hook_select_underworld_restart:
    BRA return_check_underworld_restart
org $82D6F4
return_check_underworld_restart:

; In the secret passage, fill Uncle's sword and shield slots with copies of
; his head and body tiles, as in the six-entry pose after the handoff.
org $8DD313
    dw  0, -28 : db $08, $0E, $00, $02
    dw -8, -19 : db $20, $0C, $00, $02
    dw  8, -19 : db $20, $4C, $00, $02

; Progress advances monotonically; preserve the receipt/dialogue accumulator and flags.
org $85DF67
hook_receive_uncle_equipment:
    JSL AdvanceGameProgress
org $85DF6B
return_finish_uncle_equipment:

; Keep Zelda available regardless of sword level.
org $85EBCF
hook_initialize_zelda_spawn:
    BRA return_initialize_zelda_spawn
org $85EBD7
return_initialize_zelda_spawn:

; Sanctuary's standing Zelda must not duplicate the Zelda follower.
; Sprite preparation has 8-bit A/X/Y; only A and flags are clobbered.
org $85EC07
hook_check_sanctuary_zelda_spawn:
    JML CheckSanctuaryZeldaSpawn
return_check_sanctuary_zelda_spawn:

org $85EC0F
return_remove_sanctuary_zelda:

; The preceding follower check still suppresses a duplicate castle Zelda.
org $85EC40
hook_check_castle_zelda_spawn:
    RTS

org $85EDE1
hook_complete_zelda_rescue:
    JSL AdvanceGameProgress
org $85EDE5
return_finish_zelda_rescue:

; Priest preparation has 8-bit A/X/Y; its progress checks only clobber A.
; Entering Sanctuary unlocks its spawn and always initializes a living priest.
org $85DA49
hook_initialize_sanctuary_priest:
    JML RecordSanctuaryVisit
org $85DA67
return_initialize_living_priest:

org $85DA7B
hook_select_priest_sequence:
    BRA return_check_priest_follower
org $85DA8F
return_check_priest_follower:

org !free_space_bank_a0_start_1
InitializeGameState:
    PHB
    PHX
    TXA
    CLC
    ADC.w #$0340
    TAY
    LDX.w #StartingState&$FFFF
    LDA.w #$004F
    MVN $70,StartingState>>16
    PLX
    SEP #$20
    LDA.l StartingState+$50
    STA.l $7003C5,X
    ; The starting shield sets !HighestShield ($7EF422).
    LDA.l StartingState+$1A
    STA.l $700422,X
    ; Fast Ganon opens the Pyramid hole (overworld event bit of area $5B).
    LDA.l !FastGanon
    BEQ .pyramid_closed
    LDA.l $7002DB,X
    ORA.b #$20
    STA.l $7002DB,X
.pyramid_closed
    REP #$20
    PLB

    ; Run hi-jacked instructions:
    LDY.w #$0000
    TYA

    RTL

; A8 contains the new progress stage. Preserve A/X/Y/DB/P and scratch RAM.
AdvanceGameProgress:
    PHP
    PHA
    CMP.b #$02
    BNE .advance
    JSL !EndRain
.advance
    CMP.l $7EF3C5
    BCC .done
    STA.l $7EF3C5
.done
    PLA
    PLP
    RTL

SelectStartingLocation:
    LDA.l $7EF3C6
    BIT.b #$10
    BNE .resume

    ; Uncle's departure flag also identifies whether the opening was skipped.
    ORA.b #$10
    STA.l $7EF3C6
    LDA.l !StartOutdoors
    BNE .start_location
    JMP LoadHouseSpawn

.start_location
    JMP LoadStartLocation

.resume
    LDA.l $7EC011             ; Indoor Mirror warps leave an active mosaic fade.
    BNE .dungeon
    LDA.w $010A
    BEQ .menu
    LDA.w $04AA
    BNE .menu

.dungeon
    JML $828118               ; Continue at the dungeon entrance.

.menu
    LDA.l !SpawnVisitFlags
    BIT.b #$04
    BNE .check_world
    LDA.b #$00
    STA.l $7EF3CA

.check_world
    LDA.l $7EF3CA
    BEQ .light_world
    LDA.l $7EF353
    CMP.b #$02
    BEQ LoadPyramidSpawn
    BRA .two_choices

.light_world
    LDA.l !SpawnVisitFlags
    AND.b #$03
    BEQ LoadHouseSpawn
    CMP.b #$03
    BNE .two_choices
    REP #$10
    LDX.w #$0183
    BRA .show_menu

.two_choices
    REP #$10
    LDX.w #$0182

.show_menu
    STX.w $1CF0
    SEP #$10
    JML $828102               ; Display the native spawn-selection window.

LoadSelectedSpawn:
    LDA.l $7EF3CA
    BEQ .light_world
    LDA.w $1CE8
    BNE LoadPyramidSpawn
    BRA LoadHouseSpawn

.light_world
    LDX.w $1CE8
    BEQ LoadHouseSpawn
    LDA.l !SpawnVisitFlags
    BIT.b #$01
    BNE .select
    INX                       ; Mountain occupies Sanctuary's row when it is locked.

.select
    LDA.l SpawnPointIds,X
    BRA LoadIndoorSpawn

LoadHouseSpawn:
    LDA.b #$00

; Entered by fallthrough from LoadHouseSpawn.
LoadIndoorSpawn:
    TAY
    LDA.l $7EF3C8
    PHA
    TYA
    STA.l $7EF3C8

    LDA.b #$00
    STA.l $7EF3CA
    JSL $82846E               ; ForceNonbunnyStatus for the Light World destination.
    STZ.b $B0
    LDA.b #$01
    STA.w $04AA               ; Load the selected spawn rather than the last dungeon entrance.
    JSL $828118

    PLA
    STA.l $7EF3C8
    RTL

LoadPyramidSpawn:
    STZ.b $1B
    STZ.w $010A
    STZ.w $04AA
    JML $8280AC               ; Rebuild the HUD and load the Pyramid overworld spawn.

; The patcher writes the start location into vanilla's unused underworld exit
; record 5 (room $FFFF). Load the overworld from it as LoadPyramidSpawn does
; from the Pyramid's record.
LoadStartLocation:
    LDA.l $82DB91             ; The record's area ID.
    AND.b #$40
    STA.l $7EF3CA
    STZ.b $1B
    STZ.w $04AA
    JSL $8DE395               ; SearchForEquippedItem_long
    JSL $8DFA8C               ; RebuildHUD_long2
    JSL $8DDD32               ; UpdateEquippedItem_long
    STZ.w $010A
    REP #$20
    LDA.w #$FFFF
    STA.b $A0
    SEP #$20
    LDA.b #$08                ; Overworld load module.
    STA.b $10
    STZ.b $11
    STZ.b $B0
    RTL

; LoadSpecialOverworld has loaded the special area's vanilla entry record.
; When starting there, replace Link's position and camera as the exit loader
; would from a record holding the start's values.
LoadSpecialStartPosition:
    LDA.l !SpecialStartPending
    CMP.b #$01
    BNE .done
    INC A
    STA.l !SpecialStartPending
    REP #$20
    LDA.l !StartSpecialEntry+4 ; Map16 offset.
    STA.b $84
    SEC
    SBC.w #$0400
    AND.w #$0F80
    ASL A
    XBA
    STA.b $88
    LDA.b $84
    SEC
    SBC.w #$0010
    AND.w #$003E
    LSR A
    STA.b $86
    LDA.l !StartSpecialEntry+6 ; Vertical scroll.
    STA.b $E6
    STA.b $E8
    STA.w $0122
    STA.w $0124
    LDA.l !StartSpecialEntry+8 ; Horizontal scroll.
    STA.b $E0
    STA.b $E2
    STA.w $011E
    STA.w $0120
    LDA.l !StartSpecialEntry+10
    STA.b $20
    LDA.l !StartSpecialEntry+12
    STA.b $22
    LDA.l !StartSpecialEntry+14 ; Camera triggers.
    STA.w $0618
    DEC A
    DEC A
    STA.w $061A
    LDA.l !StartSpecialEntry+16
    STA.w $061C
    DEC A
    DEC A
    STA.w $061E
    STZ.w $0624               ; Scroll offsets.
    STZ.w $0626
    STZ.w $0628
    STZ.w $062A

.done
    ; Run hi-jacked instructions:
    REP #$20
    LDA.b $A0
    RTL

; At a special start, Link stands at the start instead of walking in.
SelectSpecialEntryWalk:
    LDA.l !SpecialStartPending
    BEQ .walk
    LDA.b #$00
    STA.l !SpecialStartPending
    STA.b $11
    RTL

.walk
    ; Run hi-jacked instructions:
    LDA.b #$08
    STA.b $11
    RTL

CheckSanctuaryZeldaSpawn:
    LDA.l $7EF3CC
    CMP.b #$01
    BEQ .following

    LDA.l $7EF3C6             ; Run hi-jacked instruction
    JML return_check_sanctuary_zelda_spawn

.following
    JML return_remove_sanctuary_zelda

RecordSanctuaryVisit:
    LDA.l !SpawnVisitFlags
    ORA.b #$01
    STA.l !SpawnVisitFlags
    JML return_initialize_living_priest

SpawnPointIds:
    db $00, $01, $06

assert pc() <= !free_space_bank_a0_end_1

org !free_space_bank_a0_start_2
SelectDoorwayWalk:
    LDA.b $A1
    BEQ .room_low_byte
    CMP.b #$FF
    BNE .walk
    LDA.b $A0
    CMP.b #$FF                ; The start location.
    BEQ .skip_walk
    BRA .walk

.room_low_byte
    LDA.b $A0
    CMP.b #$20                ; Agahnim's room.
    BEQ .skip_walk

.walk
    JML return_walk_from_doorway

.skip_walk
    JML return_skip_doorway_walk

; The overworld load is complete. Open the iris; or, when a new save starts in
; a special area, enter it from the return point just loaded from the start
; record ($A0 = $FFFF), as stepping on its trigger tile does (see
; FindAreaSpecialEntry). Vanilla then saves the return point and loads the
; special area.
SelectOverworldArrival:
    ; Run hi-jacked instructions:
    LDA.b #$10
    STA.b $10
    STZ.b $B0
    STZ.b $11

    REP #$20
    LDA.b $A0
    INC A
    BNE .done
    LDA.l !StartSpecialEntry  ; Special area ID, or zero.
    BEQ .done
    STA.b $A0
    LDA.l !StartSpecialEntry+2 ; Direction, then its bit index.
    SEP #$20
    STA.b $67
    STA.w $0410
    STA.w $0416
    XBA
    STA.w $0418
    STA.w $069C
    LDA.b #$0B                ; Special overworld module.
    STA.b $10
    LDA.b #$17                ; Mosaic transition.
    STA.b $11
    LDA.b #$01
    STA.l !SpecialStartPending

.done
    SEP #$20
    RTL

assert pc() <= !free_space_bank_a0_end_2

org !free_space_bank_b0_start
StartingState:
assert StartingState == !StartingState
    skip $51
assert pc() <= !free_space_bank_b0_end
