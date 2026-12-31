; Randomized items use vanilla receipts with shared-slot ownership tracking
; and assigned pickup graphics.
; Chest bytes are patched directly. Other carriers retain their own identity
; and collection flag while reading a separate assigned item.
;
; Receipt hooks enter with 8-bit A/X/Y. Helpers preserve X unless the displaced
; vanilla receipt already clobbers it; no direct-page scratch is introduced.
; $7EF3D4-$7EF3D7 are unused bytes in the vanilla saved-game block.

lorom
incsrc "symbols.inc"

!free_space_bank_a0_start = $A0C000
!free_space_bank_a0_end = $A0F000
!SmithSword = $7EF3D7

; Source itemAddress slots reserved for the non-chest item tables.
!CaveItems = $B08000
!MiniMoldormItem = $B08010
!HypeCaveItem = $B08011
!BookItem = $B08012
!MushroomItem = $B08013
!PowderItem = $B08014
!BatItem = $B08015
!EtherItem = $B08016
!BombosItem = $B08017
!SmithItem = $B0802A
!GroveItem = $B0814A
!BossItems = $B08150

; Replacing a long inventory load with a long flag read leaves X/Y and carry
; unchanged. Each reader returns the value expected by its vanilla comparison.
macro hook_flag(address, name)
org <address>
hook_check_<name>:
    JSL Read<name>Flag
endmacro

%hook_flag($868D86, SickKid)
%hook_flag($85F177, Sahasrahla)
%hook_flag($9EE90A, OldMan)
%hook_flag($868F16, KingZora)
%hook_flag($9DE102, Catfish)
org $9DE11C
hook_check_catfish_gift:
    JSL ReadCatfishFlag
%hook_flag($868D0E, Book)
%hook_flag($85EE53, Mushroom)
%hook_flag($85F53E, Powder)
%hook_flag($85FAFF, Bat)
%hook_flag($85F274, Bombos)
%hook_flag($85F285, Ether)
%hook_flag($86B489, Smith)

; Sahasrahla's reward requires any pendant, rather than the green one.
org $85F164
    AND.b #$07

; Sahasrahla's dialogue depends only on the pendants held and whether the Master
; Sword pedestal's item has been taken. Presenting a pendant always shows message $0036.
org $85F17D
hook_choose_sahasrahla_gift_message:
    LDY.b #$01
    BRA return_show_sahasrahla_gift_message
org $85F187
return_show_sahasrahla_gift_message:

; After the gift, go straight to the pendant count.
org $85F19E
hook_choose_sahasrahla_reminder:
    BRA return_check_sahasrahla_pendants
org $85F1AE
return_check_sahasrahla_pendants:

; With every pendant, vanilla's branch shows message $002F if set, or $002E if clear.
org $85F1C2
    LDA.l $7EF300
    AND.b #$40                 ; Pedestal item taken
    BNE return_show_sahasrahla_pedestal_message
org $85F1D4
return_show_sahasrahla_pedestal_message:

; Shown once the gift's receipt finishes.
org $85F20E
hook_choose_sahasrahla_followup:
    JSL ChooseSahasrahlaFollowup

org $86908D
hook_prepare_stumpy:
    JML PrepareStumpy
org $869091
return_check_stumpy_tree:
org $8690B0
return_position_stumpy:

org $86B062
hook_check_stumpy_item:
    JSL ReadStumpyPhase

; These vanilla LDY instructions remain intact so their immediate item
; bytes can still be written using the source catalog's itemAddress.
org $86B9D4
hook_receive_sick_kid_item:
    JSL GrantSickKidItem
org $85F200
hook_receive_sahasrahla_item:
    JSL GrantSahasrahlaItem
org $9EE9FE
hook_receive_old_man_item:
    JSL GrantOldManItem
org $86B0C9
hook_receive_stumpy_item:
    JSL GrantStumpyItem
org $9DDF71
hook_receive_water_gift:
    JSL GrantWaterGift

macro hook_prepare(address, name)
org <address>
hook_prepare_<name>:
    JSL Prepare<name>Item
    NOP
endmacro
%hook_prepare($85FD3F, Book)
%hook_prepare($85EE8C, Mushroom)
%hook_prepare($85F65D, Powder)
%hook_prepare($86B55B, Smith)

org $86B505
hook_take_smith_sword:
    JSL SaveSmithSword
    BRA +
+

; The receipt displays the assigned item message; do not unconditionally
; announce HalfMagic when the Bat gives something else.
org $85FBBE
hook_skip_magic_bat_message:
    JML return_restore_magic_bat_palette
org $85FBC6
return_restore_magic_bat_palette:

org $85FBD1
hook_receive_magic_bat_item:
    JSL GrantBatItem
    BRA +
+

org $9EF063
hook_receive_generous_gift:
    JML PrepareGenerousItem
    NOP

org $85EFCE
hook_receive_boss_item:
    JSL GrantHeartItem
org $85EFEE
hook_receive_heart_container_item:
    JSL GrantHeartItem
org $85F08A
hook_receive_heart_piece_item:
    JML ReceiveHeartPieceItem

; Loose Big Keys collect through the Small Key entry, which grants the assigned
; item before the native room flag is set.
org $86D174
    dw hook_collect_loose_item
org $86D18D
hook_collect_loose_item:
    JSL GrantLooseItem
    BRA return_flag_loose_item
org $86D196
return_flag_loose_item:

org $85FC7E
hook_collect_torch_item:
    JSL GrantLooseItem
    BRA return_flag_torch_item
org $85FC87
return_flag_torch_item:

org $87A379
hook_spawn_grove_item:
    JSL SpawnGroveItem
org $88D01B
hook_receive_grove_item:
    JSL GrantGroveItem
org $8589B4
hook_receive_pedestal_item:
    JSL GrantPedestalItem

; Vanilla ends the pedestal's white fade by blacking out the upper half of BG
; palette 5. Non-vanilla themes can use those colors, so keep them. A16 is zero
; here, as the fade-state writes at the target require.
org $87F901
    BRA return_finish_pedestal_fade
org $87F90D
return_finish_pedestal_fade:

org $88CB6A
hook_receive_milestone_item:
    JSL GrantMilestoneItem
org $88CAB0
hook_run_milestone_item:
    JML RunMilestoneItem
    NOP #2
org $88CAB6
return_check_milestone_item:
org $88CAF5
return_remove_milestone_item:
org $81C715
hook_check_dungeon_prize:
    JSL ReadDungeonPrizeType
org $80F9BF
hook_choose_boss_victory:
    JML ChooseBossVictorySequence
org $80F9C3
return_crystal_boss_victory:
org $80F9CF
return_pendant_boss_victory:
org $829790
hook_choose_crystal_backdrop:
    JML ChooseCrystalBackdrop
org $8297A4
return_build_crystal_backdrop:
org $9ECDCB
hook_position_crystal_cutscene:
    JML PositionCrystalCutscene
org $9ECDD2
return_position_crystal_cutscene:
org $9ECEC8
hook_choose_crystal_speech:
    JML ShowCrystalSpeech
org $9ECEFE
return_crystal_speech:

; Grant chest contents directly, accepting receipt IDs from $80, without vanilla
; duplicate-item replacements.
org $87B57B
hook_receive_chest_item:
    BRA return_receive_chest_item
org $87B59F
return_receive_chest_item:

org $87999D
hook_grant_item:
    JML GrantAssignedItem
    NOP

org $8987B4
    CPY.b #$FF
org $898870
    CMP.b #$FF
org $88C3DF
    CMP.b #$FF

; The pedestal song ends without looping. When a receipt finishes with it still
; the last song, start the Light World theme, whatever the assigned item is.
org $88C431
hook_resume_pedestal_music:
    LDA.w $0130
    CMP.b #$0A
    BNE return_finish_item_receipt
    LDA.b #$02
    STA.w $012C
    BRA return_finish_item_receipt
assert pc() <= $88C447
org $88C447
return_finish_item_receipt:

org $8799F7
hook_initialize_item_receipt:
    JSL BeginItemReceipt
org $8985E5
return_allocate_receipt_sprite:

org $88C529
return_start_boss_victory:

; Vanilla skips receipt messages for chest items in shop rooms. Room $FF holds
; both the Paradox Cave shop and its Two Chest Room, so exclude it from the
; check; shop purchases use a separate receipt path and are unaffected.
org $88C572
hook_check_shop_room:
    BRA return_check_other_shop_rooms
org $88C577
return_check_other_shop_rooms:

org $88C5DE
hook_read_receipt_message:
    JSL ReadReceiptMessage
    BRA return_check_receipt_message
org $88C5EB
return_check_receipt_message:

; Skip the pedestal wind triggered by the Master Sword receipt message.
org $88C5F0
hook_check_master_sword_message:
    BRA return_finish_receipt_message_setup
org $88C5FC
return_finish_receipt_message_setup:

org $88C5FE
hook_display_receipt_message:
    JSL DisplayReceiptMessage

org $88C62F
hook_start_crystal_cutscene:
    JML FinishCrystalPickup
org $88C634
return_raise_crystal:

org $898A36
hook_select_tossed_item_graphics:
    JSL ReadReceiptGraphics
    NOP
org $898AE9
hook_select_donation_graphics:
    JSL ReadReceiptGraphics
    NOP
org $898BCD
hook_select_falling_item_graphics:
    JSL ReadReceiptGraphics
    NOP

; DrawMapAndBigKey and DrawCompass: outside dungeons, the pause menu shows the
; current world's overworld Map and Compass.
org $8DEE8A
hook_check_menu_map:
    JSL CheckMenuMap
    BCC return_skip_menu_map
    BRA return_draw_menu_map
org $8DEEB0
return_draw_menu_map:
org $8DEEB3
return_skip_menu_map:

org $8DEF3B
hook_check_menu_compass:
    JSL CheckMenuCompass
    BCC return_skip_menu_compass
    BRA return_draw_menu_compass
org $8DEF61
return_draw_menu_compass:
org $8DEF64
return_skip_menu_compass:

incsrc "item_receipt_tables.inc"

org !free_space_bank_a0_start

macro read_flag(name, flags, mask, value)
Read<name>Flag:
    LDA.l <flags>
    AND.b #<mask>
    BEQ .uncollected
    LDA.b #<value>
.uncollected
    RTL
endmacro
%read_flag(SickKid, !NpcFlags, $01, $01)
%read_flag(Sahasrahla, !NpcFlags, $02, $01)
%read_flag(OldMan, !NpcFlags, $04, $02)
%read_flag(KingZora, !NpcFlags, $08, $01)
%read_flag(Catfish, !NpcFlags, $10, $01)
%read_flag(Book, !NpcFlags, $80, $01)
%read_flag(Mushroom, !NpcFlags, $40, $02)
%read_flag(Powder, !EventFlags, $02, $02)
%read_flag(Bat, !EventFlags, $01, $01)
%read_flag(Bombos, !EventFlags, $40, $01)
%read_flag(Ether, !EventFlags, $20, $01)
%read_flag(Smith, !EventFlags, $04, $03)

PrepareStumpy:
    ; An uncollected gift must bypass both vanilla tree-state checks.
    LDA.l !NpcFlags
    AND.b #$20
    BEQ .uncollected
    LDA.l $7EF3C9 ; Run hi-jacked instruction
    JML return_check_stumpy_tree
.uncollected
    JML return_position_stumpy

ReadStumpyPhase:
    LDA.l !NpcFlags
    AND.b #$20
    BEQ .uncollected
    ; Once collected, retain the vanilla Flute dialogue/animation phases.
    LDA.l $7EF34C
    AND.b #$03
    BNE .uncollected
    LDA.b #$01
.uncollected
    RTL

macro grant_flag(name, flags, mask)
Grant<name>Item:
    LDA.l <flags>
    ORA.b #<mask>
    STA.l <flags>
    JML $87999D
endmacro
%grant_flag(SickKid, !NpcFlags, $01)
%grant_flag(Sahasrahla, !NpcFlags, $02)
%grant_flag(Stumpy, !NpcFlags, $20)

; Return the message ID in A (low) and Y (high), with A8/X8/Y8. With every
; pendant, give the same message as talking to him again.
ChooseSahasrahlaFollowup:
    LDY.b #$00
    LDA.l $7EF374
    AND.b #$07
    CMP.b #$07
    BEQ .every_pendant
    LDA.b #$35
    RTL
.every_pendant
    LDA.l $7EF300
    AND.b #$40                 ; Pedestal item taken
    BNE .pedestal_taken
    LDA.b #$2E
    RTL
.pedestal_taken
    LDA.b #$2F
    RTL

GrantOldManItem:
    LDA.l !SpawnVisitFlags
    ORA.b #$02
    STA.l !SpawnVisitFlags
    LDA.l !NpcFlags
    ORA.b #$04
    STA.l !NpcFlags
    JML $87999D

GrantWaterGift:
    LDA.w $0D90,X
    CMP.b #$1E
    BNE .catfish
    LDA.l !NpcFlags
    ORA.b #$08
    STA.l !NpcFlags
    LDA.l !KingZoraItem
    TAY
    JML $87999D
.catfish
    LDA.l !NpcFlags
    ORA.b #$10
    STA.l !NpcFlags
    LDA.l !CatfishItem
    TAY
    JML $87999D

macro prepare_item(name, flags, mask, item)
Prepare<name>Item:
    LDA.l <flags>
    ORA.b #<mask>
    STA.l <flags>
    LDA.l <item>
    TAY
    STZ.w $02E9 ; Run hi-jacked instruction
    RTL
endmacro
%prepare_item(Book, !NpcFlags, $80, !BookItem)
%prepare_item(Mushroom, !NpcFlags, $40, !MushroomItem)
%prepare_item(Powder, !EventFlags, $02, !PowderItem)

SaveSmithSword:
    LDA.l $7EF359
    STA.l !SmithSword
    ; Run hi-jacked instructions:
    LDA.b #$FF
    STA.l $7EF359
    RTL

PrepareSmithItem:
    ; A sword collected during forging has already restored and upgraded it.
    LDA.l $7EF359
    CMP.b #$FF
    BNE .restored
    LDA.l !SmithSword
    STA.l $7EF359
.restored
    LDA.l !EventFlags
    ORA.b #$04
    STA.l !EventFlags
    LDA.l !SmithItem
    TAY
    STZ.w $02E9 ; Run hi-jacked instruction
    RTL

GrantBatItem:
    LDA.l !EventFlags
    ORA.b #$01
    STA.l !EventFlags
    PHX
    LDA.l !BatItem
    TAY
    STZ.w $02E9
    JSL $87999D
    PLX
    RTL

PrepareGenerousItem:
    ; The caller has a bank-$1E JSR return on the stack. Tail-jump back to
    ; its original receipt routine; that routine's RTS consumes the return.
    PHP
    REP #$20
    LDA.w $048E
    CMP.w #$0123
    SEP #$20
    BEQ .mini_moldorm
    LDA.l !HypeCaveItem
    BRA .prepare
.mini_moldorm
    LDA.l !MiniMoldormItem
.prepare
    TAY
    PLP
    JML $9EF35A

GrantHeartItem:
    JSL ReadHeartItem
    TAY
    STZ.w $02E9
    JML $87999D

; Entry is A8/X8/Y8 with the sprite slot in X. Grant the current room's loose
; item. A Small Key is collected natively, without a receipt; its carrier
; plays the key sound. Other items are granted through a receipt. Preserve X.
GrantLooseItem:
    PHX
    JSL ReadLooseItem
    SEC
    SBC.b #!FirstSmallKeyReceipt
    CMP.b #!SmallKeyReceiptCount
    BCC .small_key
    JSL ReadLooseItem
    TAY
    STZ.w $02E9
    JSL $87999D
    PLX
    RTL
.small_key
    JSL !CollectSmallKey
    JSL CheckKeyMessage
    BCC .done
    JSL ReadLooseItem
    REP #$30
    AND.w #$00FF
    ASL A
    TAX
    LDA.l ItemReceiptMessages,X
    STA.w $1CF0
    SEP #$30
    JSL $9CFD69 ; PrepAndDisplayMessage
.done
    PLX
    RTL

; Entry is A8/X8/Y8 with a door index in A. Set carry to show the message of
; the door's Small Key: always outside the key's dungeon, and within it only
; with the Small Key message boxes customization. Preserve X/Y.
CheckKeyMessage:
    PHX
    PHY
    TAY
    LDA.l !KeyPickupMessage
    BNE .show
    LDA.b $1B
    BEQ .show
    LDA.w $040C
    CMP.b #!DungeonRows*2
    BCS .show
    ; Search the current dungeon's HUD row, which lists its doors.
    ASL A
    ASL A
    TAX
    TYA
    LDY.b #$08
.next_slot
    CMP.l !DungeonKeySlots,X
    BEQ .hide
    INX
    DEY
    BNE .next_slot
.show
    PLY
    PLX
    SEC
    RTL
.hide
    PLY
    PLX
    CLC
    RTL

; Return the current room's loose item in A. Preserve X/Y.
ReadLooseItem:
    PHX
    LDX.b $A0
    LDA.l !LooseItems,X
    PLX
    RTL

ReceiveHeartPieceItem:
    ; The sprite main routine was entered with JSR, not JSL. Resume in its
    ; original bank after granting so the vanilla flag setters return via RTS.
    PHX
    JSL ReadHeartItem
    TAY
    STZ.w $02E9
    JSL $87999D
    PLX
    JML $85F0C0

ReadHeartItem:
    PHX
    ; Boss drops are marked independently of the room's freestanding pickups.
    LDA.w $0D90,X
    BEQ +
    JMP .boss
+   LDA.b $1B
    BNE +
    JMP .outdoors
+
    PHP
    REP #$20
    LDA.w $048E
    CMP.w #$00E1
    BEQ .cave_0
    CMP.w #$00E2
    BEQ .cave_1
    CMP.w #$00EA
    BEQ .cave_2
    CMP.w #$011B
    BEQ .two_caves
    CMP.w #$0126
    BEQ .cave_5
    CMP.w #$0127
    BEQ .cave_6
    PLP
    LDA.b #$26
    BRA .finish
.cave_0
    PLP
    LDA.l !CaveItems
    BRA .finish
.cave_1
    PLP
    LDA.l !CaveItems+1
    BRA .finish
.cave_2
    PLP
    LDA.l !CaveItems+2
    BRA .finish
.two_caves
    PLP
    LDA.w $0D30,X
    AND.b #$01
    BNE .graveyard
    LDA.l !CaveItems+3
    BRA .finish
.graveyard
    LDA.l !CaveItems+4
    BRA .finish
.cave_5
    PLP
    LDA.l !CaveItems+5
    BRA .finish
.cave_6
    PLP
    LDA.l !CaveItems+6
    BRA .finish
.boss
    LDA.w $040C
    LSR A
    TAX
    LDA.l ChooseBossItem,X
    TAX
    LDA.l !BossItems,X
    BRA .finish
.outdoors
    LDA.b $8A
    CMP.b #$80
    BCS .find_screen
    ; The outgoing sprite stays in its physical room after $8A changes.
    LDA.w $0D20,X
    AND.b #$0E
    ASL A
    ASL A
    PHA
    LDA.w $0D30,X
    LSR A
    ORA $01,s
    TAX
    PLA
    LDA.l !SlotToArea,X
    ORA.l !OverworldSpriteWorld
.find_screen
    LDX.b #$09
.next_screen
    CMP.l HeartItemScreens,X
    BEQ .read_screen
    DEX
    BPL .next_screen
    LDA.b #$17
    BRA .finish
.read_screen
    LDA.l !OverworldItems,X
.finish
    PLX
    RTL

HeartItemScreens:
    db $03,$05,$28,$30,$35,$3B,$4A,$5B,$68,$81
ChooseBossItem:
    db $00,$00,$00,$01,$00,$04,$03,$08,$05,$07,$02,$06,$09

SpawnGroveItem:
    LDA.l !GroveItem
    CMP.b #!NothingReceipt
    BNE .check_collected
    LDA.l $7EF2AA
    ORA.b #$40
    STA.l $7EF2AA
    RTL
.check_collected
    LDA.l $7EF2AA
    AND.b #$40
    BNE .collected
    ; Run hi-jacked instructions:
    LDA.b #$36
    LDY.b #$00
    JML $898C5F
.collected
    RTL

GrantGroveItem:
    LDA.l $7EF2AA
    ORA.b #$40
    STA.l $7EF2AA
    LDA.l !GroveItem
    TAY
    JML $87999D

; Entry has the assigned receipt in Y, with A8/X8/Y8 and $02E9 clear. Start the
; fade to white, which removes the fog, for every item. Nothing creates no
; receipt, so release Link and restart the music here instead.
GrantPedestalItem:
    LDA.b #$2B                 ; Overworld submodule for the pedestal fade.
    STA.b $11
    LDA.b #$00
    STA.l $7EC007              ; Reset the fade step.
    CPY.b #!NothingReceipt
    BNE .grant
    STZ.w $02E4                ; Release the cutscene lock.
    STZ.w $037B                ; End the cutscene's invulnerability.
    LDA.b #$02
    STA.w $012C
    RTL
.grant
    JML $87999D

GrantMilestoneItem:
    LDA.b $1B
    BNE .dungeon_prize
    CPY.b #$10
    BEQ .ether
    CPY.b #$0F
    BNE .dungeon_prize
    LDA.l !EventFlags
    ORA.b #$40
    STA.l !EventFlags
    LDA.l !BombosItem
    BRA .tablet
.ether
    LDA.l !EventFlags
    ORA.b #$20
    STA.l !EventFlags
    LDA.l !EtherItem
.tablet
    TAY
    STZ.w $02E9
.dungeon_prize
    JML $87999D

; Outdoor tablets keep their native cutscenes but remove an empty falling reward.
; Entry is A8/X8/Y8, DB=$08. Preserve X/Y/DB and scratch RAM.
RunMilestoneItem:
    LDA.b $1B
    BNE .native
    LDA.w $0C5E,X
    CMP.b #$10
    BEQ .ether
    CMP.b #$0F
    BNE .native
    LDA.l !BombosItem
    CMP.b #!NothingReceipt
    BNE .native
    LDA.l !EventFlags
    ORA.b #$40
    BRA .remove
.ether
    LDA.l !EtherItem
    CMP.b #!NothingReceipt
    BNE .native
    LDA.l !EventFlags
    ORA.b #$20
.remove
    STA.l !EventFlags
    STZ.w $0C4A,X
    JML return_remove_milestone_item
.native
    ; Run hi-jacked instructions:
    LDA.w $0C5E,X
    CMP.w $CAA9

    JML return_check_milestone_item

ReadDungeonPrizeType:
    LDA.l !DungeonPrizeTypes,X
    RTL

; The prize fanfare has ended. A/X/Y are 8-bit, X is the receipt slot.
; Preserve X/Y and scratch RAM for the native receipt exit.
FinishCrystalPickup:
    LDA.l !CrystalCutscenes
    BEQ .skip

    ; Run hi-jacked instructions:
    LDA.b #$1A
    STA.w $012C

    JML return_raise_crystal
.skip
    ; The rising crystal grants the prize and the maiden advances NPC dialogue.
    PHX
    LDA.w $040C
    LSR A
    TAX
    LDA.l $7EF37A
    ORA.l $82A09B,X
    STA.l $7EF37A
    PLX
    AND.b #$7F
    CMP.b #$7F
    BNE .first_crystal
    LDA.b #$08
    STA.l $7EF3C7
    BRA .finish
.first_crystal
    JSR AdvanceCrystalProgress
.finish
    ; End the held-item pose and enter the same victory sequence as a pendant.
    STZ.w $0C4A,X
    STZ.w $0FC1
    STZ.w $02D8
    STZ.w $02DA
    STZ.w $037B
    STZ.w $02E9
    STZ.b $5D
    LDA.w $0C54,X
    JML return_start_boss_victory

ChooseBossVictorySequence:
    LDA.l !CrystalCutscenes
    BEQ .pendant
    ; Agahnim's exits branch before this hook; preserve the boss-room index.
    PHX
    LDA.w $040C
    LSR A
    TAX
    LDA.l !DungeonPrizeTypes,X
    PLX
    CMP.b #$40
    BEQ .crystal
.pendant
    JML return_pendant_boss_victory
.crystal
    JML return_crystal_boss_victory

ChooseCrystalBackdrop:
    ; Match vanilla's 16-bit A / 8-bit X/Y contract; only scratch $08 is written.
    REP #$20 ; Run hi-jacked instruction
    LDX.b #$14
    LDA.b $A0 ; Run hi-jacked instruction
.next_room
    DEX
    DEX
    CMP.l .rooms,X
    BNE .next_room
    LDA.l .tilemap_offsets,X
    STA.b $08 ; Run hi-jacked instruction
    JML return_build_crystal_backdrop

.rooms
    dw $0006,$005A,$0029,$0090,$00DE,$00A4,$00AC
    dw $00C8,$0033,$0007
.tilemap_offsets
    dw $1618,$1658,$1658,$1618,$0658,$1618,$1658
    ; Eastern/Desert use quadrant centers; Hera's prize falls at room center.
    dw $1658,$1618,$0EBA

PositionCrystalCutscene:
    ; Hera's centered backdrop and parallax need their own scroll and maiden origin.
    ; A is 16-bit and X/Y are 8-bit; clearing all sprites put the maiden in slot $0F.
    LDA.b $A0
    CMP.w #$0007
    BNE .finish
    LDA.w #$0F00
    SEC
    SBC.b $22
    STA.w $0422
    LDA.w #$00B8 ; Backdrop center $0108 minus screen Y $0050.
    SEC
    SBC.b $E8
    STA.w $0424
    SEP #$20
    LDA.b #$00
    STA.w $0D1F
    LDA.b #$0F
    STA.w $0D3F
    LDA.b #$04
    STA.w $0D0F
    LDA.b #$01
    STA.w $0D2F
.finish
    ; Run hi-jacked instructions:
    SEP #$30
    LDA.b #$01
    STA.w $0428

    JML return_position_crystal_cutscene

AdvanceCrystalProgress:
    LDA.l $7EF3C7
    CMP.b #$07
    BCS .done
    LDA.b #$07
    STA.l $7EF3C7
.done
    RTS

ShowCrystalSpeech:
    JSR AdvanceCrystalProgress
    PHX
    LDA.w $040C
    LSR A
    TAX
    LDA.l .message_ids,X
    LDY.b #$01
    PLX
    JSL $85E219
    JML return_crystal_speech

; Low byte of the $01xx opening speech, indexed by dungeon ID / 2.
.message_ids
    db $00,$00,$8D,$8E,$00 ; Sewers, Castle, Eastern, Desert, Agahnim
    db $31,$30,$35,$32     ; Swamp, Palace of Darkness, Mire, Skull
    db $34,$8F,$33,$36     ; Ice, Hera, Thieves, Turtle Rock

GrantAssignedItem:
    CPY.b #!NothingReceipt
    BNE .grant
    STZ.w $02E9
    CLC
    RTL
.grant
    TYA
    SEC
    SBC.b #!FirstSmallKeyReceipt
    CMP.b #!SmallKeyReceiptCount
    BCS .not_small_key
    JSL !CollectSmallKey
    BRA GrantNativeItem
.not_small_key
    CPY.b #!FirstCompassReceipt
    BCC .resolve
    CPY.b #!DungeonItemReceiptEnd
    BCS .resolve
    JSL CollectDungeonItem
    BRA GrantNativeItem
.resolve
    TYA
    JSL ResolveProgressiveItem
    CPY.b #$5F
    BNE .resolved
    PHA
    LDA.l !HighestShield
    CMP.b #$03
    BCS .highest_shield
    INC
    STA.l !HighestShield
.highest_shield
    PLA
.resolved
    TAY
    CPY.b #$50
    BNE .not_master_sword
    LDY.b #$01
.not_master_sword
    CPY.b #$51
    BEQ .capacity
    CPY.b #$53
    BNE GrantNativeItem
.capacity
    JSL !UpgradeCapacity
; Entered by fallthrough from GrantAssignedItem.
GrantNativeItem:
    ; Run hi-jacked instructions. PHK at the relocated address would select
    ; bank $A0, so load the original table bank explicitly instead.
    PHB
    LDA.b #$87
    PHA
    PLB
    LDA.b $4D
    JML $8799A2

; Receipt initialization uses the receipt-table bank. Its native exit
; restores the saved DB before returning to the caller.
BeginItemReceipt:
    ; Run hi-jacked instructions. Select the table bank instead of PHK.
    PHB
    PHA
    LDA.b #!ItemReceiptTables>>16
    PHA
    PLB
    PLA

    JML return_allocate_receipt_sprite

; Other constructors use DB=$89 for their own tables. Preserve X/Y/DB and
; scratch except the displaced graphics-ID store. Entry is A8/X8/Y8.
ReadReceiptGraphics:
    PHX
    TYX
    LDA.l ItemReceiptGraphics,X ; Run hi-jacked instruction
    PLX
    STA.b $72 ; Run hi-jacked instruction
    RTL

; Entry is A8/X8/Y8 with the receipt ancilla slot in X. Return the receipt's
; message in A16, compared with $FFFF (no message). Vanilla indexes the message
; table by twice the receipt ID in 8 bits, which cannot reach IDs from $80.
; Preserve X.
ReadReceiptMessage:
    ; Run hi-jacked instructions:
    LDA.w $0C5E,X
    ASL A
    TAY

    LDA.w $0C5E,X
    SEC
    SBC.b #!FirstSmallKeyReceipt
    CMP.b #!SmallKeyReceiptCount
    BCS .read
    JSL CheckKeyMessage
    BCS .read
    REP #$20
    LDA.w #$FFFF
    CMP.w #$FFFF
    RTL
.read
    PHX
    LDA.w $0C5E,X
    REP #$30
    AND.w #$00FF
    ASL A
    TAX
    LDA.l ItemReceiptMessages,X
    SEP #$10
    PLX
    CMP.w #$FFFF
    RTL

; All receipt messages, including heart pieces and the final pendant, reach
; this call with A8/X8/Y8. Only A is clobbered. Small Keys were filtered
; by ReadReceiptMessage before reaching this point.
DisplayReceiptMessage:
    LDA.l !OtherItemMessages
    BNE .show
    LDA.w $0C5E,X
    CMP.b #!FirstSmallKeyReceipt
    BCC .hide
    CMP.b #!FirstSmallKeyReceipt+!SmallKeyReceiptCount
    BCC .show
    CMP.b #!FirstCompassReceipt
    BCC .hide
    CMP.b #!DungeonItemReceiptEnd
    BCS .hide
    CMP.b #!FirstOverworldMapReceipt
    BCS .overworld_item

    ; A Compass, Big Key, or Map must identify its dungeon elsewhere.
    LDA.b $1B
    BEQ .show
    LDA.w $0C5E,X
    SEC
    SBC.b #!FirstCompassReceipt
.find_row
    CMP.b #!DungeonRows
    BCC .found
    SBC.b #!DungeonRows
    BRA .find_row
.found
    ASL A
    CMP.w $040C
    BEQ .hide
    CMP.b #$00
    BNE .show
    ; Hyrule Castle shares the Sewers receipt row.
    LDA.w $040C
    CMP.b #$02
    BEQ .hide
    BRA .show

    ; An overworld Map or Compass must identify its world outside it. Bit 6 of
    ; $7EF3CA is set in the Dark World.
.overworld_item
    SEC
    SBC.b #!FirstOverworldMapReceipt
    LSR A                    ; Carry set for the Dark World's
    LDA.b #$00
    BCC .light_world
    LDA.b #$40
.light_world
    EOR.l $7EF3CA
    AND.b #$40
    BEQ .hide
.show
    JML $9CFD69 ; Run hi-jacked instruction
.hide
    RTL

; Entry is A8/X8/Y8 with a Compass, Big Key, or Map receipt in Y. Set a dungeon's
; bit in the item's word, $7EF364 for Compasses, $7EF366 for Big Keys, or $7EF368
; for Maps, or an overworld item's bit, 1 for the Light World's and 0 for the Dark
; World's. Hyrule Castle's Map and Compass also set Agahnim's Tower's bit.
; Preserve X/Y.
CollectDungeonItem:
    PHP
    PHX
    PHY
    TYA
    SEC
    SBC.b #!FirstOverworldMapReceipt
    BCC .dungeon_item
    LDX.b #$04
    CMP.b #!FirstOverworldCompassReceipt-(!FirstOverworldMapReceipt)
    BCC .found_word
    SBC.b #!FirstOverworldCompassReceipt-(!FirstOverworldMapReceipt)
    LDX.b #$00
.found_word
    EOR.b #$03               ; 0 or 1 to bit 1 or bit 0
    DEC A
    ORA.l $7EF364,X
    STA.l $7EF364,X
    BRA .done
.dungeon_item
    TYA
    SEC
    SBC.b #!FirstCompassReceipt
    LDY.b #$00
.find_kind
    CMP.b #!DungeonRows
    BCC .found_kind
    SBC.b #!DungeonRows
    INY
    INY
    BRA .find_kind
.found_kind
    ASL A
    TAX
    REP #$20
    LDA.l DungeonItemMasks,X
    TYX
    CPX.b #$02
    BEQ .store               ; Big Key
    BIT.w #$8000
    BEQ .store               ; Not Hyrule Castle
    ORA.w #$0800
.store
    ORA.l $7EF364,X
    STA.l $7EF364,X
.done
    PLY
    PLX
    PLP
    RTL

; A16/X16. Return carry set with DrawMenuIcon's arguments in $00-$05 if the
; current dungeon's Map is held, or outside dungeons, the current world's. The Map
; goes in vanilla's spot, left of the heart pieces shown outside dungeons.
CheckMenuMap:
    LDA.l $7EF368
    STA.b $04
    JSR TestMenuItem
    BEQ .none
    LDA.w #$16EC
    STA.b $00
    LDA.w #$0001
    STA.b $02
    LDA.w #$F8E1             ; Vanilla ItemIcons_map
    STA.b $04
    SEC
    RTL
.none
    CLC
    RTL

; A16/X16. As CheckMenuMap, for the Compass: in vanilla's spot in dungeons, and
; otherwise in the Big Key's, right of the heart pieces.
CheckMenuCompass:
    LDA.l $7EF364
    STA.b $04
    JSR TestMenuItem
    BEQ .none
    LDA.w #$16F2
    BCC .dungeon
    LDA.w #$16F8
.dungeon
    STA.b $00
    LDA.w #$0001
    STA.b $02
    LDA.w #$F8B9             ; Vanilla ItemIcons_compass
    STA.b $04
    SEC
    RTL
.none
    CLC
    RTL

; A16/X16 with a word of saved Maps or Compasses in $04. Return Z clear if it has
; the current dungeon's bit, or outside dungeons, the current world's: bit 1 (Light
; World) or bit 0 (Dark World). Return carry set outside dungeons. Uses X.
TestMenuItem:
    LDA.l $7E040C
    AND.w #$00FF
    CMP.w #$00FF
    BEQ .overworld
    TAX
    LDA.l DungeonItemMasks,X
    BRA .test
.overworld
    LDA.l $7EF3CA
    AND.w #$0040
    BEQ .light
    LDA.w #$0001
    BRA .test
.light
    LDA.w #$0002
.test
    AND.b $04
    RTS

; Indexed by dungeon row, as vanilla's receipt masks. Hyrule Castle's items
; also count for the Sewers.
DungeonItemMasks:
    dw $C000,$C000,$2000,$1000,$0800,$0400,$0200
    dw $0100,$0080,$0040,$0020,$0010,$0008,$0004

; Resolve without granting so previews and collection select the same tier.
; Entry is A8/X8/Y8. Preserve X/Y/DB and leave direct-page scratch untouched.
; $5E-$61 match the source catalog; $62 is the local progressive boomerang, and
; $64 is ALTTPR's progressive bow.
ResolveProgressiveItem:
    CMP.b #$5E
    BNE .not_sword
    LDA.l $7EF359
    CMP.b #$FF
    BNE .read_sword
    LDA.l !SmithSword
.read_sword
    PHX
    TAX
    LDA.l ProgressiveSwordReceipts,X
    PLX
    RTL
.not_sword
    CMP.b #$5F
    BNE .not_shield
    PHX
    LDA.l !HighestShield
    TAX
    LDA.l ProgressiveShieldReceipts,X
    PLX
    RTL
.not_shield
    CMP.b #$60
    BNE .not_mail
    PHX
    LDA.l $7EF35B
    TAX
    LDA.l ProgressiveMailReceipts,X
    PLX
    RTL
.not_mail
    CMP.b #$61
    BNE .not_glove
    PHX
    LDA.l $7EF354
    TAX
    LDA.l ProgressiveGloveReceipts,X
    PLX
    RTL
.not_glove
    CMP.b #$62
    BNE .not_boomerang
    PHX
    LDA.l $7EF341
    TAX
    LDA.l ProgressiveBoomerangReceipts,X
    PLX
    RTL
.not_boomerang
    CMP.b #$64
    BNE .done
    ; Any owned bow, with or without arrows, becomes the silver bow.
    LDA.l $7EF340
    BEQ .bow
    LDA.b #$3B
    RTL
.bow
    LDA.b #$0B
.done
    RTL

; Index by the owned level (for shields, !HighestShield, so shop purchases and
; Pikit thefts do not shift the sequence); repeat the final receipt to cap each
; sequence.
; Sword-only $49 avoids the Fighter Sword receipt's bundled shield.
ProgressiveSwordReceipts:
    db $49,$01,$02,$03,$03
ProgressiveShieldReceipts:
    db $04,$05,$06,$06
ProgressiveMailReceipts:
    db $22,$23,$23
ProgressiveGloveReceipts:
    db $1B,$1C,$1C
ProgressiveBoomerangReceipts:
    db $0C,$2A,$2A

incsrc "item_graphics.inc"

assert pc() <= !free_space_bank_a0_end
