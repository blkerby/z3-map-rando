; Single-pack MSU-1 audio. Track numbering, fades and overworld resume follow
; qwertymodo's ALTTPR msu.asm. Keep game-visible song IDs in the SPC bank's
; numbering, even when the PCM depends on the dungeon or world state.
lorom

!free_space_bank_a7_start = $A78500
!free_space_bank_a7_end = $A78900

!Status = $2000
!Track = $2004
!Volume = $2006
!Control = $2007

!Available = $7FF300           ; Indexed by PCM number. Zero means absent.
!Enabled = $7FF300             ; Index zero is reserved.
!Playing = $7FF33E
!Pending = $7FF33F            ; Playback control deferred while seeking.
!Level = $7FF340
!Target = $7FF341
!Resume = $7FF342
!Frames = $7FF343             ; Remaining resume window (word).
!Restart = $7FF345

org $808827
hook_finish_memory_init:
    JSL ResetAudio

org $8CC210
hook_initialize_intro_graphics:
    JSL InitializeAudio
    NOP

org $8080D7
hook_nmi_music:
    JML UpdateAudio
    NOP
org $8080DC
return_vanilla_music:
org $8080E4
return_check_song_echo:
org $8080F3
return_send_command:
org $8080F6
return_record_song:
org $808103
return_handle_sfx:

org $828B7A
hook_begin_spiral_stairs:
    JSL FadeTowerMusic
org $829069
hook_finish_spiral_stairs:
    JSL QueueTowerMusic

; Bit 6 tags a silent song. Keep the tag in the SPC's echo, but strip it
; before indexing the song pointers. Bit 7 already drops out in the ASL.
org $99FE74
base $0AA6
arch spc700
hook_select_song:
    call SelectSong
    nop
assert pc() == $0AAA
base off
arch 65816

org $9A8534
base $1166
arch spc700
hook_scale_music_voice_volume:
    call ScaleMusicVolume
assert pc() == $1169
base off
arch 65816

; Reuse SPC Unused_Function. Silent playback preserves song completion
; reports for the title and prize sequences. SFX bypass this multiplication.
org $9A86B5
base $12E7
arch spc700
SelectSong:
    mov $04,a                  ; Run hi-jacked instruction
    and a,#$3F

    ; Run hi-jacked instructions:
    asl a
    mov x,a

    ret

ScaleMusicVolume:
    mov y,$59                  ; Run hi-jacked instruction
    bbc6 $04,.keep
    mov y,#$00
.keep
    mul ya                     ; Run hi-jacked instruction
    ret
assert pc() <= $12FF
base off
arch 65816

org !free_space_bank_a7_start
; Keep NMI on the native music path until the intro finishes clearing high WRAM.
ResetAudio:
    LDA.b #$00
    STA.l !Enabled

    ; Run hi-jacked instructions:
    LDA.b #$80
    STA.b $13

    RTL

; A8/X8, DB mirrors hardware. Probe in the foreground with the display
; blanked. The attract sequence also initializes graphics, so probe once.
InitializeAudio:
    PHX
    LDA.l !Enabled
    BNE .done
    REP #$20
    LDA.w $2002
    CMP.w #$2D53
    BNE .done
    LDA.w $2004
    CMP.w #$534D
    BNE .done
    LDA.w $2006
    CMP.w #$3155
    BNE .done
    SEP #$20
    STZ.w !Control

    LDX.b #61
.probe
    STX.w !Track
    STZ.w !Track+1
.wait
    LDA.w !Status
    BIT.b #$40
    BNE .wait
    BIT.b #$08
    BNE .missing
    LDA.l PlaybackControl,X
    STA.l !Available,X
.missing
    DEX
    BNE .probe
    LDA.b #$01
    STA.l !Enabled
.done
    SEP #$20
    PLX

    ; Run hi-jacked instructions:
    LDA.b #$02
    STA.w $2101

    RTL

; NMI saved A/X/Y, set DP=0 and DB=$80. Return A8/X8 throughout.
UpdateAudio:
    ; Run hi-jacked instructions:
    SEP #$30
    LDA.w $4210

    LDA.l !Enabled
    BNE .active
    JML return_vanilla_music
.active
    JSR AdvancePlayback
    LDA.w $012C
    BNE .request
    LDA.w $2140
    AND.b #$BF
    JML return_check_song_echo

.request
    CMP.w $0133
    BNE .new
    ; Mirroring downstairs in Ganon's Tower keeps native song 22.
    ; Reconsider the PCM even though the SPC song has not changed.
    CMP.b #22
    BNE .unchanged
    LDA.l !Playing
    CMP.b #59
    BNE .unchanged
    LDA.b $A0
    CMP.b #$0C
    BEQ .song
.unchanged
    JML return_handle_sfx
.new
    CMP.b #$F0
    BCC .song
    CMP.b #$F1
    BEQ .fade
    CMP.b #$F2
    BEQ .half
    CMP.b #$F3
    BEQ .full
    JSR StopPlayback
    BRA .command
.fade
    LDA.b #$00
    BRA .set
.half
    LDA.b #$80
    BRA .set
.full
    LDA.b #$FF
.set
    STA.l !Target
.command
    LDA.w $012C
    JML return_send_command

.song
    LDA.w $012C
    AND.b #$7F
    TAX
    JSR SelectTrack
    LDA.l !Available,X
    BNE .play
    LDA.w $012C
    AND.b #$7F
    TAX
    LDA.l !Available,X
    BNE .play
    JSR StopPlayback
    BRA .command

.play
    TXA
    CMP.l !Playing
    BNE .change
    LDA.l !Target
    BEQ .change
    LDA.w !Status
    BIT.b #$10
    BNE .mute
.change
    JSR StopPlayback
    STX.w !Track
    STZ.w !Track+1
    TXA
    STA.l !Playing
    LDA.b #$FF
    STA.l !Target
    STA.l !Level
    TXA
    CMP.l !Resume
    BNE .control
    LDA.b #$00
    STA.l !Resume
    REP #$20
    LDA.l !Frames
    SEP #$20
    BEQ .expired
    LDA.b #$00
    STA.l !Level
    STA.l !Frames
    STA.l !Frames+1
    BRA .control
.expired
    ; The first seek consumes the saved position. Seek again to start at zero.
    LDA.b #$01
    STA.l !Restart
.control
    LDA.l !Available,X
    STA.l !Pending
.mute
    LDA.w $012C
    ORA.b #$40
    STA.w $2140
    LDA.w $012C
    JML return_record_song

; X starts with the standard song number and returns the preferred PCM.
SelectTrack:
    CPX.b #21
    BEQ .boss
    CPX.b #17
    BEQ .dungeon
    CPX.b #22
    BEQ .dungeon
    CPX.b #16
    BNE .world
    LDA.w $040C
    CMP.b #$08                 ; Agahnim's Tower shares the castle song.
    BNE .done
.dungeon
    LDA.w $040C
    CMP.b #$1C
    BCS .done
    CMP.b #$04
    BCC .done
    CMP.b #$1A
    BNE .regular
    LDA.b $A0
    CMP.b #$6B
    BNE .regular
    LDA.l !Available+59
    BEQ .regular
    LDX.b #59
    RTS
.regular
    LDA.w $040C
    LSR
    CLC
    ADC.b #33
    TAX
    RTS
.boss
    LDA.w $040C
    LSR
    CLC
    ADC.b #45
    TAX
    RTS
.world
    CPX.b #2
    BNE .dark
    LDA.l $7EF300
    AND.b #$40
    BEQ .done
    LDX.b #60
    RTS
.dark
    CPX.b #9
    BEQ .crystals
    CPX.b #13
    BNE .done
    LDA.b $8A
    CMP.b #$40
    BNE .crystals
    LDX.b #15
.crystals
    LDA.l $7EF37A
    AND.b #$7F
    CMP.b #$7F
    BNE .done
    LDA.l !Available+61
    BEQ .done
    LDX.b #61
.done
    RTS

; Keep one overworld position across short interruptions. Control bit 2
; saves the position on stop. Selecting that PCM again restores it.
StopPlayback:
    LDA.l !Playing
    BEQ .done
    PHX
    TAX
    LDA.l !Available,X
    PLX
    AND.b #$04
    BEQ .stop
    REP #$20
    LDA.l !Frames
    SEP #$20
    BNE .stop
    LDA.l !Playing
    STA.l !Resume
    REP #$20
    LDA.w #1800
    STA.l !Frames
    SEP #$20
    LDA.b #$04
    BRA .write
.stop
    LDA.b #$00
.write
    STA.w !Control
    LDA.b #$00
    STA.l !Playing
    STA.l !Pending
    STA.l !Restart
.done
    RTS

AdvancePlayback:
    REP #$20
    LDA.l !Frames
    BEQ .idle
    DEC
    STA.l !Frames
.idle
    SEP #$20
    LDA.l !Playing
    BEQ .done
    LDA.l !Pending
    BEQ .fade
    LDA.w !Status
    BIT.b #$40
    BNE .done
    LDA.l !Restart
    BEQ .start
    LDA.l !Playing
    STA.w !Track
    STZ.w !Track+1
    LDA.b #$00
    STA.l !Restart
    RTS
.start
    LDA.l !Level
    STA.w !Volume
    LDA.l !Pending
    AND.b #$03
    STA.w !Control
    LDA.b #$00
    STA.l !Pending
    RTS
.fade
    LDA.l !Level
    CMP.l !Target
    BEQ .done
    BCC .increase
    SBC.b #2
    BCC .limit
    CMP.l !Target
    BCS .write
    BRA .limit
.increase
    ADC.b #16
    BCS .limit
    CMP.l !Target
    BCC .write
.limit
    LDA.l !Target
.write
    STA.l !Level
    STA.w !Volume
    BNE .done
    JMP StopPlayback
.done
    RTS

; Bits 0/1 are MSU play/repeat, bit 2 marks resumable overworld tracks.
PlaybackControl:
    db 0,1,7,7,7,7,3,7,1,7
    db 1,3,3,3,3,7,3,3,3,1
    db 3,3,3,3,3,1,1,3,3,1
    db 3,3,3,1,1,3,3,3,3,3
    db 3,3,3,3,3,3,3,3,3,3
    db 3,3,3,3,3,3,3,3,3,3
    db 7,7

; Spiral stairs have the destination in $A0. X8 is overwritten by the
; caller. Leave A16 with the room number for the vanilla Hera checks.
FadeTowerMusic:
    ; Run hi-jacked instructions:
    REP #$20
    LDA.b $A0

    CMP.w #$000C
    BNE .up
    LDA.l !Playing
    AND.w #$00FF
    CMP.w #59
    BEQ .fade
    BRA .done
.up
    CMP.w #$006B
    BNE .done
    LDA.l !Available+59
    AND.w #$00FF
    BEQ .done
    LDA.l $7EF366
    AND.w #$0004
    BEQ .done
.fade
    LDX.b #$F1
    STX.w $012C
.done
    LDA.b $A0
    RTL

QueueTowerMusic:
    LDA.l !Available+59
    AND.w #$00FF
    BEQ .done
    LDA.b $A0
    CMP.w #$000C
    BEQ .check
    CMP.w #$006B
    BNE .done
.check
    LDX.w $0133
    CPX.b #$F1
    BNE .done
    LDX.b #22
    STX.w $012C
.done
    ; Run hi-jacked instructions:
    LDX.b #$1C
    LDA.b $A0

    RTL

assert pc() <= !free_space_bank_a7_end
