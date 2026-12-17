; Live item selection. BG3 rows 8-20 are below the HUD in both layouts.
lorom
incsrc "symbols.inc"

!free_space_bank_a0_start_1 = $A088EA
!free_space_bank_a0_end_1 = !GridNavigation
!free_space_bank_a0_start_2 = $A09100
!free_space_bank_a0_end_2 = $A09900
!free_space_bank_a0_start_3 = $A08600
!free_space_bank_a0_end_3 = $A08700
!free_space_bank_a0_start_4 = $A0A560
!free_space_bank_a0_end_4 = $A0A620
!Cursor = $7ECCA2              ; 0 closed, 1-20 selected slot, $FF open without a selector.
!HeldBY = $7ECCA3
!HeldAX = $7ECCA4
!Lock = $7ECCA5
!Powder = $7ECCA6
!Flute = $7ECCA7
!Transfer = $7ECCA8             ; 0 idle, 1 full, 2 cursor rows, 3 erase
!Previous = $7ECCA9
!Bottle = $7ECCAA              ; One-based preview, zero follows the equipped bottle.
!Contents = $7FF18C            ; Four bottle contents from $7EF35C.
!GameBY = $7FF190             ; Gameplay holds captured when Grid opens.
!GameAX = $7FF191
!Items = $7ECCAC               ; Twenty inventory bytes from $7EF340.
!Image = $7ECCC0               ; Thirteen 32-word rows.
!Empty = !GridNavigation
!Diagonal = !GridNavigation+1
!CycleBottles = !GridNavigation+2
!UpButton = !GridNavigation+3  ; Masks of $01 in MoveCursor.
!DownButton = !GridNavigation+4
!LeftButton = !GridNavigation+5
!RightButton = !GridNavigation+6
!ShoulderButtons = !GridNavigation+7  ; Shoulders in $F2 that hold Grid open.
!RefreshItemIcon = $8DDB7F

org $8080B5
hook_grid_input:
    JSL HandleGrid
    NOP

org $8087E7
hook_initialize_grid:
    JSL InitializeGrid

org $8089E0
hook_grid_upload:
    JSL UploadGrid
assert pc() == $8089E4

org $828068
hook_load_grid_graphics:
    JSL LoadGridGraphics

org !free_space_bank_a0_start_1

; RunModule enters with DB=$80, A/X/Y 8-bit. X and $00-$0F are scratch.
; The dispatcher builds the module address in $03-$05 after this.
HandleGrid:
    LDA.l !PendingSlot
    BEQ .input
    JSR EquipItem
    LDA.b #$00
    STA.l !PendingSlot
.input
    LDA.b $F2
    AND.l !ShoulderButtons
    ORA.l !Cursor
    BEQ .mask
    JSR CanShowGrid
    BCC .close
    LDA.b $F4
    BIT.b #$10                 ; Start and Select retain their interfaces.
    BNE .close
    LDA.b $F0
    BIT.b #$20
    BNE .close
    LDA.b $F2
    AND.l !ShoulderButtons
    BEQ .close

    ; Fresh presses belong to Grid, including on the opening frame. Keep
    ; tracking them until release so they cannot leak through a quick reopen.
    LDA.l !HeldBY
    ORA.b $F4
    AND.b $F0
    AND.b #$C0
    STA.l !HeldBY
    LDA.l !HeldAX
    ORA.b $F6
    AND.b $F2
    AND.b #$C0
    STA.l !HeldAX
    LDA.l !Cursor
    BNE .select
    LDA.b $F0
    AND.b #$C0
    EOR.l !HeldBY
    STA.l !GameBY
    LDA.b $F2
    AND.b #$C0
    EOR.l !HeldAX
    STA.l !GameAX
.select
    JSR SelectItem
    LDA.b #$C0
    TRB.b $F4
    TRB.b $F6
    TRB.b $F0
    TRB.b $F2
    LDA.l !GameBY
    TSB.b $F0
    LDA.l !GameAX
    TSB.b $F2
    BRA .dispatch

.close
    LDA.l !Cursor
    BEQ .mask
    JSR EquipItem
    JSR CloseGrid
.mask
    ; ReadJoypad keeps physical state in $F8/$FA. Retire each blocked
    ; button on release without affecting the D-pad or fresh presses.
    LDA.l !HeldBY
    AND.b $F0
    STA.l !HeldBY
    TRB.b $F0
    LDA.l !HeldAX
    AND.b $F2
    STA.l !HeldAX
    TRB.b $F2

.dispatch
    ; Run hi-jacked instructions:
    LDY.b $10
    LDA.w $8061,Y
    RTL

CloseGrid:
    LDA.b #$00
    STA.l !Cursor
    LDA.b #$03
    STA.l !Transfer
    RTS

; A is the selected slot. Preserve the interface state if gameplay was interrupted.
EquipItem:
    BMI .done
    TAX
    LDA.l $7EF33F,X
    BNE .equip
    LDA.l !Empty
    BEQ .done
    TXA
    JSL !SelectEmptySlot
    BRA .bottle
.equip
    STX.w $0202
.bottle
    LDA.l !Bottle
    BEQ .shared
    STA.l $7EF34F
.shared
    ; Recheck shared items before committing. Gameplay can change ownership.
    LDA.b #$05
    JSL !GetSharedItem
    BCC .flute
    CMP.l !Powder
    BNE .flute
    STA.l $7EF344
.flute
    LDA.b #$0D
    JSL !GetSharedItem
    BCC .refresh
    CMP.l !Flute
    BNE .refresh
    JSL !SelectShovelOrFlute
.refresh
    LDA.w $0200
    PHA
    JSL !RefreshItemIcon
    PLA
    STA.w $0200
.done
    RTS

SelectItem:
    LDA.l !Cursor
    BMI .search                ; A first item may arrive while Grid is open.
    BNE .active
    LDA.l !EmptySlot
    TAX
    BNE .found
    LDX.w $0202
    BEQ .search
    LDA.l $7EF33F,X
    BNE .found
.search
    JSR FindFirstItem
    BPL .found
    CMP.l !Cursor
    BNE .found
    RTS
.found
    LDA.b #$00
    STA.l !Lock
    STA.l !Bottle
    STA.l !Powder
    STA.l !Flute
    LDA.b #$01
    STA.l !Transfer
    TXA
    STA.l !Cursor
    BMI .check
.active
    STA.l !Previous
    JSR MoveCursor
    LDA.l !Cursor
    CMP.l !Previous
    BEQ .chord
    LDA.b #$20
    STA.w $012F
    ; Entering or leaving the bottle slot changes all four rows of icons.
    LDA.l !Cursor
    CMP.b #$10
    BEQ .panel
    LDA.l !Previous
    CMP.b #$10
    BEQ .panel
    LDA.l !Transfer
    BNE .chord
    LDA.b #$02
    BRA .queue
.panel
    LDA.b #$01
.queue
    STA.l !Transfer
.chord
    LDA.b $F2
    AND.b #$30
    CMP.b #$30
    BNE .check
    LDA.b $F6
    BIT.b #$30
    BEQ .check
    LDX.b #$00
    LDA.l !Cursor
    CMP.b #$10
    BNE .shared
    LDA.l !CycleBottles
    BEQ .check
    LDA.b #$01
    JSR StepBottle
    BRA .check
.shared
    CMP.b #$05
    BEQ .preview
    INX
.preview
    JSL !GetSharedItem
    BCC .check
    CMP.l !Powder,X
    BNE .store
    LDA.b #$00
.store
    STA.l !Powder,X
    LDA.b #$20
    STA.w $012F
    BRA .full

.check
    LDA.l !Transfer
    CMP.b #$01
    BEQ .draw
    ; Item use and pickups can finish while the player is choosing.
    REP #$20
    LDX.b #$12
.compare
    LDA.l $7EF340,X
    CMP.l !Items,X
    BNE .changed
    DEX
    DEX
    BPL .compare
    LDA.l $7EF35C
    CMP.l !Contents
    BNE .changed
    LDA.l $7EF35E
    CMP.l !Contents+2
    BNE .changed
    SEP #$20
    LDA.l !Transfer
    BEQ .done
    BRA .draw
.changed
    SEP #$20
    JSR FindFirstItem
    BPL .full
    STA.l !Cursor              ; The last item disappeared during gameplay.
.full
    LDA.b #$01
    STA.l !Transfer
.draw
    JMP DrawGrid
.done
    RTS

; A is the signed slot increment. Stop on returning to the start even
; if the last owned item in this column was consumed during gameplay.
StepCursor:
    STA.b $00
    LDA.l !Cursor
.step
    CLC
    ADC.b $00
    DEC
    BMI .under
    CMP.b #$14
    BCC .inside
    SBC.b #$14
    BRA .inside
.under
    CLC
    ADC.b #$14
.inside
    INC
    TAX
    CMP.l !Cursor
    BEQ .done
    LDA.l !Empty
    BNE .found
    LDA.l $7EF33F,X
    BNE .found
    TXA
    BRA .step
.found
    TXA
    STA.l !Cursor
.done
    RTS

; Use the menu's slot positions and variant offsets with our own icon table.
; The $11C8 origin becomes row 1, column 9 in the overlay (byte offset $52).
DrawGrid:
    PHB
    PHK
    PLB
    LDA.l !Transfer
    CMP.b #$02
    BNE .full

    ; Rings overlap neighboring rings, but never an icon. Only erase the
    ; previous perimeter on movement, leaving the 20 cached icons intact.
    REP #$30
    LDA.l !Previous
    JSR GetRingOffset
    LDA.w #$207F
    STA.l !Image,X
    STA.l !Image+$02,X
    STA.l !Image+$04,X
    STA.l !Image+$06,X
    STA.l !Image+$40,X
    STA.l !Image+$46,X
    STA.l !Image+$80,X
    STA.l !Image+$86,X
    STA.l !Image+$C0,X
    STA.l !Image+$C2,X
    STA.l !Image+$C4,X
    STA.l !Image+$C6,X
    JMP .ring

.full
    REP #$30
    LDA.l $7EF35C
    STA.l !Contents
    LDA.l $7EF35E
    STA.l !Contents+2
    LDA.w #$207F
    LDX.w #$003E
.clear
    !row = 0
    while !row < 13
        STA.l !Image+(!row*$40),X
        !row #= !row+1
    endwhile
    DEX
    DEX
    BPL .clear
    LDX.w #$0013
.slot
    SEP #$20
    LDA.l $7EF340,X
    STA.l !Items,X
    CPX.w #$000F
    BNE .shared
    JSR GetBottle
    BEQ .icon
    PHX
    REP #$20
    AND.w #$00FF
    TAX
    LDA.l !Cursor
    AND.w #$00FF
    CMP.w #$0010
    BNE .selected
    JSR DrawBottles
.selected
    SEP #$20
    LDA.l !Contents-1,X
    PLX
    BRA .icon
.shared
    CPX.w #$0004
    BNE .flute
    LDA.l !Powder
    BRA .use_preview
.flute
    CPX.w #$000C
    BNE .bombs
    LDA.l !Flute
.use_preview
    BNE .icon
    LDA.l !Items,X
    BRA .icon
.bombs
    CPX.w #$0003
    BNE .icon
    CMP.b #$00
    BEQ .icon
    LDA.b #$01
.icon
    REP #$20
    AND.w #$00FF
    ASL
    ASL
    ASL
    STA.b $00
    PHX
    TXA
    ASL
    TAX
    LDA.l $8DFAB3,X
    SEC
    SBC.w #$F649               ; Offset from the vanilla ItemIcons table
    CLC
    ADC.b $00
    TAY
    LDA.l $8DFAF5,X
    SEC
    SBC.w #$1176
    TAX
    JSR DrawIcon
    PLX
    DEX
    BMI .ring
    JMP .slot
.ring
    REP #$20
    LDA.l !Cursor
    BIT.w #$0080
    BNE .done
    JSR GetRingOffset
    JSR DrawRing
.done
    SEP #$30
    PLB
    RTS

DrawRing:
    LDA.w #$3C00
    STA.l !Image,X
    ORA.w #$4000
    STA.l !Image+$06,X
    ORA.w #$8000
    STA.l !Image+$C6,X
    EOR.w #$4000
    STA.l !Image+$C0,X
    LDA.w #$3C01
    STA.l !Image+$02,X
    ORA.w #$4000
    STA.l !Image+$04,X
    ORA.w #$8000
    STA.l !Image+$C4,X
    EOR.w #$4000
    STA.l !Image+$C2,X
    LDA.w #$3C02
    STA.l !Image+$40,X
    ORA.w #$4000
    STA.l !Image+$46,X
    ORA.w #$8000
    STA.l !Image+$86,X
    EOR.w #$4000
    STA.l !Image+$80,X
    RTS

; Convert the one-based slot in A to the byte offset of its top-left
; corner, one row and one column before the icon.
GetRingOffset:
    AND.w #$00FF
    ASL
    TAX
    LDA.l $8DFAF3,X
    SEC
    SBC.w #$11B8
    TAX
    RTS

; Run before the normal NMI updates so queued messages and transitions
; retain ownership of BG3. This is the non-lag path, DB=$80, A/X/Y 8-bit.
; DMA0 and $00-$03 are scratch. Return A=$80 and 16-bit indices for VMAIN.
UploadGrid:
    LDA.l !Cursor
    BEQ .request
    JSR CanShowGrid
    BCS .request
    ; Erase before the incoming interface draws. Commit outside NMI.
    LDA.l !Cursor
    STA.l !PendingSlot
    JSR CloseGrid
.request
    LDA.l !Transfer
    BEQ .done
    REP #$30
    AND.w #$00FF
    CMP.w #$0003
    BEQ .erase
    CMP.w #$0002
    BNE .full
    LDA.l !Previous
    JSR GetRowOffset
    STA.b $00
    LDA.l !Cursor
    JSR GetRowOffset
    CMP.b $00
    BEQ .same
    JSR UploadCursorRows
    LDA.b $00
.same
    JSR UploadCursorRows
    BRA .finish
.erase
    LDX.w #BlankGrid
    LDY.w #BlankGrid>>16
    BRA .screen
.full
    LDX.w #!Image
    LDY.w #$007E
.screen
    STY.w $4304
    LDY.w #$0340
    LDA.w #$0000
    JSR UploadRows
.finish
    SEP #$20
    LDA.b #$00
    STA.l !Transfer
.done
    ; Run hi-jacked instructions:
    REP #$10
    LDA.b #$80
    RTL

GetRowOffset:
    AND.w #$00FF
    ASL
    TAX
    LDA.l $8DFAF3,X
    SEC
    SBC.w #$11C8
    AND.w #$FFC0
    RTS

UploadCursorRows:
    LDY.w #$007E
    STY.w $4304
    LDY.w #$0100
    PHA
    CLC
    ADC.w #!Image
    TAX
    PLA
UploadRows:
    STX.w $4302
    STY.w $4305
    LSR
    CLC
    ADC.w $0219
    CLC
    ADC.w #$00C0               ; HUD begins at row 2, Grid at row 8.
    STA.w $2116
    LDA.w #$1801
    STA.w $4300
    SEP #$20
    LDA.b #$80
    STA.w $2115
    LDA.b #$01
    STA.w $420B
    REP #$20
    RTS

BlankGrid:
    fillword $207F
    fill $0340

assert pc() <= !free_space_bank_a0_end_1

org !free_space_bank_a0_start_2

; Recheck the control locks at NMI since gameplay may have entered a
; doorway, started a message or taken a hit during this frame.
CanShowGrid:
    LDA.b $10
    CMP.b #$07
    BEQ .player
    CMP.b #$09
    BEQ .outside
    CMP.b #$0B
    BNE .no
.outside
    LDA.w $04C6
    BNE .no
.player
    LDA.b $11
    ORA.w $0112
    ORA.w $02E4
    ORA.w $0FFC
    BNE .no
    LDA.b $5D
    CMP.b #$02
    BEQ .no
    CMP.b #$06
    BEQ .no
    SEC
    RTS
.no
    CLC
    RTS

; File load runs under forced blank with DB=$80 and VMAIN=$80. Stream the
; packed characters into unused kana slots, skipping the keys, equipment
; and Y badge. Leave the normal HUD and pause-menu characters intact.
macro load_tiles(first, count)
    LDA.w #$7000+(<first>*8)
    STA.w $2116
    LDY.w #<count>*8
?word
    LDA.l GridTiles,X
    STA.w $2118
    INX
    INX
    DEY
    BNE ?word
endmacro

LoadGridGraphics:
    JSL $80E310                ; Run hi-jacked instruction
    REP #$30
    LDX.w #$0000
    %load_tiles($000, 21)
    %load_tiles($018, 17)
    %load_tiles($02D, 6)
    %load_tiles($151, 47)
    SEP #$30
    RTL

incsrc "grid_graphics.inc"
assert pc() == GridTiles+(91*16)
assert pc() <= !free_space_bank_a0_end_2

org !free_space_bank_a0_start_3

; The startup clear only covers low WRAM. A is 16-bit zero and Y holds
; the startup return address. Initialize controls before the first NMI.
InitializeGrid:
    STA.l $7EC500              ; Run hi-jacked instruction
    STA.l !Cursor              ; Cursor and held B/Y
    STA.l !HeldAX              ; Held A/X and input lock
    STA.l !Transfer            ; Transfer and previous cursor
    RTL

; Return the first owned slot in A and X, or $FF for a placeholder-only grid.
FindFirstItem:
    LDX.b #$01
.next
    LDA.l $7EF33F,X
    BNE .found
    INX
    CPX.b #$15
    BNE .next
    LDX.b #$FF
.found
    TXA
    RTS

; A is -1 for Left or +1 for Right. With empty slots enabled the pause
; menu's table gives the destination directly, including row boundaries.
StepHorizontal:
    TAX
    LDA.l !Empty
    BNE .lookup
    TXA
    JMP StepCursor
.lookup
    TXA
    BMI .left
    LDA.l !Cursor
    TAX
    LDA.l !MenuRight,X
    BRA .store
.left
    LDA.l !Cursor
    TAX
    LDA.l !MenuLeft,X
.store
    STA.l !Cursor
    RTS

; A/X/Y are 8-bit during input. On a blank bottle slot the grid still
; owns both axes, as it does when the shoulder chord cycles bottles.
StepVertical:
    TAX
    LDA.l !Cursor
    CMP.b #$10
    BNE .grid
    LDA.l !CycleBottles
    BNE .grid
    LDA.l $7EF34F
    BEQ .grid
    TXA
    BRA StepBottle
.grid
    TXA
    JMP StepCursor

GetBottle:
    LDA.l !Bottle
    BNE .done
    LDA.l $7EF34F
.done
    RTS

; The grid's vertical increments (+5/-5) are +1/-1 modulo four.
StepBottle:
    STA.b $00
    LDA.l $7EF35D
    BEQ .done
    JSR GetBottle
    DEC
.next
    CLC
    ADC.b $00
    AND.b #$03
    TAX
    LDA.l $7EF35C,X
    BNE .found
    TXA
    BRA .next
.found
    TXA
    INC
    STA.l !Bottle
    LDA.b #$01
    STA.l !Transfer
    LDA.b #$20
    STA.w $012F
.done
    RTS

; X is the byte offset in the overlay, Y the byte offset in GridIcons.
DrawIcon:
    LDA.w GridIcons,Y
    STA.l !Image,X
    LDA.w GridIcons+$02,Y
    STA.l !Image+$02,X
    LDA.w GridIcons+$04,Y
    STA.l !Image+$40,X
    LDA.w GridIcons+$06,Y
    STA.l !Image+$42,X
    RTS

; A/X/Y are 16-bit, DB=$A0. X is the one-based selected bottle.
; Column 26 leaves one empty item column after the grid's last ring.
DrawBottles:
    PHX
    DEX
    TXA
    ASL
    TAX
    LDA.w BottleOffsets,X
    TAX
    JSR DrawRing
    LDX.w #$0000
.next
    SEP #$20
    LDA.l !Contents,X
    REP #$20
    AND.w #$00FF
    ASL
    ASL
    ASL
    CLC
    ADC.w #(GridBottleIcons-GridIcons)
    TAY
    PHX
    TXA
    ASL
    TAX
    LDA.w BottleOffsets,X
    CLC
    ADC.w #$0042
    TAX
    JSR DrawIcon
    PLX
    INX
    CPX.w #$0004
    BNE .next
    PLX
    RTS

BottleOffsets:
    dw $0034,$00F4,$01B4,$0274

assert pc() <= !free_space_bank_a0_end_3

org !free_space_bank_a0_start_4

; Move by the patcher's button bindings. $01 gathers the new B/Y/A/X presses
; as bits 7-4, which the direction masks select from. Test each axis
; independently with diagonals enabled, otherwise wait for the navigation
; buttons to be released.
MoveCursor:
    LDA.l !HeldBY
    ORA.l !HeldAX
    BNE .held
    STA.l !Lock
    RTS
.held
    LDA.l !Lock
    BNE .done
    LDA.b $F4
    AND.b #$C0
    STA.b $01
    LDA.b $F6
    AND.b #$C0
    LSR
    LSR
    TSB.b $01
    LDA.l !UpButton
    AND.b $01
    BEQ .down
    LDA.b #$FB
    BRA .vertical
.down
    LDA.l !DownButton
    AND.b $01
    BEQ .horizontal
    LDA.b #$05
.vertical
    JSR StepVertical
    LDA.l !Diagonal
    BEQ .lock
.horizontal
    LDA.l !LeftButton
    AND.b $01
    BEQ .right
    LDA.b #$FF
    BRA .move
.right
    LDA.l !RightButton
    AND.b $01
    BEQ .done
    LDA.b #$01
.move
    JSR StepHorizontal
    LDA.l !Diagonal
    BNE .done
.lock
    LDA.b #$01
    STA.l !Lock
.done
    RTS

assert pc() <= !free_space_bank_a0_end_4
