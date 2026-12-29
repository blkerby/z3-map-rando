; Stream overworld BG1/BG2 into 64x32 tilemaps. BG2 is fully streamed;
; BG1 uses the same renderer for bulk and gameplay edge loads. It applies to
; all areas, small and large. It differs from the vanilla
; streaming renderer (used by vanilla for BG2 in large areas) in that it draws new
; rows/columns in units of 8x8 tiles rather than 16x16, and only draws them
; across the visible area:
; rows of 33 tiles and columns of 29 tiles, compared to vanilla
; which would draw a 64x2 block (128 tiles). However, unlike vanilla,
; when both a row and column update are needed on the same frame,
; we don't try to spread them out onto different frames. It's ok because the
; updates are so much smaller.
;
; The fact that we draw only the visible region with no margin creates
; some complication with the mirror warp, where the HDMA wave effects could
; bring tiles into view outside the drawn window. This is handled by drawing
; margin columns when using the mirror. We also fix some vanilla issues
; with the mirror: vanilla has NMI overruns causing flashes of black
; bands at the top of the screen while using the mirror. It also
; begins reloading graphics while the palette is not yet fully faded to white;
; it can get away with this because the Dark World and Light World tilesets
; are aligned with each other, something we don't assume for custom tilesets.
; So we delay all reloading to happen under the cover of the fully white
; screen. Because of the elimination of the Map32 system (with its slow
; decompression step) this doesn't result in an overall slower sequence;
; in fact it's a bit faster than vanilla.
;
; The streamer owns every playable-overworld BG2 tilemap write. Vanilla still
; updates the logical Map16 map at $7E2000 and its persistence data, but its
; BG2 producers (full builds, scrolling stripes, and the immediate stripes of
; DrawMap16Anywhere, DrawPersistentMap16, and AlterMap16Hardcore) no longer
; expand those IDs into VRAM. Immediate Map16 changes keep the $1000/$14 stripe
; list with a 64x32 destination calculation; bulk loads and camera edges use the
; $1100/$18 DMA list. NMI processes $14 before $18, and edges are built after
; logical Map16 changes, so streamed edges never overwrite an immediate change
; with stale tiles. The main-loop/NMI handshake at $12 is the only
; synchronization; no resident-window or margin state persists between frames.
;
; A 33x29 bulk window fills most of the $1100 list (2148 bytes), so BG1 and
; BG2 bulk windows are queued on separate loading frames. The vanilla state
; machines already load the overlay one frame before they build BG2; the
; mirror instead uploads BG2 in its step 7 and BG1 in step 8, after the BG1
; scroll is finalized. Generated BG1 maps, composition, and camera behavior
; are described in docs/reference/engine/overworld_backgrounds.md.

lorom

incsrc "symbols.inc"

!free_space_bank_b2_start = $B28000
!free_space_bank_b2_end = $B29B00
!free_space_bank_82_start = $82F6FD
!free_space_bank_82_end = $82F720

!FilterSpritePaletteBackup = $7F5020

; Temporary parameters for the shared BG1/BG2 renderer. This documented free
; WRAM is only scratch during a renderer call; no state persists between frames.
!BGMap16SourceOffset = $7EC900
!BGVRAMBase = $7EC902
!BGLogicalMask = $7EC904
!OverworldScreenSize = $82F5F1
!BackgroundSettings = $7ECC72
!BackgroundPositionX = $7ECC77
!BackgroundPositionY = $7ECC79
!BG1VRAMOffsetX = $7ECC92
!BG1VRAMOffsetY = $7ECC94
!BGVRAMTileOffsetX = $7ECC96
!BGVRAMTileOffsetY = $7ECC98
; Scrolling BG1 transition flags:
;   $01: 1:1 camera-lockstep BG1 scroll active during submodule $06
;   $02: emit transparent tile $03BF instead of reading $7E4000
;   $04: source area had no BG1 (none -> backdrop)
;   $08: pending one-frame transparent BG1 clear before scroll start
;   $10: pending frame-1 leading-edge refresh for east/south scrolls
;   $20: pending scroll-start activation in BeginBG1ScrollTransition
!BG1TransitionMode = $7ECC9A
!BG1TransitionDestLayering = $7ECC9B
!BG1TransitionSourceColor = $7ECC9C
!MirrorFixedColor = $7EC90E

; Overworld_OperateCameraScroll
;
; Keep independent signed-byte camera deltas for generated BG1. Vanilla's
; 16-bit Y store at $069E overlaps the X byte at $069F.
org $82BB34
hook_OverworldCameraVerticalDelta:
    JSL RecordCameraDeltaY
    NOP

org $82BBEB
hook_OverworldCameraHorizontalDelta:
    JSL RecordCameraDeltaX
    NOP

; OverworldScrollTransition writes one cardinal-axis delta in 8-bit mode.
org $82BF4C
hook_OverworldTransitionCameraDelta:
    JSL RecordTransitionCameraDelta
    NOP
    NOP

; South transitions nudge vertical scroll by +2 before scrolling starts, and
; north transitions nudge by -2 on the final scroll frame. Record both in
; !BackgroundDeltaY so generated BG1 stays synchronized across vertical scrolls.
org $82AAF5
hook_OverworldSouthScrollAdjust:
    JSL RecordSouthScrollAdjust
    BRA return_OverworldSouthScrollAdjust
assert pc() <= $82AAFD
org $82AAFD
return_OverworldSouthScrollAdjust:

org $82BF9E
hook_OverworldNorthScrollFinalAdjust:
    JSL RecordNorthScrollAdjust
    BRA return_OverworldNorthScrollFinalAdjust
assert pc() <= $82BFA6
org $82BFA6
return_OverworldNorthScrollFinalAdjust:

; Module09_LoadNewSprites normally invokes Overworld_SetFixedColAndScroll here.
; Stage scrolling BG1 transitions instead, deferring destination backdrop setup
; until the scroll completes whenever either side uses BG1.
org $82AB11
hook_PrepareScrollingTransitionBG1:
    JSL PrepareBG1ScrollTransition
    BRA return_StartOverworldScrollTransition
assert pc() <= $82AB26
org $82AB26
return_StartOverworldScrollTransition:

; Credits_HandleCameraScrollControl duplicates the ordinary camera stores.
org $8ED906
hook_CreditsCameraVerticalDelta:
    JSL RecordCameraDeltaY
    NOP

org $8ED979
hook_CreditsCameraHorizontalDelta:
    JSL RecordCameraDeltaX
    NOP

; VerifyExplosionPrize reaches this only after the boss explosion succeeds.
; Entry has 8-bit A/X/Y. Preserve A/X/DB and scratch; only displaced LDY/CPY
; change Y and flags.
org $89EE30
hook_complete_boss_defeat:
    JSL EndRainAfterBossDefeat
    NOP

; These bosses spawn the heart container from their own death routines.
org $85A07A
hook_complete_armos_knights_defeat:
    JSL EndRainAndSpawnHeartContainer

org $85A539
hook_complete_lanmolas_defeat:
    JSL EndRainAndSpawnHeartContainer

; In the Light World, ignore Flute ownership both at spawn and while playing.
org $8690BD
hook_prepare_light_world_flute_kid:
    BRA return_position_flute_kid
org $8690C9
return_position_flute_kid:

org $86AF9B
hook_check_flute_kid_fade:
    BRA return_check_flute_kid_range
org $86AFA3
return_check_flute_kid_range:

org $86AFD3
hook_start_flute_kid_fade:
    JSL EndRainBeforeFluteKidFade

org $86B001
hook_step_flute_kid_fade:
    JSL StepFluteKidFade

org $86B015
hook_finish_flute_kid_fade:
    JSL RestoreFluteKidFade

org $86F0D4
hook_begin_agahnim_defeat:
    JSL EndRainAndKillFellowSprites

; The Desert prayer fades out Rain as it begins, ends the storm while the
; screen is dark, and starts normal Light World music once the iris has
; reopened, as the statues' rumble replaces the prayer's hum.
;
; PerformDesertPrayer, entered with A8; it returns next.
org $87AA85
hook_start_desert_prayer_music:
    JSL FadeRainForDesertPrayer
    NOP
assert pc() == $87AA8A

; DesertPrayer_InitializeCutscene, $B0=2, after the palette filter has fully
; darkened the screen. The interface runs the rain handler before this
; submodule, so the overlay retires on the next, still dark, frame.
org $80F8C6
hook_initialize_prayer_iris:
    JSL EndRainAndInitializePrayerIris

; BuildPrayerHDMATable, $B0=4, once the reopened iris covers the screen,
; replacing vanilla's maximum-volume command. A8/X8.
org $87EB79
hook_finish_desert_prayer_music:
    JSL FinishDesertPrayerMusic
    NOP
assert pc() == $87EB7E

; OverworldOverlay_HandleRain
;
; Every fourth game frame, the rain animation advances to another quarter of
; the 512x256 BG1 tilemap: 128 pixels right and 64 pixels down.
org $82A3C4
hook_run_rain_effects:
    JML RunRainEffectsWhenSelected
assert pc() == $82A3C8

; OverworldOverlay_HandleRain changes between half color math and full-bright
; lightning. OBJ palettes 0-3 need the same transition in software. Redirect
; vanilla's non-flash branch away from $82A401 so it does not land inside the JML.
org $82A3F2
    BNE rain_no_color_math_change
assert pc() == $82A3F4

org $82A3FF
hook_set_rain_color_math:
    JML SetRainColorMath
assert pc() == $82A403

org $82A403
return_rain_color_math:

org $82A407
    REP #$20

    LDA.b $E0
    CLC
    ADC.w #$0080
    STA.b $E0

    LDA.b $E6
    CLC
    ADC.w #$0040
    STA.b $E6

    SEP #$20
    BRA return_rain_scroll_offsets

rain_no_color_math_change:
    LDA.b $1A
    BRA return_rain_color_math
assert pc() <= $82A423

org $82A423
return_rain_scroll_offsets:

; Overworld_EaseOffScrollTransition
;
; The last 8 or 9 frames of a scroll load no assets, so use the first 8 to
; upload rain's tilemap.
org $82AB4D
hook_advance_scroll_ease_off:
    JSL AdvanceScrollEaseOff
assert pc() == $82AB51

; ReloadSubscreenOverlay
;
; Generated gameplay backgrounds replace vanilla's area-specific synthetic
; overlay selection. Rain uses its saved event bit; authored BG1
; takes precedence through the generated rain-context table. Presentation
; modules continue through the vanilla selector.
org $82AE77
hook_select_generated_background:
    JML SelectGeneratedBackground
    NOP
assert pc() == $82AE7C

; Overworld_CopyPalettesToCache has just copied the unfiltered source palette
; to the displayed palette. Apply rain before requesting the CGRAM upload.
org $82C517
hook_present_overworld_palettes:
    JML PresentOverworldPalettes
assert pc() == $82C51B

; ResetTransitionPropsAndAdvanceSubmodule
;
; ApplyPaletteFilter steps displayed colors according to the components of
; their source in $7EC300. Set up matching colors before the first step.
org $828BDE
hook_present_filter_fade_palettes:
    JML PresentFilterFadePalettes
assert pc() == $828BE2

org $828BE3
return_present_filter_fade_palettes:

org $82ADAC
hook_mosaic_blackout:
    JSL FinishMosaicFadeOut
assert pc() == $82ADB0

org $82B021
hook_mosaic_recover_song_and_set_moving:
    JSL FinishMosaicFadeIn
    NOP
    NOP
assert pc() == $82B027

; Generated forced-blank loads replace the vanilla sprite conversion.
org $82B097
hook_mosaic_load_sprite_graphics:
    JSL PrepareMosaicFadeIn
assert pc() == $82B09B

; Overworld_SetFixedColAndScroll
;
; During an ordinary area transition, vanilla immediately moves the Castle
; and Pyramid BG1 overlay to fixed coordinates while every other overlay keeps
; its previous position. Skip that special setup so the old area's BG1 does
; not jump when either destination is randomized next to another overlay.
org $8BFF76
    BRA return_OverworldSetFixedColAndScrollAfterOverlaySpecialCase

org $8BFF9D
return_OverworldSetFixedColAndScrollAfterOverlaySpecialCase:

; OverworldScrollTransition
;
; Vanilla advances BG2 each frame but omits the matching BG1 store for areas
; $1B and $5B. Apply the ordinary store for every area so Castle and Pyramid
; BG1 scroll smoothly through the transition too.
org $82BF65
    BRA return_OverworldScrollTransitionBG1Store

org $82BF6F
return_OverworldScrollTransitionBG1Store:

; Module09_LoadNewMapAndGFX
;
; Vanilla contexts: modules $09/$0B, submodules $03 and $11, while preparing
; the destination map for an area transition.
;
; Vanilla increments $0710 until its initial mode-$03 stripe upload clears it.
; That upload is disabled, so clear any reservation inherited from pre-scroll
; asset loading. The new edge preload sets $0710 again if it queues $18 work.
org $82AACE
    STZ.w $0710

; Module09_21
;
; Vanilla context: modules $09/$0B, submodule $21, after submodule $20
; restores the BG1 overlay on return from the world map.
;
; This forced-blank reload stage follows the BG1 overlay upload in submodule
; $20. Replace its obsolete small/large-area BG2 builder with the bulk
; renderer and restore the rain tint before Module09_22 fades the screen in.
org $82EA89
hook_restore_world_map_background:
    JSL BG2BulkRender
    JSL !RebuildRainSpritePalettes
    SEP #$20
    INC.b $11
    STZ.b $13
    RTS
assert pc() == $82EA98

; MirrorWarp_LoadSpritesAndColors
;
; Vanilla contexts: modules $09/$0B, submodules $23 and $2C, with $B0=$04
; while completing a mirror warp.
;
; The first half of this routine saves and adjusts the vanilla BG2 renderer
; cursors, calls BuildOverworldFromMap16, and restores the cursors. Skip
; directly to the sprite-palette work that follows.
org $82B283
    JMP.w $B2CE

; MirrorWarp_LoadSpritesAndColors has just selected the destination fixed
; color. Cache it before the remaining sprite work can run across an NMI;
; Module $15 keeps the PPU white until the normal fade resumes.
org $82B2EB
    JML CaptureMirrorWarpFixedColor
assert pc() == $82B2EF

; MirrorWarp_FinalizeAndLoadDestination runs once the white fade has ended.
org $82B186
hook_finalize_mirror_warp:
    JSL FinishMirrorWarpFadeIn
    NOP
assert pc() == $82B18B

; RefreshEquipmentPalettes, PaletteLoad_LinkGloves, and PaletteLoadMultiple_Arbitrary
; write untinted equipment colors directly to the displayed palettes.
org $82FDE9
hook_finish_equipment_palette_refresh:
    JML FinishEquipmentPaletteLoad

org $9BEE35
hook_finish_glove_palette_load:
    JML FinishEquipmentPaletteLoad

org $9BEF7D
hook_load_displayed_palette:
    JSL BeginDisplayedPaletteLoad
    NOP
assert pc() == $9BEF82

; ReloadSubscreenOverlay sets the destination layer configuration before its
; relocated tilemaps are ready. Defer it during the active-display Agahnim
; transition so the saved configuration can be restored after the reload.
org $82AF5B
hook_ReloadSubscreenOverlaySetLayers:
    JML SetOverworldSubscreenLayers
assert pc() == $82AF5F

org $82AF63
return_ReloadSubscreenOverlaySetLayers:

; MirrorWarp_HandleCastlePyramidSubscreen enables the pyramid subscreen after
; the logical overlay load. Keep it hidden during the Agahnim transition.
org $82B22B
hook_MirrorWarpEnableSubscreenAfterOverlayLoad:
    JSL EnableMirrorWarpSubscreenUnlessModule15
assert pc() == $82B22F

; Module09_2E_Whirlpool
;
; The logical overlay loads remain, but the new streamer replaces the vanilla
; $0C/$0D BG1 half-tilemap uploads.
;
; $B0=$03, Module09_2E_03_FindDestination. ReloadSubscreenOverlayAndAdvance
; has just loaded the destination overlay and queued its BG1 bulk window.
; Preserve the displaced $15 clear, omit OAM for that NMI, and continue with
; the vanilla blue-screen setup.
org $82B3C7
    STZ.b $15
    INC.w !NMISkipOAM
    BRA return_WhirlpoolBeforeBlueRemoval
    NOP

; $B0=$04 or $06, Module09_2E_04. Vanilla queued one BG1 half through
; $17=$0D. That upload is obsolete, so advance directly to the next state.
org $82B3CF
    BRA return_WhirlpoolBeforeStateAdvance
    NOP
    NOP
    NOP
    NOP

; $B0=$05, Module09_2E_05_LoadDestinationMap. Overworld_LoadOverlayAndMap
; has just queued the BG2 bulk window. Replace the following $17=$0C upload
; with the OAM omission needed by the BG2 NMI, then enable the blue screen.
org $82B3D9
    INC.w !NMISkipOAM
    BRA return_WhirlpoolBeforeBlueScreenEnable
    NOP

org $82B426
return_WhirlpoolBeforeBlueRemoval:

org $82B42A
return_WhirlpoolBeforeBlueScreenEnable:

org $82B42E
return_WhirlpoolBeforeStateAdvance:

; MirrorWarp_Initialize
;
; Before changing $8A to the destination world, fill the source-world columns
; that the horizontal-scroll HDMA can expose outside the normal 33-tile
; windows.
org $82B158
    JSL hook_MirrorWarpBeforeWorldChange

; MirrorWarp_BuildWavingHDMATable
;
; Keep HDMA off on mirror frames that queue a large NMI transfer. The screen
; is white during these loading steps. While the destination tilemap is being
; staged, keep it off until the final margin repair has also been transferred.
org $80FE64
    JML hook_MirrorWarpWavingFrameAfterAnimation

; AnimateMirrorWarp_DrawDestinationScreen
;
; Unlike the ordinary full-load paths, this calls
; DrawOverworldQuadrantsAndOverlays as a subroutine and returns without
; falling through to OverworldBuildMapAndTrigger. Replace its final
; "INC $0710 : RTL" with a mirror wrapper around the common bulk renderer.
org $80D8F7
    JML RenderMirrorWarpBG2

; AnimateMirrorWarp step 5, AnimateMirrorWarp_TriggerOverlayA_2.
; MirrorWarp_HandleCastlePyramidSubscreen has just selected and loaded the
; logical overlay. Skip the following vanilla $17=$0C BG1 half upload and
; return through the routine's existing RTL at $80D8F2.
org $80D8EB
    BRA return_MirrorWarpAfterOverlayAUpload

org $80D8F2
return_MirrorWarpAfterOverlayAUpload:

; AnimateMirrorWarp step 8, AnimateMirrorWarp_DoSpritesPalettes.
; MirrorWarp_LoadSpritesAndColors has just calculated the destination BG1 base
; scrolls, but the common module tail has not copied them to the finalized
; scrolls yet. Finalize them before replacing the vanilla $17=$0C half upload
; with our BG1 bulk window.
org $80D8FF
hook_MirrorWarpBeforeBG1BulkRender:
    JML RenderMirrorWarpBG1AndHideBackgrounds

; The now-unreachable remainder of step 8 is reused as a bank-00 trampoline
; for the step-10 mirror margins.
org $80D903
    JML hook_MirrorWarpMarginPhase

; AnimateMirrorWarp_TriggerOverlayB is used by both steps 6 and 9. Its only
; purpose was the vanilla $17=$0D BG1 half upload, so both steps now return.
org $80D907
    RTL

; AnimateMirrorWarp_LoadSubscreen, step 11: reveal the selected destination
; overlay instead of using vanilla's area list. Entry has A8/X8/Y8; only A/P
; change, with X/Y, DB, DP, scratch RAM, and the caller's stack preserved.
org $80DAA3
hook_reveal_mirror_destination:
    JSL SetMirrorWarpDestinationSubscreen
    BRA return_mirror_destination_subscreen

org $80DAD1
return_mirror_destination_subscreen:

; AnimateMirrorWarp vector entry 10
;
; The common bulk renderer already installs the complete destination tilemap
; during step 7. Keep step 9 pointing at the no-op routine above, and redirect
; step 10 to the $80D903 trampoline so it adds margins after its normal
; animated-tile decompression.
org $80D880
    db $07, $03

; OverworldBuildMapAndTrigger
;
; This is the common full-overworld BG2 build path. Its vanilla entry paths
; are:
; - $08/$0A:$02:
;     Module08_02_LoadAndAdvance -> LoadAndBuildOverworldScreen
;     -> DrawOverworldQuadrantsAndOverlays -> this routine.
; - $09/$0B:$19:
;     Module09_19 -> Module08_02_LoadAndAdvance
;     -> LoadAndBuildOverworldScreen -> DrawOverworldQuadrantsAndOverlays
;     -> this routine.
; - $09/$0B:$21:
;     Module09_21 -> this routine directly.
; - $09/$0B:$28:
;     overworld submodule table -> LoadAndBuildOverworldScreen
;     -> DrawOverworldQuadrantsAndOverlays -> this routine.
; - $09/$0B:$2E with $B0=$05:
;     Module09_2E_05_LoadDestinationMap -> Overworld_LoadOverlayAndMap
;     -> LoadAndBuildOverworldScreen_long -> LoadAndBuildOverworldScreen
;     -> DrawOverworldQuadrantsAndOverlays -> this routine.
; - $0E:$0A with $0200=$08:
;     Module0E_0A_FluteMenu -> Overworld_LoadOverlayAndMap
;     -> the same LoadAndBuildOverworldScreen path.
; - Top-level $18 with $0200=$04:
;     Module18_04 -> Overworld_LoadOverlayAndMap
;     -> the same LoadAndBuildOverworldScreen path.
; - Top-level $19 with $B0=$04:
;     Module19_04_LoadAndSongAndAdvance -> Module08_02_LoadAndAdvance
;     -> the same LoadAndBuildOverworldScreen path.
; - Top-level $1A credits, with $11=$00,$04,$06,$08,$0A,$0C,$0E,$10,$12,
;   $18,$1A,$1C, or $1E and $B0=$02:
;     Credits_LoadNextScene_Overworld -> Credits_LoadOverworldScene
;     -> Credits_LoadOverworldScene_LoadMap -> LoadAndBuildOverworldScreen
;     -> DrawOverworldQuadrantsAndOverlays -> this routine.
;
; Except for $09/$0B:$21, these paths fall through from
; DrawOverworldQuadrantsAndOverlays; they do not call this label explicitly.
;
; Skip the BG2-only cursor setup and BuildOverworldFromMap16 call. Resume at
; the existing stack-restoration tail, then replace its BG2 mode $04 request
; with the new bulk renderer.
org $82EAF4
    BRA +
org $82EB04
+

org $82EB11
    JSL BG2BulkRender
    NOP
    NOP
    NOP

; DrawOverworldQuadrantsAndOverlays
;
; Vanilla replaces its first logical Map16 row at $7E4000-$7E407E with blank
; tile $0DBE. In vanilla, nothing appears to consume that cleared row, so it
; has no clear purpose: the VRAM tilemap is already populated before the clear.
; It would, however, mess up our streaming renderer, so we skip it.
org $82EC2E
    BRA return_DrawOverworldAfterFirstRowClear

org $82EC4C
return_DrawOverworldAfterFirstRowClear:

; SomeTilemapChange
;
; Module09_LoadNewMapAndGFX performs the same clear during scrolling
; area transitions. Again we skip it.
org $82ED51
    BRA return_ScrollingTransitionAfterFirstRowClear

org $82ED6B
return_ScrollingTransitionAfterFirstRowClear:

; LoadOverworldOverlay
;
; Playable-overworld paths retain the logical flat-overlay load but skip
; BuildBGOverlayFromMap16 and its $17=$04 full upload. Presentation modules
; retain the vanilla build and upload.
org $82FA7D
    JSR hook_LoadOverworldOverlayBeforeUploadRequest
    BEQ return_LoadOverworldOverlayAfterUploadRequest
    STA.b $17
    STA.w $0710

org $82FA87
return_LoadOverworldOverlayAfterUploadRequest:

; Overworld_LoadSubscreenAndSilenceSFX1
;
; Hook the overlay loading to set up the PPU for a 64x32 BG1 tilemap.
; Initial normal/special overworld loads reach this under forced
; blank, allowing the PPU to be configured. For transitions that have
; an activate display (mirror, whirlpool) the PPU setup is assumed to
; already be correct.
org $82AE3B
    JSL hook_LoadOverworldSubscreenBeforeSFX
    NOP

; LoadOverworldOverlay is shared by gameplay loads and self-contained scenes.
; Every caller keeps the logical overlay at $7E4000 and uses the 64x32 BG1
; ring. Module $15 queues its window later in the mirror sequence.
;
; The caller stores a nonzero return value in $17 as the NMI update mode:
;   $00: queue no BG1 upload (disabled or streamed overlay);
;   $04: upload the final credits' static shared BG1/BG2 tilemap;
;   $0D: upload rain's 64x32 tilemap from the former 4 KiB staging half.
; This routine uses free space left by the obsolete overlay loader.
org $82F544
hook_LoadOverworldOverlayBeforeUploadRequest:
    LDA.b $10
    CMP.b #$1A                  ; Final credits retain one static full tilemap.
    BNE .not_final_credits

    LDA.b $11
    CMP.b #$20
    BNE .not_final_credits

    REP #$20
    LDA.w #$6000                ; Rebase vanilla's shared map from $1000.
    STA.b $CC
    SEP #$20

    JSR.w $FA8A                 ; BuildBGOverlayFromMap16
    LDA.b #$04
    RTS

.not_final_credits
    LDA.b $10
    CMP.b #$15                  ; Mirror step 8 queues its streamed BG1.
    BEQ .done
    CMP.b #$19                  ; Triforce-room scrolls finalize one phase later.
    BEQ .done

    ; Rain is a complete static 64x32 tilemap. Build all 16 Map16 rows and
    ; return vanilla's 4 KiB former-half upload instead of a visible window.
    LDA.b $8C
    CMP.b #$9F
    BNE .streamed_window

    REP #$20
    LDA.w #$6800                ; Final overworld BG1 tilemap base.
    STA.b $CC
    SEP #$20

    JSR BuildRainTilemap
    LDA.b #$0D
    RTS

.streamed_window
    ; $11 selects the outer Module09/0B submodule. Values $23 and $2C both
    ; run the mirror animation state machine; this routine is reached during
    ; its inner $0200 step 5, before BG1 scrolls are finalized. Return without
    ; uploading here, because the step-8 hook uploads BG1 after
    ; Overworld_SetFixedColAndScroll.
    LDA.b $11
    CMP.b #$23                  ; Module09/0B:$23, normal mirror warp.
    BEQ .done
    CMP.b #$2C                  ; Module09/0B:$2C, return-portal mirror warp.
    BEQ .done

.render
    ; Other paths use the same earlier phase in which vanilla uploaded BG1.
    ; Their callers build BG2 in a later phase.
    ; The hobo overlay selects its lower logical half by adding $0100 to BG1
    ; after this call. Render from that final scroll now; vanilla will update
    ; the base scroll immediately afterward.
    LDA.b $8C
    CMP.b #$94
    BNE .scroll_ready

    REP #$20
    LDA.b $E6
    ORA.w #$0100
    STA.w $0124
    SEP #$20

.scroll_ready
    JSL BG1BulkRender

.done
    LDA.b #$00
    RTS

; Select the overworld's 64x32 BG1 layout, then reproduce the SFX write
; displaced at Overworld_LoadSubscreenAndSilenceSFX1.
hook_LoadOverworldSubscreenBeforeSFX:
    LDA.b #$69                  ; base=$6800, width=64, height=32
    STA.w $2107                 ; BG1SC

    ; Run hi-jacked instructions:
    LDA.b #$05                  ; SFX1.05
    STA.w $012D

    RTL

; Build rain's complete 64x32 tilemap in vanilla's former-half staging buffer.
; The shared builder walks backward, two Map16 rows per iteration, so adding
; $0800 starts at logical row 15 and eight iterations finish at row 0.
org $82F6B1
BuildRainTilemap:
    PHB

    LDA.b #$7F                  ; Short staging-buffer accesses use bank $7F.
    PHA
    PLB

    REP #$30

    LDA.w #$4000
    STA.b $04                   ; Low word of the 24-bit Map16 source pointer.

    LDA.w #$007E
    STA.b $06                   ; Pointer bank: $04-$06 now contains $7E4000.

    LDA.b $84                   ; Vanilla's cursor into the logical Map16 map.
    CLC
    ADC.w #$0800                ; 16 Map16 rows * $80 bytes per WRAM row.
    STA.b $84                   ; Begin the backward build at source row 15.

    STZ.b $0A                   ; Destination-address table cursor.
    STZ.b $0E                   ; Expanded tile-data cursor.

    LDA.w #$0008                ; Eight iterations * two rows = 16 rows.
    STA.b $08

    JMP.w $FABD                 ; Shared loop restores DB and returns.

; Convert the builder's logical row into a physical tilemap offset. Rain wraps
; through one 32-tile-high BG1 screen; every other vanilla builder retains its
; 64-tile-high upper/lower-screen selection.
BGBuilderCalculateRowOffset:
    LDA.b $88                   ; Logical Map16 row being placed in the tilemap.
    AND.w #$000F
    ASL A                       ; Map16 row * 64 VRAM words.
    ASL A
    ASL A
    ASL A
    ASL A
    ASL A
    STA.b $00                   ; Physical row offset before adding the BG base.

    LDA.b $CC                   ; Destination base: $0000 for BG2, $1000 for BG1.
    BEQ .use_lower_screen       ; BG2 retains its vertical screen block.

    LDA.b $8C
    CMP.w #$009F
    BEQ .done                   ; Rain has no lower vertical screen block.

.use_lower_screen
    LDA.b $88
    AND.w #$0010
    BEQ .done

    LDA.b $00                   ; Select the lower pair of 32x32 screen blocks.
    ORA.w #$0800
    STA.b $00

.done
    RTS

assert pc() <= $82F6FD

org !free_space_bank_82_start

hook_Module19AfterPaletteCacheCopy:
    JSR.w $C44F                 ; Run hi-jacked instruction

    REP #$20
    LDA.w #$0100                ; Phase 4 will expose BG1's right-hand half.
    STA.w $0120                 ; Render that forthcoming viewport now.
    SEP #$20

    JSL BG1BulkRender
    INC.b $B0                   ; Run hi-jacked instruction
    RTS

hook_CreditsCoolBackgroundAfterOverlayLoad:
    REP #$20

    ; Run hi-jacked instructions:
    STZ.b $E0
    STZ.b $E6

    STZ.w $0120
    STZ.w $0124
    JMP.w $AE40                 ; Run hi-jacked instruction

assert pc() <= !free_space_bank_82_end

; CreateInitialNewScreenMapToScroll
;
; Vanilla contexts: modules $09/$0B, submodules $03 and $11, after the
; destination area's logical Map16 data has been loaded.
;
; Skip the vanilla stripe setup. BG2StreamVertical refreshes the destination
; edge on the first scroll step, after perpendicular camera alignment.
org $82ED95
    RTS

; OverworldTransitionScrollAndLoadMap
;
; Vanilla contexts: modules $09/$0B during scrolling area transitions,
; including the final easing frames.
;
; The caller owns transition control and clears $0416 after this call. This
; routine's only contribution is another vanilla BG2 mode $03 stripe batch.
org $82EF72
    SEP #$30
    RTS

; OverworldHandleMapScroll
;
; Vanilla contexts: ordinary overworld camera movement and several scripted
; overworld movement sequences.
;
; This routine only consumes $0416 to build vanilla BG2 stripes and uses
; $0418 to serialize diagonal stripes across frames. Skip the whole consumer.
; Do not clear either variable here: $0418 also records the direction of
; transitions for movement code.
org $82EFD7
    RTS

; Credits_OperateScrollingAndTilemap
;
; Credits use the same overworld rings but update their scrolls outside the
; normal overworld module. Stream their finalized BG2 and BG1 edges each frame.
org $8285B9
    JML hook_CreditsAfterScrollUpdate
    NOP
    NOP
    NOP
    NOP
    NOP
assert pc() == $8285C2

; Module18_GanonEmerges queues the Pyramid hole outside ordinary gameplay.
org $829E22
hook_finalize_ganon_cutscene:
    JML DrawGanonCutsceneRedraw
assert pc() == $829E26

; Credits_LoadCoolBackground resets its overlay scroll after loading it in
; vanilla. Reset both live and finalized scrolls first so the ring is built at
; the position the scene will display.
org $8285F1
    JSR hook_CreditsCoolBackgroundAfterOverlayLoad
    NOP
    NOP
    NOP
    NOP
    NOP
    NOP
    NOP
    NOP
assert pc() == $8285FC

; Module19_03_PrepTileSetsPalette
;
; The Triforce room advances its BG1 horizontal scroll to $0100 in the next
; phase. Render that forthcoming viewport now, before BG2 is built.
org $829F7A
    JML hook_Module19AfterPaletteCacheCopy
    NOP
    NOP
assert pc() == $829F80

; CopyMap16ToBuffer
;
; Replace the vanilla 64-row physical destination calculation with the shared
; calculation above. Only the dedicated rain build omits the lower screen.
org $82FB28
    JSR BGBuilderCalculateRowOffset
    BRA +
org $82FB48
+

; OverworldCameraBoundaryCheck
;
; Ordinary overworld camera movement records every crossed 16-pixel boundary
; in $0416 solely to request work from OverworldHandleMapScroll. The new
; streamer compares the finalized 8-pixel scroll positions instead, so skip
; this obsolete producer.
org $82BCE4
    BRA +
org $82BCED
+

; Module09_Overworld / Module0B_OverworldSpecial
;
; These modules add the current shake offset to both layers after their
; submodule has run. Each replacement routine compares and stores its own
; finalized axis. The four calls append to one $1100 list in this order:
; BG2 horizontal, BG2 vertical, BG1 horizontal, BG1 vertical. The last call
; terminates and requests the combined list.
;
; The first five replaced bytes are:
;   STA $E2
;   STA $011E
org $82A37D
    JSL BG2StreamHorizontal
    NOP
;
; The second five replaced bytes are:
;   STA $E8
;   STA $0122
org $82A389
    JSL BG2StreamVertical
    NOP
;
; The third five replaced bytes are:
;   STA $E0
;   STA $0120
org $82A395
    JSL BG1StreamHorizontal
    NOP
;
; The fourth five replaced bytes are:
;   STA $E6
;   STA $0124
org $82A3A1
    JSL BG1StreamVertical
    NOP

; Module0E_Interface
;
; Leave generated BG1's finalized position untouched during the item menu,
; dialogue, and the initial world-map fade. Actual Mode 7 phases retain
; vanilla's $E0/$E6 finalization.
org $80F861
hook_Module0EFinalizeBG1Scroll:
    JML FinalizeInterfaceBG1Scroll
assert pc() == $80F865

org $80F873
return_Module0EFinalizeBG1Scroll:

; DrawMap16Anywhere and AlterMap16Hardcore append immediate Map16 changes to
; the existing $1000/$14 stripe list. Keep those producers, but replace their
; duplicated vanilla 64x64 destination calculation with the 64x32 BG2 ring.
;
; AlterMap16Hardcore has already saved A, written the logical Map16 value, and
; pushed X. Its stripe emitter begins at $9BCA23 after this replacement.
org $9BC9E9
    STX.b $00
    JSR.w BG2FindMap16VRAMAddress
    BRA +
org $9BCA23
+

; Input: $00 = byte offset of the Map16 tile in the 64x64 WRAM map.
; Output: $02 = top-left BG2 VRAM word in the 64x32 tilemap.
;
; Each Map16 tile is two 8x8 tiles wide and high. Map16 column bit 4 selects
; the second 32x32 screen block; Map16 row bits 0-3 wrap through its 16
; physical Map16 rows.
org $9BCA69
BG2FindMap16VRAMAddress:
    LDA.b $00
    AND.w #$0020
    ASL A
    ASL A
    ASL A
    ASL A
    ASL A
    STA.b $02                   ; $0000 or right-hand block $0400.

    LDA.b $00
    AND.w #$001F
    ORA.b $02
    STA.b $02                   ; Even 8x8 X within the screen block.

    LDA.b $00
    AND.w #$0780
    LSR A
    ORA.b $02
    CLC
    ADC.w #$6000
    STA.b $02                   ; Physical row * 32 words plus BG2 base.
    RTS

assert pc() <= $9BCA9F

;---------------------------------------------------------------------------------------------------
; Build the complete visible BG2 window as an arbitrary DMA list at $1100.
;
; The logical window starts at the 8x8 tile containing the viewport's
; top-left pixel and is always 33 tiles wide by 29 tiles high. BG2 is a
; 64x32 tilemap based at VRAM word $6000.
;
; Each 33-tile row crosses exactly one discontinuity in the two horizontal
; 32x32 screen blocks. Emit two $18 entries per row, writing tile words
; directly into their final positions in $1100-$1963:
;
;   29 * (66 data bytes + 8 header bytes) + 2-byte terminator = 2148 bytes
;
; Direct-page scratch:
;   $00: logical X coordinate of the window's left edge (in units of 8x8 tiles from area left)
;   $02: logical Y coordinate of the row being emitted (in units of 8x8 tiles from area top)
;   $04: bulk rows remaining, or runtime entering-edge offset
;   $06: logical X coordinate of the tile being emitted
;   $08: tiles remaining in the current segment
;   $0A: address scratch, or previous finalized tile before comparison
;   $0C: segment scratch
;   $0E: column destination X, signed tile delta, or runtime rows remaining
;
; Y is the byte offset into the $1100 list.
;---------------------------------------------------------------------------------------------------

org !free_space_bank_b2_start

RebuildRainSpritePalettes:
assert RebuildRainSpritePalettes == !RebuildRainSpritePalettes
    PHP
    SEP #$20
    LDA.b #$FF
    STA.l !RainSpritePaletteState
    PLP

assert pc() == !UpdateRainSpritePalettes
org !UpdateRainSpritePalettes
; Entered by fallthrough from RebuildRainSpritePalettes.
UpdateRainSpritePalettes:
assert UpdateRainSpritePalettes == !UpdateRainSpritePalettes
    PHP
    REP #$30
    PHA
    PHX
    PHY

    LDY.w #$0000              ; Full-bright palettes.

    SEP #$20
    LDA.l !GeneratedBG1Enabled
    BEQ .mode_ready

    LDA.b $1B
    BNE .mode_ready

    REP #$20
    LDA.w $040A
    AND.w #$00FF
    TAX

    JSL !GetRainContext
    SEP #$20
    BEQ .mode_ready

    CMP.b #$03
    BCS .storm_tint
    CMP.b #$02
    BEQ .dark_rain
    LDY.w #$0001              ; Light rain on all four palettes.
    BRA .rain_mode_ready

.storm_tint
    TAY                        ; Storm tint 3 or 4 becomes mode 5 or 6.
    INY
    INY
    REP #$20
    JSL !SelectStormTint
    SEP #$20
    BNE .mode_ready
    LDY.w #$0000
    BRA .mode_ready

.dark_rain
    LDY.w #$0002              ; Dark rain on all four palettes.

.rain_mode_ready

    ; Only an active gameplay rain overlay can be in a lightning flash. During
    ; loads, $8C/$9A may still describe the preceding scene.
    LDA.b $10
    CMP.b #$09
    BNE .castle
    LDA.b $11
    BNE .castle
    LDA.b $8C
    CMP.b #$9F
    BNE .castle
    LDA.b $9A
    AND.b #$40
    BNE .castle

    LDY.w #$0000              ; Full-bright lightning frame.
    BRA .mode_ready

.castle
    CPX.w #$001B
    BNE .mode_ready
    INY
    INY                        ; Keep palette 1 colors 0-7 bright.

.mode_ready
    TYA
    CMP.l !RainSpritePaletteState
    BEQ .done
    STA.l !RainSpritePaletteState

    REP #$30
    TYA
    DEC A
    AND.w #$0001
    ASL A
    TAX
    LDA.l RainRepresentativeColors,X
    PHA

    LDX.w #$0100              ; OBJ palette 0 in the palette mirrors.

.next_color
    LDA.l $7EC300,X

    CPY.w #$0000
    BEQ .store
    CPY.w #$0003
    BCC .darken
    CPY.w #$0005
    BCS .darken
    CPX.w #$0120
    BCC .darken
    CPX.w #$0130
    BCC .store

.darken
    ; Average the color with the ground color, which is on the stack.
    EOR.b $01,S
    AND.w #$7BDE              ; Clear each component's low bit before halving.
    LSR A
    PHA
    LDA.l $7EC300,X
    AND.b $03,S
    CLC
    ADC.b $01,S
    STA.l $7EC500,X
    PLA
    BRA .advance

.store
    STA.l $7EC500,X

.advance
    INX
    INX
    CPX.w #$0180
    BNE .next_color

    PLA

    ; Hardware color math darkens OBJ palettes 4-7 in rain, but not in a storm tint.
    CPY.w #$0005
    BCC .presented
.next_tinted_color
    LDA.l $7EC300,X
    JSL !TintStormColor
    STA.l $7EC500,X
    INX
    INX
    CPX.w #$0200
    BNE .next_tinted_color

.presented
    SEP #$20
    INC.b $15                 ; Upload the changed displayed palette.

.done
    REP #$30
    PLY
    PLX
    PLA
    PLP
    RTL

RainRepresentativeColors:
    dw $14A5,$08C4            ; Light and dark rain

SetRainColorMath:
    STA.b $9A                 ; Run hi-jacked instruction

    ; Transition palette effects own $7EC500 until submodule 0 resumes.
    LDA.b $11
    BNE .palettes_done
    JSL !UpdateRainSpritePalettes

.palettes_done
    LDA.b $1A                 ; Run hi-jacked instruction
    JML return_rain_color_math

PresentOverworldPalettes:
    SEP #$20                  ; Run hi-jacked instruction
    JSL !RebuildRainSpritePalettes
    JML $82C51B

; During an edge crossing $040A already names the destination. Fade from
; the outgoing OBJ colors on screen, including their current rain treatment.
PresentFilterFadePalettes:
    REP #$20
    LDA.b $10
    CMP.w #$0D09
    BEQ .mosaic
    CMP.w #$0D0B
    BNE .copy

.mosaic
    JSR SetFilterSpritePaletteSource
    REP #$10
    LDX.w #$01DE              ; Keep Link's displayed colors, which do not fade.
    BRA .next_color

.copy
    REP #$10
    LDX.w #$01FE
.next_color
    LDA.l $7EC300,X
    STA.l $7EC500,X
    DEX
    DEX
    BPL .next_color

    SEP #$30
    LDA.b #$FF
    STA.l !RainSpritePaletteState
    INC.b $15

    INC.b $B0                 ; Run hi-jacked instruction
    JML return_present_filter_fade_palettes

FinishMosaicFadeOut:
    LDA.b $11
    CMP.b #$0D
    BNE .done
    JSR RestoreFilterSpritePalettes

.done
    ; Run hi-jacked instructions:
    STZ.b $B0
    LDA.b $8A

    RTL

PrepareMosaicFadeIn:
    LDA.b $11
    CMP.b #$1C                ; Special entry uses a separate recovery path.
    BEQ .done
    PHX
    REP #$20
    LDA.w #$0000              ; The additive filter starts at black.
    JSR PrepareSpritePaletteFadeIn
    SEP #$20
    PLX
.done
    RTL

FinishMosaicFadeIn:
    JSR RestoreFilterSpritePalettes

    ; Run hi-jacked instructions:
    LDA.w $0130
    STA.w $0133

    RTL

; A16/X8. Rebuild the displayed OBJ palettes, make them the filter's full-color
; endpoint, then start the filtered colors at the color in A. Clobbers X.
PrepareSpritePaletteFadeIn:
    PHA

    ; The rebuild below leaves palettes 4-7 alone unless the area has a storm tint.
    LDX.b #$7E
.next_color
    LDA.l $7EC480,X
    STA.l $7EC680,X
    DEX
    DEX
    BPL .next_color

    JSL !RebuildRainSpritePalettes
    JSR SetFilterSpritePaletteSource

    LDX.b #$DE
.next_start
    CPX.b #$B0                ; The filters skip palette 5's upper half.
    BCC .start
    CPX.b #$C0
    BCC .skip
.start
    LDA.b $01,S
    STA.l $7EC600,X
.skip
    DEX
    DEX
    CPX.b #$FE
    BNE .next_start

    PLA
    RTS

; A16/X8. The filters use the displayed OBJ palettes 0-6 as their full-color
; endpoint in both directions. Preserve the untinted colors for gameplay.
SetFilterSpritePaletteSource:
    PHX
    LDX.b #$DE
.next
    LDA.l $7EC400,X
    STA.l !FilterSpritePaletteBackup,X
    LDA.l $7EC600,X
    STA.l $7EC400,X
    DEX
    DEX
    CPX.b #$FE
    BNE .next
    PLX
    RTS

RestoreFilterSpritePalettes:
    PHX
    REP #$20
    LDX.b #$DE
.next
    LDA.l !FilterSpritePaletteBackup,X
    STA.l $7EC400,X
    DEX
    DEX
    CPX.b #$FE
    BNE .next
    SEP #$20
    PLX
    RTS

RunRainEffectsWhenSelected:
    LDA.l !GeneratedBG1Enabled
    BEQ .run

    ; Transition palette effects own $7EC500 until submodule 0 resumes. Keep
    ; the cached mode invalid so the first playable frame rebuilds it.
    LDA.b $11
    BEQ .update_palette
    LDA.b #$FF
    STA.l !RainSpritePaletteState
    BRA .check_overlay

.update_palette
    JSL !UpdateRainSpritePalettes

.check_overlay
    LDA.b $8C
    CMP.b #$9F
    BNE .done

    LDA.l !EventFlags
    AND.b #$80
    BEQ .animate

    STZ.b $8C
    STZ.b $1D
    LDA.b #$00
    STA.l !BackgroundSettings
    LDA.b #$20
    STA.b $9A
    RTL

.animate
    JML $82A3DA                ; Selected rain bypasses vanilla story predicates.

.run
    ; Run hi-jacked instructions:
    LDA.b $8A
    CMP.b #$70
    JML $82A3C8

.done
    RTL

SelectGeneratedBackground:
    LDA.l !GeneratedBG1Enabled
    AND.w #$00FF
    BEQ .vanilla

    LDA.b $10
    AND.w #$00FF
    ; Module $0E:$0A is the playable Flute destination restoration.
    CMP.w #$000E
    BNE .not_flute
    LDA.b $11
    AND.w #$00FF
    CMP.w #$000A
    BEQ .playable
    BRA .vanilla

.not_flute
    CMP.w #$001A
    BNE .not_credits
    LDA.b $11
    AND.w #$00FF
    CMP.w #$0020
    BCC .no_rain
    BRA .vanilla

.not_credits
    CMP.w #$0018
    BEQ .playable
    CMP.w #$0015
    BEQ .playable
    CMP.w #$0008
    BCC .vanilla
    CMP.w #$000C
    BCS .vanilla

.playable
    LDA.l $7EC213
    AND.w #$00FF
    TAX

    JSL !GetRainContext
    BEQ .no_rain
    CMP.w #$0003
    BCS .no_rain                ; A storm tint keeps the authored BG1.

    LDX.w #$009F
    BRA .selected

.no_rain
    LDX.w #$0000

.selected
    LDY.w #$0390
    JML $82AF2D

.vanilla
    ; Run hi-jacked instructions:
    LDY.w #$0390
    LDA.b $8A

    JML $82AE7C

RecordCameraDeltaY:
    ; Run hi-jacked instructions:
    LDA.b $04
    STA.w $069E

    SEP #$20
    STA.l !BackgroundDeltaY
    REP #$20
    RTL

RecordCameraDeltaX:
    ; Run hi-jacked instructions:
    LDA.b $04
    STA.w $069F

    SEP #$20
    STA.l !BackgroundDeltaX
    REP #$20
    RTL

RecordTransitionCameraDelta:
    ; Run hi-jacked instructions:
    LDA.w $BDF2,Y
    STA.w $069E,X

    STA.l !BackgroundDeltaY,X
    RTL

RecordSouthScrollAdjust:
    ; Run hi-jacked instructions:
    LDA.b $E8
    CLC
    ADC.w #$0002
    STA.b $E8

    SEP #$20
    LDA.l !BackgroundDeltaY
    CLC
    ADC.b #$02
    STA.l !BackgroundDeltaY
    REP #$20
    RTL

RecordNorthScrollAdjust:
    ; Run hi-jacked instructions:
    LDA.b $E8
    SEC
    SBC.w #$0002
    STA.b $E8

    SEP #$20
    LDA.l !BackgroundDeltaY
    SEC
    SBC.b #$02
    STA.l !BackgroundDeltaY
    REP #$20
    RTL

; Read the five-byte background tail from the selected generated area record,
; initialize fixed-point BG1 camera positions, and configure the PPU caches.
; Returns carry set when generated presentation replaces vanilla.
ConfigureGeneratedBackground:
    SEP #$30
    LDA.l !GeneratedBG1Enabled
    BNE .enabled
    JMP .vanilla

.enabled
    LDA.b $10
    ; Module $0E:$0A is the playable Flute destination restoration.
    CMP.b #$0E
    BNE .not_flute
    LDA.b $11
    CMP.b #$0A
    BEQ .playable
    JMP .presentation

.not_flute
    CMP.b #$1A
    BNE .not_credits
    LDA.b $11
    CMP.b #$20
    BCC .playable
    JMP .presentation

.not_credits
    CMP.b #$18
    BEQ .playable
    CMP.b #$15
    BEQ .playable
    CMP.b #$08
    BCS .at_least_overworld
    JMP .presentation

.at_least_overworld
    CMP.b #$0C
    BCC .playable
    JMP .presentation

.playable
    LDA.b $8C
    CMP.b #$9F
    BNE .resolve
    JMP .presentation

.resolve
    REP #$10
    LDA.l $7EC213
    JSR ResolveAreaRecordForBG1

    LDY.w #$0018
    LDX.w #$0000
.copy_settings
    LDA.b [$00],Y
    STA.l !BackgroundSettings,X
    INY
    INX
    CPX.w #$0005
    BNE .copy_settings

    REP #$20
    LDA.l $7EC213
    CMP.w #$0080
    BNE .initialize_camera

    LDA.b $A0
    CMP.w #$0181
    BNE .initialize_camera

    ; Area $80 shares one settings record with its fog variant. Keep Bridge
    ; Shadow in lockstep with BG2 and disable the fog drift.
    LDA.w #$0008
    STA.l !BackgroundSettings+1
    STA.l !BackgroundSettings+3

.initialize_camera
    REP #$30
    JSR BG1InitializeCamera
    SEP #$30

    LDA.l !BackgroundSettings
    BEQ .none
    CMP.b #$01
    BEQ .half_add

    ; Backdrop: BG2 is main, BG1 is sub, and only a black backdrop receives
    ; BG1 through color math where BG2 has a transparent pixel.
    REP #$20
    LDA.w #$0000
    STA.l $7EC300
    STA.l $7EC340
    STA.l $7EC500
    STA.l $7EC540
    SEP #$20
    INC.b $15

    LDA.b #$16
    LDX.b #$01
    LDY.b #$20
    BRA .store_layers

.half_add
    LDA.b #$16
    LDX.b #$01
    LDY.b #$72
    BRA .store_layers

.none
    LDA.b #$16
    LDX.b #$00
    LDY.b #$20

.store_layers
    STY.b $9A

    PHA
    LDA.l !Module15LayerEnable
    BMI .defer_active

    LDA.b $10
    CMP.b #$15
    PLA
    BEQ .defer_layers

    STA.b $1C
    STX.b $1D
    SEC
    RTS

.defer_active
    PLA

.defer_layers
    ORA.b #$80                 ; Retain the persistent Module $15 marker.
    STA.l !Module15LayerEnable
    TXA
    STA.l !Module15LayerEnable+1
    SEC
    RTS

.presentation
    LDA.b #$FF
    STA.l !BackgroundSettings
    REP #$20
    LDA.w #$0000
    STA.l !BG1VRAMOffsetX
    STA.l !BG1VRAMOffsetY
    SEP #$20
    STA.l !BG1TransitionMode

.vanilla
    CLC
    RTS

SetOverworldSubscreenLayers:
    JSR ConfigureGeneratedBackground
    BCS .generated

    LDA.l !Module15LayerEnable
    BMI .defer

    LDA.b $10
    CMP.b #$15
    BEQ .defer

    ; Run hi-jacked instructions:
    LDA.b #$16
    STA.b $1C
    LDA.b #$01
    STA.b $1D
    JML return_ReloadSubscreenOverlaySetLayers

.defer
    LDA.b #$96                 ; $16 plus the persistent Module $15 marker.
    STA.l !Module15LayerEnable
    LDA.b #$01
    STA.l !Module15LayerEnable+1
    JML return_ReloadSubscreenOverlaySetLayers

.generated
    JML $82AFAD

EnableMirrorWarpSubscreenUnlessModule15:
    ; Keep BG1 hidden until step 11, after its bulk tilemap render.
    STZ.b $1D
    LDA.b #$01                 ; Run hi-jacked instruction without storing it.
    RTL

SetMirrorWarpDestinationSubscreen:
    LDA.l !BackgroundSettings  ; Zero disables BG1; rain uses the $FF mode.
    BEQ .selected
    LDA.b #$01

.selected
    PHA
    LDA.b $10
    CMP.b #$15
    BNE .enable

    PLA
    STA.l !Module15LayerEnable+1
    RTL

.enable
    PLA
    STA.b $1D
    RTL

hook_CreditsAfterScrollUpdate:
    REP #$20

    LDA.b $E2
    JSL BG2StreamHorizontal
    LDA.b $E8
    JSL BG2StreamVertical
    LDA.b $E0
    JSL BG1StreamHorizontal
    LDA.b $E6
    JSL BG1StreamVertical

    SEP #$20
    RTL

BG2BulkRender:
    PHP                         ; Preserve the caller's register-width flags.

    REP #$30                    ; Use 16-bit A, X, and Y for offsets and words.

    PHA                         ; The load-state tail does not expect us to
    PHX                         ; change any registers, so save all three.
    PHY

    SEP #$20
    LDA.b #$61                  ; base=$6000, width=64, height=32
    STA.w $2108                 ; BG2SC
    REP #$20

    JSR BG2SelectRenderer

    LDA.b $10
    AND.w #$00FF
    CMP.w #$0019
    BNE .calculate_world_origin

    ; The Triforce room's flat special map starts at logical (0,0); its $88
    ; area ID is not an ordinary overworld screen-grid coordinate.
    STZ.b $00
    STZ.b $02
    BRA .render

.calculate_world_origin
    JSR BG2CalculateLogicalWindowOrigin
    ; $00 = logical X tile,  $02 = logical Y tile

.render
    JSR BGBulkRender

    PLY                         ; Restore registers in reverse push order.
    PLX
    PLA

    PLP                         ; Restore the caller's original widths.
    RTL

; Select the layer parameters consumed by the shared renderer.
BG2SelectRenderer:
    LDA.w #$0000
    STA.l !BGMap16SourceOffset  ; BG2 Map16 begins at $7E2000.
    STA.l !BGVRAMTileOffsetX
    STA.l !BGVRAMTileOffsetY

    LDA.w #$6000
    STA.l !BGVRAMBase           ; BG2 tilemap begins at VRAM word $6000.

    LDA.w #$007F
    STA.l !BGLogicalMask        ; BG2 logical coordinates are 0..127.
    RTS

; Build the visible BG1 overlay in the loading phase before BG2. The compact
; PPU layout was already selected at the common overworld BG1-load entry.
; Disabled overlays do not normally reach this routine, but checking $1D keeps
; the ownership boundary explicit. Rain ($8C=$9F) uses its separate static path.
BG1BulkRender:
    PHP                         ; Preserve the caller's register-width flags.

    REP #$30                    ; Save complete 16-bit register values.
    PHA
    PHX
    PHY

    SEP #$20                    ; Overlay controls are byte-wide.

    LDA.b $10
    CMP.b #$15
    BNE .read_layer_mirror

    LDA.l !Module15LayerEnable+1 ; Its live mirror stays hidden during loading.
    BRA .layer_ready

.read_layer_mirror
    LDA.b $1D                   ; Zero means BG1 is disabled for this area.

.layer_ready
    BEQ .skip

    LDA.b $8C                   ; Synthetic overlay ID selected by the loader.
    CMP.b #$9F                  ; Rain uses a dedicated static 64x32 tilemap.
    BEQ .skip

    REP #$20

    JSR BG1SelectRenderer
    JSR BG1CalculateLogicalWindowOrigin
    ; $00 = logical X tile,  $02 = logical Y tile

    JSR BGBulkRender

.skip
    REP #$20                    ; Pull the 16-bit values saved above.
    PLY
    PLX
    PLA

    PLP
    RTL

; Persistent destination overlays may have queued immediate $1000/$14 stripes
; while building the logical map. The complete BG2 render below includes those
; changes, so discard the redundant request and reset its append cursor exactly
; as NMI would after consuming request $14=$01.
RenderMirrorWarpBG2:
    LDA.b $10
    CMP.b #$15
    BNE .render

    ; BG2 is about to replace the old HUD page at $6000. Switch to the staged
    ; $3C00 BG3 page first while only its relocated HUD is enabled.
    PHP
    SEP #$20
    LDA.b #$69
    STA.w $2107                 ; BG1: $6800, 64x32.
    LDA.b #$61
    STA.w $2108                 ; BG2: $6000, 64x32.
    LDA.b #$3C
    STA.w $2109                 ; BG3: $3C00, 32x32.
    STZ.w $210B                 ; BG1/BG2 characters begin at $0000.
    PLP

.render
    STZ.b $14
    STZ.w $1000
    STZ.w $1001
    JML BG2BulkRender

; Make the mirror bulk renderer use the destination scroll which the common
; module tail will otherwise finalize only after this loading step returns.
; Include shake exactly as that tail does, render BG1 while its destination
; enable is still live, then hide BG1 until the final restore.
RenderMirrorWarpBG1AndHideBackgrounds:
    PHP
    REP #$30
    PHX
    PHY

    JSR BG1UseGeneratedCamera
    BCC .position_ready
    JSR BG1InitializeCamera

.position_ready

    LDA.b $E0
    CLC
    ADC.w $011A
    STA.w $0120

    LDA.b $E6
    CLC
    ADC.w $011C
    STA.w $0124

    PLY
    PLX
    PLP
    JSL BG1BulkRender

    STZ.b $1D                   ; Keep BG1 hidden until mirror step 11.
    LDA.b #$00
    RTL

; Initialize BG1 positions from the camera's local coordinate in signed
; eighth-pixel fixed point. Drift phase and VRAM tile offsets reset on full loads.
BG1InitializeCamera:
    LDA.w #$0000
    STA.l !BG1VRAMOffsetX
    STA.l !BG1VRAMOffsetY
    SEP #$20
    STA.l !BG1TransitionMode
    REP #$20

    LDA.l $7EC213
    AND.w #$00FF
    JSL !GetPhysicalAreaAnchor
    PHA
    AND.w #$0007
    XBA
    ASL A
    STA.b $0C

    LDA.b $E2
    SEC
    SBC.b $0C
    LDX.w #$0001
    JSR BG1MultiplyByFollow
    STA.l !BackgroundPositionX
    LSR A
    LSR A
    LSR A
    STA.b $E0
    STA.w $0120

    PLA
    AND.w #$0038
    ASL A
    ASL A
    ASL A
    ASL A
    ASL A
    ASL A
    STA.b $0C

    LDA.l $7EC213
    AND.w #$00FF
    CMP.w #$0080
    BNE .use_local_y

    LDA.b $A0
    CMP.w #$0181
    BNE .use_local_y

    LDA.b $E8
    ORA.w #$0100              ; Match vanilla's Bridge Shadow vertical offset.
    BRA .multiply_y

.use_local_y
    LDA.b $E8
    SEC
    SBC.b $0C

.multiply_y
    LDX.w #$0003
    JSR BG1MultiplyByFollow
    STA.l !BackgroundPositionY
    LSR A
    LSR A
    LSR A
    STA.b $E6
    STA.w $0124
    RTS

; A: signed pixel delta; X: follow setting offset. Returns eighth-pixel delta.
BG1MultiplyByFollow:
    STA.b $0A
    LDA.l !BackgroundSettings,X
    AND.w #$00FF
    TAY
    LDA.w #$0000

.next
    CPY.w #$0000
    BEQ .done
    CLC
    ADC.b $0A
    DEY
    BRA .next

.done
    RTS

; Sign-extend the byte in A for fixed-point camera arithmetic.
BG1SignExtendByte:
    AND.w #$00FF
    CMP.w #$0080
    BCC .done
    ORA.w #$FF00

.done
    RTS

; A: signed camera delta; X: follow setting offset (1 for X, 3 for Y).
; Returns the new integer logical BG1 scroll before screen shake and VRAM offset.
BG1AdvanceDataPosition:
    PHY
    PHA
    LDA.l !BG1TransitionMode
    AND.w #$0001
    BEQ .normal

    PLA
    ASL A
    ASL A
    ASL A                       ; 1:1 camera lockstep during scrolling transitions.
    INX                         ; Select the matching axis for position update.
    BRA .apply_delta

.normal
    PLA
    JSR BG1MultiplyByFollow
    STA.b $0E

    INX                         ; Select this axis's signed drift byte.
    LDA.l !BackgroundSettings,X
    JSR BG1SignExtendByte

    CLC
    ADC.b $0E

.apply_delta
    CPX.w #$0002
    BNE .vertical

    CLC
    ADC.l !BackgroundPositionX
    STA.l !BackgroundPositionX
    BRA .integer

.vertical
    CLC
    ADC.l !BackgroundPositionY
    STA.l !BackgroundPositionY

.integer
    LSR A
    LSR A
    LSR A
    PLY
    RTS

; Return carry set when gameplay should use generated camera behavior.
BG1UseGeneratedCamera:
    SEP #$20
    LDA.l !GeneratedBG1Enabled
    BEQ .vanilla
    LDA.l !BackgroundSettings
    CMP.b #$FF
    BEQ .vanilla
    LDA.b $8C
    CMP.b #$9F
    BEQ .vanilla

    REP #$20
    SEC
    RTS

.vanilla
    REP #$20
    CLC
    RTS

; Leave generated BG1 unchanged during non-Mode-7 outdoor interfaces (menus,
; dialogue, potions, save menu, and the initial fade into either world map).
FinalizeInterfaceBG1Scroll:
    SEP #$20
    LDA.b $1B
    BNE .vanilla_8bit

    LDA.b $10
    CMP.b #$0E
    BNE .check_generated

    LDA.b $11
    CMP.b #$07
    BEQ .world_map
    CMP.b #$0A
    BNE .check_generated

.world_map
    LDA.w $0200
    BNE .vanilla_8bit

.check_generated
    REP #$20
    JSR BG1UseGeneratedCamera
    BCS .done
    BRA .vanilla

.vanilla_8bit
    REP #$20

.vanilla
    ; Run hi-jacked instructions:
    LDA.b $E0
    CLC
    ADC.w $011A
    STA.w $0120

    LDA.b $E6
    CLC
    ADC.w $011C
    STA.w $0124

.done
    JML return_Module0EFinalizeBG1Scroll

; Select the BG1 overlay source and VRAM destination for the shared renderer.
BG1SelectRenderer:
    LDA.w #$2000
    STA.l !BGMap16SourceOffset  ; BG1 Map16 begins at $7E4000.

    LDA.w #$6800
    STA.l !BGVRAMBase           ; BG1 tilemap begins at VRAM word $6800.

    LDA.w #$003F
    STA.l !BGLogicalMask

    LDA.w #$0000
    STA.l !BGVRAMTileOffsetX
    STA.l !BGVRAMTileOffsetY

    JSR BG1UseGeneratedCamera
    BCC .done

    LDA.l !BG1VRAMOffsetX
    STA.l !BGVRAMTileOffsetX
    LDA.l !BG1VRAMOffsetY
    STA.l !BGVRAMTileOffsetY

    LDA.l !BG1TransitionMode
    AND.w #$0002
    BEQ .check_size
    LDA.w #$FFFF                ; Emit transparent $03BF tiles directly.
    STA.l !BGMap16SourceOffset

.check_size
    LDA.l $7EC213
    AND.w #$00FF
    TAX
    LDA.l !OverworldScreenSize,X
    AND.w #$00FF
    BNE .done

    LDA.w #$007F
    STA.l !BGLogicalMask        ; Large BG1 areas use coordinates 0..127.

.done
    RTS

; Convert finalized BG1 scrolls to the logical 8x8 tile at the viewport's
; top-left pixel, removing any physical VRAM tilemap offset.
BG1CalculateLogicalWindowOrigin:
    LDA.w $0120                 ; Final BG1 horizontal scroll in pixels.
    LSR A
    LSR A
    LSR A
    SEC
    SBC.l !BGVRAMTileOffsetX
    AND.l !BGLogicalMask
    STA.b $00

    LDA.w $0124                 ; Final BG1 vertical scroll in pixels.
    LSR A
    LSR A
    LSR A
    SEC
    SBC.l !BGVRAMTileOffsetY
    AND.l !BGLogicalMask
    STA.b $02
    RTS

; Build and request the complete 33x29 window for the selected layer.
BGBulkRender:
    LDA.w #$001D
    STA.b $04                   ; Initialize remaining rows to 29.

; Build and request a $1100/$18 list containing $04 rows beginning at $02.
; Entered by fallthrough from BGBulkRender.
BGBuildRowList:
    LDY.w #$0000

.next_row
    JSR BGEmitRow

    LDA.b $02
    INC A
    AND.l !BGLogicalMask
    STA.b $02

    DEC.b $04
    BNE .next_row

    ; Reserve NMI time for this tilemap transfer. The $18 handler clears both
    ; controls after consuming the complete list.
    LDA.w #$0001
    STA.w $0710

    JSR BGFinishList

    RTS

; Terminate and request a nonempty $1100 list assembled by the selected layer.
BGFinishList:
    LDA.w #$FFFF
    STA.w $1100,Y

    SEP #$20
    LDA.b #$01
    STA.b $18
    REP #$20
    RTS

;---------------------------------------------------------------------------------------------------
; Store finalized horizontal scroll and append an entering column.
;
; Input:
;   A: new BG2 horizontal scroll in pixels, including shake
;
; Output:
;   Y: byte offset after the optional column in the $1100 list
;
; The column uses the previous finalized vertical tile. If vertical movement
; exposed corner tiles, BG2StreamVertical appends their rows afterward and
; overwrites those intersections with the same final data.
;---------------------------------------------------------------------------------------------------

BG2StreamHorizontal:
    STA.b $E2                   ; Run hi-jacked instruction

    PHP                         ; The caller has 16-bit A but 8-bit X/Y.
    REP #$30

    PHA                         ; Preserve registers other than the Y result.
    PHX

    LDY.w #$0000                ; Start this frame's gameplay list at $1100.

    LDA.w $011E
    LSR A                       ; Convert the old scroll to its 8x8 tile column.
    LSR A
    LSR A
    STA.b $0A

    LDA.b $E2

    STA.w $011E                 ; Run hi-jacked instruction
    LSR A
    LSR A
    LSR A
    SEC
    SBC.b $0A                   ; Signed horizontal tile delta.
    STA.b $0E
    BEQ .done                   ; Most frames expose no horizontal edge.

    ; The bulk renderer may already own $1100 this frame.
    LDA.b $18
    AND.w #$00FF
    BNE .done

    LDA.b $0E
    CMP.w #$0001
    BEQ .edge_ready

    CMP.w #$FFFF
    BNE .done                   ; No boundary crossed, or this was a larger jump.

.edge_ready
    JSR BG2SelectRenderer
    JSR BG2CalculateLogicalWindowOrigin
    JSR BGStreamHorizontalEdge

.done
    PLX
    PLA

    PLP
    RTL

;---------------------------------------------------------------------------------------------------
; Store finalized vertical scroll and append entering rows.
;
; Input:
;   A: new BG2 vertical scroll in pixels, including shake
;   Y: byte offset after any column emitted by BG2StreamHorizontal
;
; BG1 follows this call, so BG1StreamVertical finishes the combined list.
;---------------------------------------------------------------------------------------------------

BG2StreamVertical:
    STA.b $E8                   ; Run hi-jacked instruction

    PHP                         ; The caller has 16-bit A but 8-bit X/Y.
    REP #$30                    ; Use 16-bit coordinates, offsets, and tiles.

    PHA                         ; Preserve registers other than the Y cursor.
    PHX

    LDA.w $0122                 ; Convert the previous finalized Y scroll to its
    LSR A                       ; world-space 8x8 tile row.
    LSR A
    LSR A
    STA.b $0A

    LDA.b $E8

    STA.w $0122                 ; Run hi-jacked instruction
    LSR A                       ; Convert the new scroll to its tile row.
    LSR A
    LSR A
    SEC
    SBC.b $0A                   ; Signed vertical tile delta.
    STA.b $0E
    BEQ .done                   ; Most frames expose no vertical edge.

    ; The bulk renderer may already have prepared $1100 earlier this frame.
    ; Keep its complete-window upload instead of replacing it with edges.
    LDA.b $18
    AND.w #$00FF
    BNE .done

    ; Keep only the vertical deltas supported by gameplay. A normal frame
    ; exposes one row; the final north-transition frame can expose two above.
    LDA.b $0E
    CMP.w #$0001
    BEQ .vertical_delta_ready

    CMP.w #$FFFF
    BEQ .vertical_delta_ready

    CMP.w #$FFFE
    BEQ .vertical_delta_ready

    BRA .done                   ; Ignore larger jumps; bulk loading owns those.

.vertical_delta_ready
    JSR BG2SelectRenderer
    JSR BG2CalculateLogicalWindowOrigin
    JSR BGStreamVerticalEdge

.done
    LDA.b $11
    AND.w #$00FF
    CMP.w #$0006                ; Ordinary scroll.
    BEQ .check_first_step
    CMP.w #$0014                ; Mosaic scroll.
    BNE .return
.check_first_step
    LDA.w $0126
    AND.w #$00FF
    CMP.w #$0001
    BNE .return
    LDA.b $10
    AND.w #$00FF
    CMP.w #$001A                ; Credits use the same streamer.
    BEQ .return

    LDA.w #$0000
    STA.l !TransitionCameraSnap

    ; The first 8-pixel step streams the outer edge of the 33x29 window.
    ; Refresh the adjacent strip if it also belongs to the destination.
    ; Negative shake moves the extra tile from right/bottom to left/top.
    JSR BG2SelectRenderer
    JSR BG2CalculateLogicalWindowOrigin
    LDA.w $0418
    AND.w #$00FF
    BEQ .north
    CMP.w #$0001
    BEQ .south
    CMP.w #$0002
    BEQ .west

.east
    LDA.w $011A
    BMI .return
    LDA.w #$001F
    BRA .column
.west
    LDA.w $011A
    BPL .return
    LDA.w #$0001
.column
    CLC
    ADC.b $00
    AND.w #$007F
    STA.b $06
    STA.b $0E
    JSR BGEmitColumn
    BRA .return

.south
    LDA.w $011C
    BMI .return
    LDA.w #$001B
    BRA .row
.north
    LDA.w $011C
    BPL .return
    LDA.w #$0001
.row
    CLC
    ADC.b $02
    AND.w #$007F
    STA.b $02
    JSR BGEmitRow

.return
    PLX
    PLA

    PLP                         ; Restore the caller's original register widths.
    RTL

;---------------------------------------------------------------------------------------------------
; Store finalized BG1 scrolls and append overlay edges to the gameplay list.
;
; BG1 uses its area-sized logical map directly, so these wrappers differ from
; BG2 only in the scroll addresses, enable checks, and renderer selection.
; Rain remains on its separate static path and never reaches the emitters.
;---------------------------------------------------------------------------------------------------

BG1StreamHorizontal:
    PHP                         ; The caller has 16-bit A but 8-bit X/Y.
    REP #$30

    PHA                         ; Preserve registers other than the Y cursor.
    PHX
    STA.b $0C

    JSR BG1UseGeneratedCamera
    BCC .scroll_ready

    LDA.l !BackgroundDeltaX
    JSR BG1SignExtendByte
    LDX.w #$0001
    JSR BG1AdvanceDataPosition
    CLC
    ADC.w $011A                ; Apply shake after unshaken camera movement.
    STA.b $0C
    LDA.l !BG1VRAMOffsetX
    ASL A
    ASL A
    ASL A
    CLC
    ADC.b $0C
    BRA .store_scroll

.scroll_ready
    LDA.b $0C

.store_scroll
    STA.b $E0                   ; Run hi-jacked instruction

    LDA.w $0120
    LSR A                       ; Convert the old scroll to its 8x8 tile column.
    LSR A
    LSR A
    STA.b $0A

    LDA.b $E0

    STA.w $0120                 ; Run hi-jacked instruction
    LSR A
    LSR A
    LSR A
    SEC
    SBC.b $0A                   ; Signed horizontal tile delta (mod 1024).
    AND.w #$03FF
    STA.b $0E
    BEQ .save_cursor            ; Most frames expose no horizontal edge.

    LDA.b $18                   ; A bulk renderer may already own $1100.
    AND.w #$00FF
    BNE .save_cursor

    JSR BG1CheckStreamingEnabled
    BEQ .save_cursor

    LDA.b $0E
    CMP.w #$0001
    BEQ .edge_ready

    CMP.w #$03FF
    BNE .save_cursor            ; Larger jumps are owned by bulk loading.
    LDA.w #$FFFF
    STA.b $0E

.edge_ready
    JSR BG1SelectRenderer
    JSR BG1CalculateLogicalWindowOrigin
    JSR BGStreamHorizontalEdge
    JSR BG1SeedEastTransitionEdge

.save_cursor
    ; A BG2 two-row update plus this column can pass offset $00FF. Preserve
    ; the complete cursor before returning to the caller's 8-bit index mode.
    STY.b $0C

    PLX
    PLA

    PLP
    RTL

BG1StreamVertical:
    PHP                         ; The caller has 16-bit A but 8-bit X/Y.
    REP #$30

    PHA
    PHX

    LDY.b $0C                   ; Restore the full cursor saved above.
    STA.b $08

    JSR BG1UseGeneratedCamera
    BCC .scroll_ready

    LDA.l !BackgroundDeltaY
    JSR BG1SignExtendByte
    LDX.w #$0003
    JSR BG1AdvanceDataPosition
    CLC
    ADC.w $011C                ; Apply shake after unshaken camera movement.
    STA.b $08
    LDA.l !BG1VRAMOffsetY
    ASL A
    ASL A
    ASL A
    CLC
    ADC.b $08
    BRA .store_scroll

.scroll_ready
    LDA.b $08

.store_scroll
    STA.b $E6                   ; Run hi-jacked instruction

    LDA.w $0124
    LSR A                       ; Convert the old scroll to its 8x8 tile row.
    LSR A
    LSR A
    STA.b $0A

    LDA.b $E6

    STA.w $0124                 ; Run hi-jacked instruction
    LSR A
    LSR A
    LSR A
    SEC
    SBC.b $0A                   ; Signed vertical tile delta (mod 1024).
    AND.w #$03FF
    STA.b $0E
    BEQ .check_transition_end   ; Finish any earlier edge work.

    LDA.b $18                   ; Keep an earlier bulk list intact.
    AND.w #$00FF
    BNE .done

    JSR BG1CheckStreamingEnabled
    BEQ .check_transition_end

    ; Normal gameplay exposes one row; North's final transition frame can expose two.
    LDA.b $0E
    CMP.w #$0001
    BEQ .edge_ready

    CMP.w #$03FF
    BEQ .neg_one

    CMP.w #$03FE
    BNE .check_transition_end
    LDA.w #$FFFE
    STA.b $0E
    BRA .edge_ready

.neg_one
    LDA.w #$FFFF
    STA.b $0E

.edge_ready
    JSR BG1SelectRenderer
    JSR BG1CalculateLogicalWindowOrigin
    LDA.b $02
    PHA
    JSR BGStreamVerticalEdge
    PLA
    STA.b $02
    JSR BG1SeedSouthTransitionEdge

.check_transition_end
    JSR BG1FinishScrollTransitionIfDone

.finish_list
    JSR AppendCutsceneRedraw

    CPY.w #$0000                ; No edge or cutscene transfers were queued.
    BEQ .done

    JSR BGFinishList            ; Request the combined BG2/BG1 edge list.

.done
    LDA.w #$0000
    STA.l !BackgroundDeltaY      ; Consume both generated camera deltas.

    PLX
    PLA

    PLP
    RTL

; Flush the generated hole redraw before the cutscene hands control to DrawLink.
; Frame-local renderer scratch $00-$0F is free; preserve registers and widths.
DrawGanonCutsceneRedraw:
    PHP
    REP #$30
    PHA
    PHX
    PHY

    LDY.w #$0000
    JSR AppendCutsceneRedraw
    CPY.w #$0000
    BEQ .done
    JSR BGFinishList

.done
    PLY
    PLX
    PLA
    PLP
    JML $8DA18E                 ; Run hi-jacked instruction

; Append visible cutscene and live-overlay cells after both layers' edge updates.
; The segment emitter preserves $00/$02/$04/$0C/$0E for the window and bounds.
AppendCutsceneRedraw:
    LDA.l !CutsceneRedrawPending
    BNE .draw
    RTS

.draw
    LDA.w #$0000
    STA.l !CutsceneRedrawPending
    JSR BG2SelectRenderer
    JSR BG2CalculateLogicalWindowOrigin
    LDA.b $02
    STA.b $04                  ; Finalized viewport Y, before selecting rows.
    LDA.l !CutsceneRedrawMinY
    STA.b $02
    LDA.l !CutsceneRedrawMaxY
    INC A
    INC A
    STA.b $0C                  ; Exclusive rectangle bottom.
    LDA.l !CutsceneRedrawMaxX
    INC A
    INC A
    STA.b $0E                  ; Exclusive rectangle right.

.next_row
    LDA.b $02
    SEC
    SBC.b $04
    AND.w #$007F
    CMP.w #$001D               ; Clip to the viewport, including logical wrap.
    BCS .finish_row
    LDA.l !CutsceneRedrawMinX
    STA.b $06

.next_column
    LDA.b $06
    CMP.b $0E
    BCS .finish_row
    SEC
    SBC.b $00
    AND.w #$007F
    CMP.w #$0021
    BCC .start_segment
    INC.b $06
    BRA .next_column

.start_segment
    STZ.b $08

.count_segment
    INC.b $08
    LDA.b $06
    CLC
    ADC.b $08
    CMP.b $0E
    BCS .emit_segment
    AND.w #$001F               ; Split at each physical screen-block boundary.
    BEQ .emit_segment
    LDA.b $06
    CLC
    ADC.b $08
    SEC
    SBC.b $00
    AND.w #$007F
    CMP.w #$0021
    BCC .count_segment

.emit_segment
    JSR BGEmitHorizontalSegment
    LDA.w #$0001
    STA.w $0710                ; Reserve this upload even when the script ended.
    LDA.b $06
    BNE .next_column           ; The emitter wraps X to zero after column 127.

.finish_row
    INC.b $02
    LDA.b $02
    CMP.b $0C
    BCC .next_row
    RTS

; Return Z clear when a streamed overlay is active. Disabled overlays and
; rain return Z set without changing the caller's accumulator width.
BG1CheckStreamingEnabled:
    SEP #$20

    LDA.b $1D
    BEQ .done

    LDA.b $8C
    CMP.b #$9F

.done
    REP #$20
    RTS

;---------------------------------------------------------------------------------------------------
; Append one entering edge for the selected layer.
;
; Inputs:
;   $00/$02: logical window origin
;   $0E: signed tile delta
;   Y: current $1100 list cursor
;---------------------------------------------------------------------------------------------------

BGStreamHorizontalEdge:
    LDA.b $0E
    INC A                       ; -1 becomes 0; +1 becomes 2.
    ASL A
    ASL A
    ASL A
    ASL A                       ; Select left+0 or left+32.
    STA.b $04

    LDA.b $00
    CLC
    ADC.b $04
    AND.l !BGLogicalMask
    STA.b $06                   ; Logical X of the entering column.
    CLC
    ADC.l !BGVRAMTileOffsetX
    STA.b $0E                   ; Physical destination X in the VRAM ring.

    JSR BGEmitColumn
    RTS

BGStreamVerticalEdge:
    LDA.b $0E
    BMI .moving_up

    ; Downward movement exposes row top+28.
    LDA.b $02
    CLC
    ADC.w #$001C
    AND.l !BGLogicalMask
    STA.b $02
    BRA .next_row

.moving_up
    EOR.w #$FFFF                ; Absolute value of -1 or -2.
    INC A
    STA.b $0E                   ; Start at top and emit one or two rows.

.next_row
    JSR BGEmitRow

    DEC.b $0E
    BEQ .done

    LDA.b $02                   ; The second exposed row follows the first.
    INC A
    AND.l !BGLogicalMask
    STA.b $02
    BRA .next_row

.done
    RTS

;---------------------------------------------------------------------------------------------------
; Convert the finalized BG2 scroll to the logical tile at the window's
; top-left corner.
;
; Output:
;   $00: logical X coordinate, 0..127
;   $02: logical Y coordinate, 0..127
;
; The flat-map loader places screen $8A at logical Map16 coordinate (0,0),
; regardless of that screen's world position. Subtract its world-space
; origin before dividing the scroll coordinates by eight. Large areas use a
; top-left screen ID and naturally continue into the other three quadrants.
;---------------------------------------------------------------------------------------------------

BG2CalculateLogicalWindowOrigin:
    LDA.b $8A                   ; Current top-left overworld screen ID.
    JSL !GetPhysicalAreaAnchor
    PHA
    AND.w #$0007                ; Screen-grid column, 0..7.
    XBA                         ; Multiply by $100.
    ASL A                       ; Multiply by $200 pixels per screen.
    STA.b $0A                   ; World-space X origin of loaded screen.

    LDA.w $011E                 ; Final BG2 horizontal scroll in pixels.
    SEC
    SBC.b $0A                   ; Make it relative to logical map column 0.
    LSR A                       ; Divide by 8 pixels per 8x8 tile.
    LSR A
    LSR A
    AND.w #$007F                ; Wrap within the 128-tile logical width.
    STA.b $00

    ; Each overworld screen-grid row is $200 pixels tall. Bits 3-5 of $8A
    ; select that row; world and special-area bits do not affect its origin.
    PLA                        ; Physical anchor resolved above.
    AND.w #$0038                ; Screen-grid row already multiplied by 8.
    ASL A                       ; Multiply by another $40:
    ASL A
    ASL A
    ASL A
    ASL A
    ASL A                       ; row * 8 * $40 = row * $200 pixels.
    STA.b $0A                   ; World-space Y origin of loaded screen.

    LDA.w $0122                 ; Final BG2 vertical scroll in pixels.
    SEC
    SBC.b $0A                   ; Make it relative to logical map row 0.
    LSR A                       ; Divide by 8 pixels per 8x8 tile.
    LSR A
    LSR A
    AND.w #$007F                ; Wrap within the 128-tile logical height.
    STA.b $02

    RTS

;---------------------------------------------------------------------------------------------------
; Append one 33-tile horizontal row.
;
; $00: first logical X coordinate
; $02: logical Y coordinate
; Y:   current $1100 list offset
;
; A 33-tile row always crosses exactly one boundary between the two physical
; 32x32 screen blocks, so this appends two horizontal entries.
;---------------------------------------------------------------------------------------------------

BGEmitRow:
    LDA.b $00                   ; Every row begins at the window's logical X.
    STA.b $06                   ; Initialize the tile X currently being emitted.
    LDA.w #$0021                ; Entire row is 33 tiles.
    STA.b $0C

.next_segment
    LDA.b $06
    CLC
    ADC.l !BGVRAMTileOffsetX
    AND.w #$001F
    STA.b $0A
    LDA.w #$0020
    SEC
    SBC.b $0A                   ; Tiles until the next 32-tile VRAM block.
    STA.b $08

    LDA.b $06
    AND.l !BGLogicalMask
    STA.b $0A
    LDA.l !BGLogicalMask
    SEC
    SBC.b $0A
    INC A                       ; Tiles until logical Map16 row wrap.
    CMP.b $08
    BCS .vram_bound_ready
    STA.b $08

.vram_bound_ready
    LDA.b $0C
    CMP.b $08
    BCS .emit
    STA.b $08                   ; Clamp to remaining tiles in row.

.emit
    LDA.b $0C
    SEC
    SBC.b $08
    STA.b $0C

    JSR BGEmitHorizontalSegment

    LDA.b $0C
    BNE .next_segment
    RTS

;---------------------------------------------------------------------------------------------------
; Emit one horizontal $18 entry.
;
; $06: first logical X coordinate
; $02: logical Y coordinate
; $08: number of tiles
; Y:   current $1100 list offset
;
; Advances $06 and Y past the emitted tiles.
;---------------------------------------------------------------------------------------------------

BGEmitHorizontalSegment:
    LDA.b $06
    CLC
    ADC.l !BGVRAMTileOffsetX
    TAX
    JSR BGCalculateVRAMAddress
    STA.w $1100,Y               ; Entry bytes 0-1: VRAM word destination.

    INY                         ; Advance to the VMAIN/length fields.
    INY

    ; Low byte: VMAIN $80, advancing one VRAM word after each tile.
    ; High byte: transfer length in bytes.
    LDA.b $08                   ; Segment length in tile words.
    ASL A                       ; Convert words to DMA bytes.
    XBA                         ; Put byte count in entry byte 3.
    ORA.w #$0080                ; Put VMAIN $80 in entry byte 2.
    STA.w $1100,Y

    INY                         ; Advance to this entry's tile payload.
    INY

    LDA.l !BGMap16SourceOffset
    BPL .from_map16

    LDA.b $08
    STA.b $0A                   ; Preserve the segment length for final X advance.
    LDA.w #$03BF                ; Transparent 8x8 tile word.
.transparent_loop
    STA.w $1100,Y
    INY
    INY
    DEC.b $08
    BNE .transparent_loop
    JMP .done

.from_map16
    ; Calculate the first Map16 byte offset once. Every pair advances to the
    ; next Map16 ID, avoiding a coordinate calculation per tile.
    LDA.b $02
    AND.w #$007E
    ASL A
    ASL A
    ASL A
    ASL A
    ASL A
    ASL A                       ; Map16 row * $80 bytes.
    STA.b $0A

    LDA.b $06
    AND.w #$007E                ; Map16 column * 2 bytes.
    CLC
    ADC.b $0A
    CLC
    ADC.l !BGMap16SourceOffset
    TAX                         ; X is the current Map16 map offset.

    LDA.b $08
    STA.b $0A                   ; Preserve the segment length for final X advance.

    LDA.b $02                   ; Select top or bottom tables once per segment.
    AND.w #$0001
    BNE .bottom

    ; If the segment starts on an odd X, emit that initial top-right tile
    ; alone so every complete pair that follows starts on a left quadrant.
    LDA.b $06
    AND.w #$0001
    BEQ .top_pairs

    LDA.l $7E2000,X
    ASL A
    PHX
    TAX

    LDA.l !Map16TopRight,X
    STA.w $1100,Y

    INY
    INY

    PLX
    INX
    INX                         ; Advance to the next Map16 ID.

    DEC.b $08
    BNE .top_pairs
    JMP .done

.top_pairs
    ; After an optional initial right tile, X is even. Save whether one
    ; trailing left tile remains, then count complete left/right pairs.
    LDA.b $08
    LSR A
    STA.b $08
    PHP

    LDA.b $08
    BEQ .top_pairs_done

.top_pair_loop
    LDA.l $7E2000,X
    ASL A
    PHX
    TAX

    LDA.l !Map16TopLeft,X
    STA.w $1100,Y

    INY
    INY

    LDA.l !Map16TopRight,X
    STA.w $1100,Y

    INY
    INY

    PLX
    INX
    INX

    DEC.b $08
    BNE .top_pair_loop

.top_pairs_done
    PLP
    BCC .done                   ; Even remainder has no trailing tile.

    LDA.l $7E2000,X
    ASL A
    TAX

    LDA.l !Map16TopLeft,X
    STA.w $1100,Y

    INY
    INY
    BRA .done

.bottom
    ; Bottom rows follow the same right-then-pairs pattern using the bottom
    ; definition tables.
    LDA.b $06
    AND.w #$0001
    BEQ .bottom_pairs

    LDA.l $7E2000,X
    ASL A
    PHX
    TAX

    LDA.l !Map16BottomRight,X
    STA.w $1100,Y

    INY
    INY

    PLX
    INX
    INX

    DEC.b $08
    BEQ .done

.bottom_pairs
    LDA.b $08
    LSR A
    STA.b $08
    PHP                         ; Carry records a trailing bottom-left tile.

    LDA.b $08
    BEQ .bottom_pairs_done

.bottom_pair_loop
    LDA.l $7E2000,X
    ASL A
    PHX
    TAX

    LDA.l !Map16BottomLeft,X
    STA.w $1100,Y

    INY
    INY

    LDA.l !Map16BottomRight,X
    STA.w $1100,Y

    INY
    INY

    PLX
    INX
    INX

    DEC.b $08
    BNE .bottom_pair_loop

.bottom_pairs_done
    PLP
    BCC .done

    LDA.l $7E2000,X
    ASL A
    TAX

    LDA.l !Map16BottomLeft,X
    STA.w $1100,Y

    INY
    INY

.done
    LDA.b $06                   ; Advance logical X by the original length.
    CLC
    ADC.b $0A
    AND.l !BGLogicalMask
    STA.b $06
    RTS

;---------------------------------------------------------------------------------------------------
; Append one 29-tile vertical column.
;
; $06: logical X coordinate
; $02: first logical Y coordinate
; Y:   current $1100 list offset
;
; VMAIN $81 advances by one physical 32-tile row. If the column crosses
; physical row 31, split it so the second entry wraps to row 0 in the same
; horizontal screen block. Restores $02 before returning.
;---------------------------------------------------------------------------------------------------

BGEmitColumn:
    LDA.b $02
    PHA                         ; Preserve the window's logical top row.

    LDA.w #$001D                ; Entire column is 29 tiles.
    STA.b $0C

.next_segment
    LDA.b $02
    CLC
    ADC.l !BGVRAMTileOffsetY
    AND.w #$001F
    STA.b $0A
    LDA.w #$0020
    SEC
    SBC.b $0A                   ; Tiles available through physical row 31.
    STA.b $08

    LDA.b $02
    AND.l !BGLogicalMask
    STA.b $0A
    LDA.l !BGLogicalMask
    SEC
    SBC.b $0A
    INC A                       ; Tiles available before logical Y wrap.
    CMP.b $08
    BCS .vram_bound_ready
    STA.b $08

.vram_bound_ready
    LDA.b $0C
    CMP.b $08
    BCS .emit
    STA.b $08                   ; Clamp to remaining tiles in column.

.emit
    LDA.b $0C
    SEC
    SBC.b $08
    STA.b $0C

    JSR BGEmitVerticalSegment

    LDA.b $0C
    BNE .next_segment

    PLA
    STA.b $02                   ; Restore the logical top for row emission.
    RTS

;---------------------------------------------------------------------------------------------------
; Emit one vertical $18 entry.
;
; $06: logical source X coordinate
; $0E: physical destination X coordinate
; $02: first logical Y coordinate
; $08: number of tiles
; Y:   current $1100 list offset
;
; Advances $02 and Y past the emitted tiles.
;---------------------------------------------------------------------------------------------------

BGEmitVerticalSegment:
    LDX.b $0E                   ; Column destination may differ from source X.
    JSR BGCalculateVRAMAddress
    STA.w $1100,Y               ; Entry bytes 0-1: VRAM word destination.

    INY
    INY

    ; VMAIN $81 advances 32 VRAM words after each complete tile word.
    LDA.b $08
    ASL A                       ; Convert tile words to DMA bytes.
    XBA                         ; Put byte count in entry byte 3.
    ORA.w #$0081                ; Put VMAIN $81 in entry byte 2.
    STA.w $1100,Y

    INY
    INY                         ; Advance to this entry's tile payload.

    LDA.l !BGMap16SourceOffset
    BPL .from_map16

    LDA.b $08
    STA.b $0A                   ; Preserve the segment length for final Y advance.
    LDA.w #$03BF                ; Transparent 8x8 tile word.
.transparent_loop
    STA.w $1100,Y
    INY
    INY
    DEC.b $08
    BNE .transparent_loop
    JMP .done

.from_map16
    ; Calculate the first Map16 byte offset once. Every pair advances one
    ; Map16 row, avoiding a coordinate calculation and ID load per tile.
    LDA.b $02
    AND.w #$007E
    ASL A
    ASL A
    ASL A
    ASL A
    ASL A
    ASL A                       ; Map16 row * $80 bytes.
    STA.b $0A

    LDA.b $06
    AND.w #$007E                ; Map16 column * 2 bytes.
    CLC
    ADC.b $0A
    CLC
    ADC.l !BGMap16SourceOffset
    TAX                         ; X is the current Map16 map offset.

    LDA.b $08
    STA.b $0A                   ; Preserve the segment length for final Y advance.

    LDA.b $06                   ; Select left or right tables once per segment.
    AND.w #$0001
    BNE .right

    ; If the segment starts on an odd Y, emit that initial bottom-left tile
    ; alone so every complete pair that follows starts on a top quadrant.
    LDA.b $02
    AND.w #$0001
    BEQ .left_pairs

    LDA.l $7E2000,X
    ASL A
    PHX
    TAX

    LDA.l !Map16BottomLeft,X
    STA.w $1100,Y

    INY
    INY

    PLX
    TXA
    CLC
    ADC.w #$0080
    TAX                         ; Advance to the next Map16 row.

    DEC.b $08
    BNE .left_pairs
    JMP .done

.left_pairs
    ; Save whether one trailing top tile remains, then count complete
    ; top/bottom pairs.
    LDA.b $08
    LSR A
    STA.b $08
    PHP

    LDA.b $08
    BEQ .left_pairs_done

.left_pair_loop
    LDA.l $7E2000,X
    ASL A
    PHX
    TAX

    LDA.l !Map16TopLeft,X
    STA.w $1100,Y

    INY
    INY

    LDA.l !Map16BottomLeft,X
    STA.w $1100,Y

    INY
    INY

    PLX
    TXA
    CLC
    ADC.w #$0080
    TAX

    DEC.b $08
    BNE .left_pair_loop

.left_pairs_done
    PLP
    BCC .done

    LDA.l $7E2000,X
    ASL A
    TAX

    LDA.l !Map16TopLeft,X
    STA.w $1100,Y

    INY
    INY
    BRA .done

.right
    ; Right columns follow the same bottom-then-pairs pattern using the right
    ; definition tables.
    LDA.b $02
    AND.w #$0001
    BEQ .right_pairs

    LDA.l $7E2000,X
    ASL A
    PHX
    TAX

    LDA.l !Map16BottomRight,X
    STA.w $1100,Y

    INY
    INY

    PLX
    TXA
    CLC
    ADC.w #$0080
    TAX

    DEC.b $08
    BEQ .done

.right_pairs
    LDA.b $08
    LSR A
    STA.b $08
    PHP                         ; Carry records a trailing top-right tile.

    LDA.b $08
    BEQ .right_pairs_done

.right_pair_loop
    LDA.l $7E2000,X
    ASL A
    PHX
    TAX

    LDA.l !Map16TopRight,X
    STA.w $1100,Y

    INY
    INY

    LDA.l !Map16BottomRight,X
    STA.w $1100,Y

    INY
    INY

    PLX
    TXA
    CLC
    ADC.w #$0080
    TAX

    DEC.b $08
    BNE .right_pair_loop

.right_pairs_done
    PLP
    BCC .done

    LDA.l $7E2000,X
    ASL A
    TAX

    LDA.l !Map16TopRight,X
    STA.w $1100,Y

    INY
    INY

.done
    LDA.b $02                   ; Advance logical Y by the original length.
    CLC
    ADC.b $0A
    AND.l !BGLogicalMask
    STA.b $02
    RTS

;---------------------------------------------------------------------------------------------------
; Convert logical (X, $02) to a VRAM word in the selected 64x32 tilemap.
;
; The physical layout is two horizontal 32x32 screen blocks. The configured
; base selects BG2 at $0000 or, later, BG1 at $1000. Returns the address in A
; and clobbers $0A.
;---------------------------------------------------------------------------------------------------

BGCalculateVRAMAddress:
    LDA.b $02                   ; Logical Y is already wrapped for this layer.
    CLC
    ADC.l !BGVRAMTileOffsetY
    AND.w #$001F                ; Physical tilemap row wraps every 32 rows.
    ASL A                       ; Multiply the physical row by 32 words.
    ASL A
    ASL A
    ASL A
    ASL A
    STA.b $0A                   ; Row offset within one 32x32 screen block.

    TXA
    AND.w #$001F                ; Column within its 32-tile screen block.
    CLC
    ADC.b $0A
    STA.b $0A

    TXA
    AND.w #$0020                ; Logical X bit 5 selects left or right block.
    BEQ .done

    LDA.b $0A
    CLC
    ADC.w #$0400                ; Skip one 32x32 block (1024 VRAM words).
    STA.b $0A

.done
    LDA.b $0A
    CLC
    ADC.l !BGVRAMBase
    RTS

;---------------------------------------------------------------------------------------------------
; Prepare the source-world margins before MirrorWarp_Initialize changes $8A.
;---------------------------------------------------------------------------------------------------

hook_MirrorWarpBeforeWorldChange:
    STZ.w $420C                 ; HDMAEN: stop hardware before rewriting its table.
    JSL $80FDEE                 ; Run hi-jacked instruction
    JSR BGMirrorBuildMargins
    STZ.b $9B                   ; Do not combine the margin DMA with HDMA startup.
    RTL

hook_MirrorWarpWavingFrameAfterAnimation:
    ; Choose the next NMI's HDMA state before running an animation step.
    ; Several loading steps take most of a frame; setting $9B afterward lets
    ; NMI observe the temporary enabled value in the middle of that work.
    LDA.w $0200
    CMP.b #$0E
    BCS .enable_hdma

    ; Keep the wave active until filter mode 2 reaches zero. Once the palette
    ; is white, hold both hardware and software HDMA at vanilla's flat table
    ; until every loading step is complete.
    LDA.l $7EC009
    BNE .enable_hdma

    STZ.w $420C
    STZ.b $9B
    BRA .hdma_ready

.enable_hdma
    LDA.b #$C0
    STA.b $9B                   ; Default: enable mirror channels after NMI.

    LDA.w $0200
    CMP.b #$0E
    BCC .hdma_ready

    ; Consume the Module $15 marker once propagation resumes on screen.
    LDA.b $10
    CMP.b #$15
    BNE .restore_fixed_color

    LDA.l !Module15LayerEnable
    BPL .restore_fixed_color
    AND.b #$7F
    STA.l !Module15LayerEnable ; Consume the persistent Module $15 marker.

.restore_fixed_color
    ; Destination loading is complete. Restore its cached fixed color before
    ; the palette starts fading back from white.
    JSR RestoreMirrorFixedColor

.hdma_ready
    ; Step 1 starts replacing BG character graphics. Finish fading to white
    ; before it, then hold white through step 13 so every loading transfer and
    ; its HDMA-disabled frame remain hidden.
    LDA.w $0200
    BEQ .run_animation          ; Step 0 is only the normal startup delay.

    CMP.b #$0E
    BCS .run_animation          ; Loading is done; allow the fade to resume.

    LDA.l $7EC009
    BNE .advance_filter         ; Mode 2 has not reached full white yet.

    ; The palette is paused, so its alternating frame would otherwise do no
    ; work. Advance one loading step on every white frame.
    JSL $80D8A4                 ; AnimateMirrorWarp, without changing palette.

    LDA.b #$01
    STA.w $06BB                 ; Resume with a palette step after loading.
    LDA.w $0200
    CMP.b #$0E
    BCS .animation_done         ; Build the first wave on the last white frame.

.keep_filter_white
    REP #$20
    LDA.w #$001F                ; Hold at the completed full-white step.
    STA.l $7EC007
    SEP #$20

    JSR .prepare_nmi
    RTL                          ; Freeze vanilla's wave oscillator and table.

.advance_filter
    DEC.w $06BB                 ; Preserve vanilla's one-filter-step cadence.
    BNE .animation_done

    LDA.b #$02
    STA.w $06BB
    JSL $80EEEC                 ; PaletteFilter_BlindingWhite
    INC.b $15                   ; Its terminal $1F branch omits this request.
    LDA.l $7EC009
    BEQ .keep_filter_white      ; Do not advance the freshly flattened table.
    BRA .animation_done

.run_animation
    JSL $80EEE2                 ; Run hi-jacked instruction

    ; Freeze the wave on every full-white loading frame, including step 0's
    ; delay and the frame on which it installs the destination scroll.
    LDA.l $7EC009
    BNE .animation_done
    LDA.w $0200
    CMP.b #$0E
    BCS .animation_done
    BRA .keep_filter_white

.animation_done
    JSR .prepare_nmi
    JML $80FE68

.prepare_nmi
    LDA.l $7EC009
    BNE .fixed_color_ready

    LDA.w $0200
    BEQ .fixed_color_ready
    CMP.b #$0E
    BCS .fixed_color_ready

    ; The palette filter does not touch fixed color. Make its three PPU mirror
    ; components white too, so transparent BG pixels cannot expose area color.
    LDA.b #$3F
    STA.b $9C                   ; Red component $1F, plus the red-select bit.
    LDA.b #$5F
    STA.b $9D                   ; Green component $1F, plus green-select.
    LDA.b #$9F
    STA.b $9E                   ; Blue component $1F, plus blue-select.

    ; Preserve the terminal fade step's CGRAM request when it is the only NMI
    ; work. Once CGRAM is white, omit later copies only on heavy loading NMIs.
    LDA.b $17
    ORA.b $18
    BEQ .keep_hdma
    STZ.b $15
    BRA .disable_hdma

.fixed_color_ready
    LDA.b $17                   ; Specialized NMI transfer queued?
    ORA.b $18                   ; Arbitrary DMA list queued?
    BEQ .keep_hdma

.disable_hdma
    LDA.b #$01
    STA.w !NMISkipOAM          ; This mirror transfer may also omit OAM once.
    STZ.w $420C                 ; Stop the active channels before table writes.
    STZ.b $9B                   ; Keep them off through the upcoming NMI.

.keep_hdma
    RTS

; Preserve the fixed color selected from destination-area data before the
; remainder of MirrorWarp_LoadSpritesAndColors can overrun into another NMI.
; The displaced compare resumes the vanilla Castle/Pyramid layer setup.
CaptureMirrorWarpFixedColor:
    JSR SaveMirrorFixedColor

    LDA.b $10
    CMP.b #$15
    BNE .resume

    LDA.b #$3F
    STA.b $9C
    STA.w $2132
    LDA.b #$5F
    STA.b $9D
    STA.w $2132
    LDA.b #$9F
    STA.b $9E
    STA.w $2132

.resume
    ; The destination's OBJ palettes are loaded and the screen is white.
    REP #$30
    LDA.b $8A
    AND.w #$00FF
    TAX
    JSL !SelectStormTint
    SEP #$10
    BEQ .untinted
    LDA.w #$7FFF
    JSR PrepareSpritePaletteFadeIn
.untinted
    SEP #$20

    ; Run hi-jacked instructions:
    LDA.b $8A
    CMP.b #$1B

    JML $82B2EF

; Cache the destination area's three $2132 bytes as one BGR555 word. Repacking
; them lets the persistent mirror state fit in the two free bytes at $7EC90E.
SaveMirrorFixedColor:
    PHP
    REP #$20
    LDA.b $9C                   ; Load red in the low byte, green in the high.
    PHA
    AND.w #$001F                ; Packed bits 0-4: red.
    STA.l !MirrorFixedColor
    PLA
    AND.w #$1F00
    LSR A
    LSR A
    LSR A
    ORA.l !MirrorFixedColor     ; Packed bits 5-9: green.
    STA.l !MirrorFixedColor

    SEP #$20
    LDA.b $9E                   ; Strip the blue-select bit from the third byte.
    AND.b #$1F
    REP #$20
    AND.w #$00FF
    XBA
    ASL A
    ASL A
    ORA.l !MirrorFixedColor     ; Packed bits 10-14: blue.
    STA.l !MirrorFixedColor
    PLP
    RTS

; Restore the destination fixed color after the white loading cover. Recreate
; the component-select bits required by one-byte writes to PPU register $2132.
RestoreMirrorFixedColor:
    PHP
    REP #$20
    LDA.l !MirrorFixedColor
    JSR WriteFixedColorFromBGR555
    PLP
    RTS

; Write a 16-bit BGR555 color in A to PPU fixed-color mirrors $9C-$9E.
; Entry/exit: REP #$20; clobbers A.
WriteFixedColorFromBGR555:
    PHA
    AND.w #$001F                ; Unpack red from bits 0-4.
    ORA.w #$0020                ; Select red for the eventual $2132 write.
    SEP #$20
    STA.b $9C

    REP #$20
    PLA
    PHA
    LSR A
    LSR A
    LSR A
    LSR A
    LSR A
    AND.w #$001F                ; Unpack green from bits 5-9.
    ORA.w #$0040                ; Select green for the eventual $2132 write.
    SEP #$20
    STA.b $9D

    REP #$20
    PLA
    XBA
    LSR A
    LSR A
    AND.w #$001F                ; Unpack blue from bits 10-14.
    ORA.w #$0080                ; Select blue for the eventual $2132 write.
    SEP #$20
    STA.b $9E
    REP #$20
    RTS

; Step 10 retains its animated-tile work, then repairs both layers' margins.
hook_MirrorWarpMarginPhase:
    JSL $80D915                 ; Run hi-jacked instruction
    JSR BGMirrorBuildMargins
    RTL

;---------------------------------------------------------------------------------------------------
; Build one mirror-margin $1100/$18 list.
;
; The HDMA oscillator reaches -9..+9 pixels. Across every possible subpixel
; camera position, the normal left..left+32 window therefore needs columns
; left-2, left-1, and left+33. BG2 clamps source data at world edges and also
; repairs an out-of-bounds left+32 column. BG1 wraps at its logical map size.
;---------------------------------------------------------------------------------------------------

BGMirrorBuildMargins:
    PHP
    REP #$30

    PHX
    PHY

    JSR BG2SelectRenderer
    JSR BG2CalculateLogicalWindowOrigin

    LDY.w #$0000

    ; VRAM is a ring, so the two destinations wrap at X=0. Logical map data
    ; does not wrap there: repeat source column 0 outside the world edge.
    LDA.b $00
    SEC
    SBC.w #$0002
    AND.w #$007F
    STA.b $0E

    LDA.b $00
    CMP.w #$0002
    BCS .left_two_inside
    LDA.w #$0000
    BRA .left_two_ready

.left_two_inside
    SEC
    SBC.w #$0002

.left_two_ready
    STA.b $06
    JSR BGEmitColumn

    LDA.b $00
    DEC A
    AND.w #$007F
    STA.b $0E

    LDA.b $00
    BEQ .left_one_ready
    DEC A

.left_one_ready
    STA.b $06
    JSR BGEmitColumn

    ; Clamp right-side sources to the last logical column: 63 for a small
    ; area, 127 for a large area.
    LDA.w $0712
    AND.w #$00FF
    BEQ .small_area
    LDA.w #$007F
    BRA .have_right_edge

.small_area
    LDA.w #$003F

.have_right_edge
    STA.b $04

    ; The normal 33-tile window already wrote left+32. At the far-right area
    ; boundary that destination wrapped around the VRAM ring, but its source
    ; was outside the loaded Map16 map. Replace it with the edge column.
    LDA.b $00
    CLC
    ADC.w #$0020
    CMP.b $04
    BCC .right_margin
    BEQ .right_margin

    AND.w #$007F
    STA.b $0E

    LDA.b $04
    STA.b $06
    JSR BGEmitColumn

.right_margin
    ; left+33 is the additional column exposed by the mirror wave.
    LDA.b $00
    CLC
    ADC.w #$0021
    AND.w #$007F
    STA.b $0E

    LDA.b $00
    CLC
    ADC.w #$0021
    CMP.b $04
    BCC .right_ready
    BEQ .right_ready
    LDA.b $04

.right_ready
    STA.b $06
    JSR BGEmitColumn
    JMP BG1BuildMirrorMargins

BG1EmitMirrorColumn:
    STA.b $06
    CLC
    ADC.l !BGVRAMTileOffsetX
    STA.b $0E
    JSR BGEmitColumn
    RTS

BG1BuildMirrorMargins:
    ; Destination BG1 stays hidden during loading, but still needs its margins.
    LDA.l !BackgroundSettings
    AND.w #$00FF
    BEQ .finish
    LDA.b $8C
    AND.w #$00FF
    CMP.w #$009F                ; Rain uses its complete static tilemap.
    BEQ .finish

    JSR BG1SelectRenderer
    JSR BG1CalculateLogicalWindowOrigin

    ; Source coordinates wrap at the selected logical map size; the renderer
    ; maps their destinations into the physical tilemap ring.
    LDA.b $00
    DEC A
    DEC A
    AND.l !BGLogicalMask
    JSR BG1EmitMirrorColumn

    LDA.b $00
    DEC A
    AND.l !BGLogicalMask
    JSR BG1EmitMirrorColumn

    LDA.b $00
    CLC
    ADC.w #$0021
    AND.l !BGLogicalMask
    JSR BG1EmitMirrorColumn

.finish
    JSR BGFinishList

    PLY
    PLX

    PLP
    RTS


assert pc() <= !GetRainContext
org !GetRainContext
GetRainContext:
assert GetRainContext == !GetRainContext
    LDA.l !EventFlags
    AND.w #$0080
    BNE .dry
    LDA.l !RainContexts,X
    AND.w #$00FF
    BEQ .done
    CMP.w #$0003
    BCS .done
    ADC.l !RainSuspended        ; Carry is clear.
.done
    CMP.w #$0000                ; Set Z from the result.
    RTL
.dry
    LDA.w #$0000
    RTL

assert pc() <= !EndRain
org !EndRain
EndRain:
assert EndRain == !EndRain
    PHP
    SEP #$20
    PHA
    LDA.l !EventFlags
    ORA.b #$80
    STA.l !EventFlags
    ; Open the Hyrule Castle gate (overworld event bit of area $1B).
    LDA.l $7EF29B
    ORA.b #$20
    STA.l $7EF29B
    PLA
    PLP
    RTL

EndRainAfterBossDefeat:
    JSL EndRain

    ; Run hi-jacked instructions:
    LDY.w $0E20,X
    CPY.b #$D6

    RTL

EndRainAndSpawnHeartContainer:
    JSL EndRain
    JML $9DF65D                 ; Run hi-jacked instruction (SpawnSpriteDynamically)

EndRainAndKillFellowSprites:
    JSL EndRain
    JML $89EF56                 ; Run hi-jacked instruction (KillFellowSprites)

EndRainBeforeFluteKidFade:
    JSL EndRain

    ; Retire rain before its per-frame cleanup can overwrite the fade setup.
    LDA.b $8C
    CMP.b #$9F
    BNE .set_layers
    STZ.b $8C

.set_layers
    ; Run hi-jacked instructions:
    LDA.b #$02
    STA.b $1D

    RTL

StepFluteKidFade:
    JSL $80EC3D                 ; Run hi-jacked instruction (PaletteFilter_Sprite5Left)

    LDA.l $7EC007
    CMP.b #$10                  ; Halfway through the palette fade.
    BNE .done
    LDA.w $0130
    CMP.b #$03
    BNE .done
    LDA.b #$F1                  ; Fade out the Rain track.
    STA.w $012C

.done
    RTL

RestoreFluteKidFade:
    LDA.w $0130
    CMP.b #$F1                  ; NMI records the fade-out command as the current song.
    BNE .revert
    LDA.b #$02
    STA.w $012C

.revert
    JML $82FD68                 ; Run hi-jacked instruction (RevertTranslucencySwap)

assert pc() <= !PreloadAlignedTransitionEdge
org !PreloadAlignedTransitionEdge
PreloadAlignedTransitionEdge:
assert PreloadAlignedTransitionEdge == !PreloadAlignedTransitionEdge
    PHP
    REP #$30
    PHX
    PHY
    LDA.w $011E
    PHA
    LDA.w $0122
    PHA

    ; The bounded alignment fits the tilemap's offscreen rows/columns.
    LDY.w #$0000
    CPX.w #$0006
    BEQ .vertical
    LDA.w $011E
    LSR A
    LSR A
    LSR A
    STA.b $04
    LDA.w $011E
    CLC
    ADC.l !TransitionCameraSnap
    STA.w $011E
    LSR A
    LSR A
    LSR A
    SEC
    SBC.b $04
    PHA
    JSR BG2SelectRenderer
    JSR BG2CalculateLogicalWindowOrigin
    PLA
    BEQ .finish
    BMI .left
    STA.b $04
    LDA.b $00
    CLC
    ADC.w #$0021
    SEC
    SBC.b $04
    AND.w #$007F
    BRA .first_column
.left
    EOR.w #$FFFF
    INC A
    STA.b $04
    LDA.b $00
.first_column
    STA.b $06
.next_column
    LDA.b $06
    STA.b $0E
    JSR BGEmitColumn
    LDA.b $06
    INC A
    AND.w #$007F
    STA.b $06
    DEC.b $04
    BNE .next_column
    BRA .finish

.vertical
    LDA.w $0122
    LSR A
    LSR A
    LSR A
    STA.b $04
    LDA.w $0122
    CLC
    ADC.l !TransitionCameraSnap
    STA.w $0122
    LSR A
    LSR A
    LSR A
    SEC
    SBC.b $04
    PHA
    JSR BG2SelectRenderer
    JSR BG2CalculateLogicalWindowOrigin
    PLA
    BEQ .finish
    BMI .up
    STA.b $04
    LDA.b $02
    CLC
    ADC.w #$001D
    SEC
    SBC.b $04
    AND.w #$007F
    STA.b $02
    BRA .next_row
.up
    EOR.w #$FFFF
    INC A
    STA.b $04
.next_row
    JSR BGEmitRow
    INC.b $02
    LDA.b $02
    AND.w #$007F
    STA.b $02
    DEC.b $04
    BNE .next_row

.finish
    CPY.w #$0000
    BEQ .restore
    JSR BGFinishList

.restore
    PLA
    STA.w $0122
    PLA
    STA.w $011E
    PLY
    PLX
    PLP
    RTL

;---------------------------------------------------------------------------------------------------
; Scrolling BG1 transition coordination.
;---------------------------------------------------------------------------------------------------

assert pc() <= !GetAreaBackgroundLayering
org !GetAreaBackgroundLayering
GetAreaBackgroundLayering:
assert GetAreaBackgroundLayering == !GetAreaBackgroundLayering
    PHX
    PHY
    PHA
    LDA.b $00
    PHA
    LDA.b $02
    PHA
    LDA.b $04
    PHA
    LDA.b $06
    PHA

    LDA.b $09,S                 ; Area ID above saved $06,$04,$02,$00.
    SEP #$20
    JSR ResolveAreaRecordForBG1
    LDY.w #$0018
    LDA.b [$00],Y
    REP #$20
    AND.w #$00FF
    STA.b $09,S                 ; Replace saved A with layering mode.

    PLA
    STA.b $06
    PLA
    STA.b $04
    PLA
    STA.b $02
    PLA
    STA.b $00
    PLA
    PLY
    PLX
    RTL

assert pc() <= !PreparePendingBG1Clear
org !PreparePendingBG1Clear
PreparePendingBG1Clear:
assert PreparePendingBG1Clear == !PreparePendingBG1Clear
    LDA.l !BG1TransitionMode
    AND.w #$0008
    BNE .clear
    CLC
    RTL

.clear
    PHX
    PHY
    JSR CopyDestinationBackgroundSettings

    ; Compute the snapped starting camera coordinates matching next frame.
    LDA.b $E2
    STA.b $04
    LDA.b $E8
    STA.b $06
    LDA.w $0418
    AND.w #$00FF
    CMP.w #$0002
    BCS .snap_y
    LDA.b $04
    CLC
    ADC.l !TransitionCameraSnap
    STA.b $04
    BRA .compute_origin

.snap_y
    LDA.b $06
    CLC
    ADC.l !TransitionCameraSnap
    STA.b $06

.compute_origin
    JSR ComputeDestBG1FinalPosition
    LDA.b $00
    LSR A
    LSR A
    LSR A
    SEC
    SBC.b $08                   ; hw_start_x = dest_final_x_px - scroll_delta_x
    LSR A
    LSR A
    LSR A
    AND.w #$003F
    STA.b $00

    LDA.b $02
    LSR A
    LSR A
    LSR A
    SEC
    SBC.b $0C                   ; hw_start_y = dest_final_y_px - scroll_delta_y
    LSR A
    LSR A
    LSR A
    AND.w #$003F
    STA.b $02

    ; Clear the visible 33x29 BG1 window to transparent tile $03BF while hidden.
    LDA.w #$FFFF
    STA.l !BGMap16SourceOffset
    LDA.w #$6800
    STA.l !BGVRAMBase
    LDA.w #$003F
    STA.l !BGLogicalMask
    LDA.w #$0000
    STA.l !BGVRAMTileOffsetX
    STA.l !BGVRAMTileOffsetY

    JSR BGBulkRender

    SEP #$20
    LDA.b #$01
    STA.w !NMISkipOAM           ; Keep active-display bulk upload within VBlank.
    LDA.b #$24                  ; Activate at scroll start; source was none.
    STA.l !BG1TransitionMode
    REP #$20

    PLY
    PLX
    SEC
    RTL

assert pc() <= !BeginBG1ScrollTransition
org !BeginBG1ScrollTransition
BeginBG1ScrollTransition:
assert BeginBG1ScrollTransition == !BeginBG1ScrollTransition
    LDA.l !BG1TransitionMode
    AND.w #$0020
    BNE .activate
    RTL

.activate
    PHX
    PHY

    ; Discard any perpendicular alignment snap delta so BG1 moves strictly
    ; along the scroll axis and never streams a destination edge across source.
    LDA.w #$0000
    STA.l !BackgroundDeltaY

    LDA.b $8A
    AND.w #$00FF
    STA.l $7EC213

    LDA.l !BG1TransitionDestLayering
    AND.w #$00FF
    BNE .dest_has_bg1

    ; backdrop -> none: keep source BG1 aligned and stream transparent tiles.
    SEP #$20
    LDA.b #$13                  ; 1:1 scroll + emit $03BF + frame-1 leading seed.
    STA.l !BG1TransitionMode
    REP #$20
    PLY
    PLX
    RTL

.dest_has_bg1
    LDA.l !BG1TransitionMode
    AND.w #$0004
    BNE .load_dest

    ; Source had BG1: capture its current unshaken hardware scroll before
    ; replacing settings, offsets, and positions for the destination.
    LDA.l !BG1VRAMOffsetX
    ASL A
    ASL A
    ASL A
    STA.b $00
    LDA.l !BackgroundPositionX
    LSR A
    LSR A
    LSR A
    CLC
    ADC.b $00
    PHA                         ; hw_start_x

    LDA.l !BG1VRAMOffsetY
    ASL A
    ASL A
    ASL A
    STA.b $00
    LDA.l !BackgroundPositionY
    LSR A
    LSR A
    LSR A
    CLC
    ADC.b $00
    PHA                         ; hw_start_y

.load_dest
    JSR CopyDestinationBackgroundSettings
    JSL !LoadGeneratedBG1FlatMap16

    LDA.b $E2
    STA.b $04
    LDA.b $E8
    STA.b $06
    JSR ComputeDestBG1FinalPosition

    LDA.l !BG1TransitionMode
    AND.w #$0004
    BEQ .source_had_bg1

    ; none -> backdrop: zero VRAM offsets, exact landing at dest_final.
    LDA.w #$0000
    STA.l !BG1VRAMOffsetX
    STA.l !BG1VRAMOffsetY

    LDA.b $08
    ASL A
    ASL A
    ASL A
    STA.b $04
    LDA.b $00
    SEC
    SBC.b $04
    STA.l !BackgroundPositionX
    LSR A
    LSR A
    LSR A
    STA.b $E0
    CLC
    ADC.w $011A
    STA.w $0120

    LDA.b $0C
    ASL A
    ASL A
    ASL A
    STA.b $04
    LDA.b $02
    SEC
    SBC.b $04
    STA.l !BackgroundPositionY
    LSR A
    LSR A
    LSR A
    STA.b $E6
    CLC
    ADC.w $011C
    STA.w $0124

    ; Preserve source backdrop via fixed color behind transparent BG1.
    LDA.l !BG1TransitionSourceColor
    JSR WriteFixedColorFromBGR555
    LDA.w #$0000
    STA.l $7EC300
    STA.l $7EC340
    STA.l $7EC500
    STA.l $7EC540

    SEP #$20
    INC.b $15
    LDA.b #$16
    STA.b $1C
    LDA.b #$01
    STA.b $1D
    LDA.b #$20
    STA.b $9A
    LDA.b #$11                  ; 1:1 scroll + frame-1 leading seed.
    STA.l !BG1TransitionMode
    REP #$20
    PLY
    PLX
    RTL

.source_had_bg1
    ; backdrop -> backdrop or half_add -> half_add:
    ; Align destination logical coordinates to the source hardware tile grid
    ; via rounded tile offsets so neither start nor end snaps.
    ; Stack top: hw_start_y, then hw_start_x.
    PLA                         ; hw_start_y
    LDX.w #$0002                ; Y-axis parameter offset.
    JSR AlignBG1AxisForScroll
    STA.b $E6
    CLC
    ADC.w $011C
    STA.w $0124

    PLA                         ; hw_start_x
    LDX.w #$0000                ; X-axis parameter offset.
    JSR AlignBG1AxisForScroll
    STA.b $E0
    CLC
    ADC.w $011A
    STA.w $0120

    SEP #$20
    LDA.b #$11                  ; 1:1 scroll + frame-1 leading seed.
    STA.l !BG1TransitionMode
    REP #$20
    PLY
    PLX
    RTL

; Input: A = hw_start, X = 0 (X axis) or 2 (Y axis).
; Uses $00/$02 (dest_final_8) and $08/$0C (scroll delta; $08 for X, $0C for Y).
; Writes !BG1VRAMOffset[X/Y] and !BackgroundPosition[X/Y]; returns new unshaken
; hardware scroll in A. Preserves $00, $02, $08, $0C.
AlignBG1AxisForScroll:
    LDY.w #$003F                ; X VRAM tile mask (64 tiles).
    STA.b $04
    CPX.w #$0000
    BEQ .x_delta
    LDY.w #$001F                ; Y VRAM tile mask (32 tiles).
    LDA.b $0C
    BRA .have_delta
.x_delta
    LDA.b $08
.have_delta
    STA.b $0E                   ; Scroll delta for this axis.
    CLC
    ADC.b $04                   ; hw_end = hw_start + delta
    STA.b $04

    LDA.b $00,X                 ; dest_final_8
    LSR A
    LSR A
    LSR A                       ; dest_final_px
    STA.b $06
    LDA.b $04
    SEC
    SBC.b $06                   ; d = hw_end - dest_final_px
    CLC
    ADC.w #$0004                ; Round to nearest 8-px tile grid.
    PHA
    LSR A
    LSR A
    LSR A
    STY.b $04
    AND.b $04
    STA.l !BG1VRAMOffsetX,X
    PLA
    AND.w #$0007
    SEC
    SBC.w #$0004                ; r in [-4, +3]
    CLC
    ADC.b $06                   ; logical_end_px = dest_final_px + r
    SEC
    SBC.b $0E                   ; logical_start_px = logical_end_px - delta
    ASL A
    ASL A
    ASL A
    STA.b $04
    LDA.b $00,X
    AND.w #$0007                ; Retain destination fractional eighth phase.
    ORA.b $04
    STA.l !BackgroundPositionX,X
    LSR A
    LSR A
    LSR A
    STA.b $04
    LDA.l !BG1VRAMOffsetX,X
    ASL A
    ASL A
    ASL A
    CLC
    ADC.b $04                   ; New unshaken hardware scroll (same mod VRAM).
    RTS

PrepareBG1ScrollTransition:
    LDA.l !GeneratedBG1Enabled
    BEQ .vanilla

    LDA.b $11
    CMP.b #$12
    BEQ .clear_and_return

    LDA.b $8C
    CMP.b #$9F
    BEQ .update_backdrop_now

    LDA.b $1D
    BEQ .src_none
    LDA.l !BackgroundSettings
    CMP.b #$FF
    BNE .have_src
.src_none
    LDA.b #$00
.have_src
    PHA

    REP #$30
    LDA.b $8A
    AND.w #$00FF
    JSL !GetAreaBackgroundLayering
    SEP #$30
    STA.l !BG1TransitionDestLayering

    BNE .has_bg1
    PLA
    BEQ .update_backdrop_now    ; none -> none

    ; backdrop -> none: keep source BG1 until scroll starts.
    LDA.b #$20
    STA.l !BG1TransitionMode
    RTL

.has_bg1
    PLA
    BNE .both_bg1

    ; none -> backdrop: save source backdrop color and queue 1-frame clear.
    REP #$20
    LDA.l $7EC300
    STA.l !BG1TransitionSourceColor
    SEP #$20
    LDA.b #$0C
    STA.l !BG1TransitionMode
    RTL

.both_bg1
    LDA.b #$20
    STA.l !BG1TransitionMode
    RTL

.vanilla
    LDA.l $7EF3C5
    CMP.b #$02
    BCC .clear_and_return
    LDA.b $11
    CMP.b #$12
    BEQ .clear_and_return

.update_backdrop_now
    LDA.b #$00
    STA.l !BG1TransitionMode
    JSL $8BFE70                 ; Overworld_SetFixedColAndScroll
    RTL

.clear_and_return
    LDA.b #$00
    STA.l !BG1TransitionMode
    RTL

; Resolve the area record for 8-bit area key A and the current game state.
; Entry: SEP #$20, REP #$10. Exit: SEP #$20, REP #$10, $00-$02 = record pointer.
; Clobbers A, X, Y, $03-$07.
ResolveAreaRecordForBG1:
    STA.b $06
    STZ.b $07

    REP #$20
    LDA.b $06
    ASL A
    CLC
    ADC.b $06
    TAX

    LDA.l !OverworldAreaRecordVariantPointers,X
    STA.b $03
    SEP #$20
    LDA.l !OverworldAreaRecordVariantPointers+2,X
    STA.b $05

    LDY.w #$0000
.next_variant
    LDA.b [$03],Y
    CMP.l $7EF3C5
    BCS .found

    INY
    INY
    INY
    INY
    BRA .next_variant

.found
    INY
    LDA.b [$03],Y
    STA.b $00
    INY
    LDA.b [$03],Y
    STA.b $01
    INY
    LDA.b [$03],Y
    STA.b $02
    RTS

CopyDestinationBackgroundSettings:
    SEP #$20
    LDA.b $8A
    JSR ResolveAreaRecordForBG1
    LDY.w #$0018
    LDX.w #$0000
.copy
    LDA.b [$00],Y
    STA.l !BackgroundSettings,X
    INY
    INX
    CPX.w #$0005
    BNE .copy
    REP #$20
    RTS

; Input: $04 = cam_start_x, $06 = cam_start_y, !BackgroundSettings = destination.
; Output: $00 = dest_final_x_8, $02 = dest_final_y_8, $08 = Δx, $0C = Δy.
ComputeDestBG1FinalPosition:
    LDA.w $0418
    AND.w #$00FF
    ASL A
    TAX
    LDA.l TransitionScrollDeltaX,X
    STA.b $08
    LDA.l TransitionScrollDeltaY,X
    STA.b $0C

    LDA.b $8A
    AND.w #$00FF
    JSL !GetPhysicalAreaAnchor
    PHA

    AND.w #$0007
    XBA
    ASL A
    STA.b $0E

    LDA.b $04
    CLC
    ADC.b $08
    SEC
    SBC.b $0E
    LDX.w #$0001
    JSR BG1MultiplyByFollow
    STA.b $00

    PLA
    AND.w #$0038
    ASL A
    ASL A
    ASL A
    ASL A
    ASL A
    ASL A
    STA.b $0E

    LDA.b $06
    CLC
    ADC.b $0C
    SEC
    SBC.b $0E
    LDX.w #$0003
    JSR BG1MultiplyByFollow
    STA.b $02
    RTS

TransitionScrollDeltaX:
    dw $0000, $0000, $FF00, $0100

TransitionScrollDeltaY:
    dw $FF1E, $00E0, $0000, $0000

; On the first East scroll frame, refresh the leading seam column left+31.
BG1SeedEastTransitionEdge:
    LDA.l !BG1TransitionMode
    AND.w #$0010
    BEQ .done
    LDA.w $0418
    AND.w #$00FF
    CMP.w #$0003
    BNE .done

    SEP #$20
    LDA.l !BG1TransitionMode
    AND.b #$EF
    STA.l !BG1TransitionMode
    REP #$20

    LDA.b $00
    CLC
    ADC.w #$001F
    AND.l !BGLogicalMask
    STA.b $06
    CLC
    ADC.l !BGVRAMTileOffsetX
    STA.b $0E
    JSR BGEmitColumn
.done
    RTS

; On the first South scroll frame, refresh the leading seam row top+27.
BG1SeedSouthTransitionEdge:
    LDA.l !BG1TransitionMode
    AND.w #$0010
    BEQ .done
    LDA.w $0418
    AND.w #$00FF
    CMP.w #$0001
    BNE .done

    SEP #$20
    LDA.l !BG1TransitionMode
    AND.b #$EF
    STA.l !BG1TransitionMode
    REP #$20

    LDA.b $02
    CLC
    ADC.w #$001B
    AND.l !BGLogicalMask
    STA.b $02
    JSR BGEmitRow
.done
    RTS

; When submodule $06 advances to $07 on the final scroll frame, refresh the
; trailing margin for West/North scrolls and commit destination backdrop state.
BG1FinishScrollTransitionIfDone:
    LDA.l !BG1TransitionMode
    AND.w #$0001
    BNE .active
    RTS

.active
    LDA.b $11
    AND.w #$00FF
    CMP.w #$0007
    BEQ .end_of_scroll
    RTS

.end_of_scroll
    LDA.l !BG1TransitionDestLayering
    AND.w #$00FF
    BEQ .clear_dest_bg1

    LDA.b $18
    AND.w #$00FF
    BNE .commit_backdrop

    LDA.w $0418
    AND.w #$00FF
    CMP.w #$0002
    BEQ .refresh_west
    CMP.w #$0000
    BNE .commit_backdrop

    JSR BG1SelectRenderer
    JSR BG1CalculateLogicalWindowOrigin
    LDA.b $02
    CLC
    ADC.w #$001C
    AND.l !BGLogicalMask
    STA.b $02
    JSR BGEmitRow
    BRA .commit_backdrop

.refresh_west
    JSR BG1SelectRenderer
    JSR BG1CalculateLogicalWindowOrigin
    LDA.b $00
    CLC
    ADC.w #$0020
    AND.l !BGLogicalMask
    STA.b $06
    CLC
    ADC.l !BGVRAMTileOffsetX
    STA.b $0E
    JSR BGEmitColumn
    BRA .commit_backdrop

.clear_dest_bg1
    LDA.w #$0000
    STA.l !BackgroundSettings
    STA.l !BackgroundSettings+2
    STA.l !BG1VRAMOffsetX
    STA.l !BG1VRAMOffsetY
    SEP #$20
    STA.l !BackgroundSettings+4
    REP #$20

.commit_backdrop
    SEP #$20
    LDA.b #$00
    STA.l !BG1TransitionMode
    REP #$20

    PHY
    SEP #$30
    JSL $8BFE70                 ; Overworld_SetFixedColAndScroll
    REP #$30
    PLY
.done
    RTS

FadeRainForDesertPrayer:
    LDA.w $0130
    CMP.b #$03
    BEQ .fade_rain

    ; Run hi-jacked instructions:
    LDA.b #$F2
    STA.w $012C

    RTL

.fade_rain
    ; Record the fade as the current song, as vanilla's boss-room exit does.
    ; While the storm is active, the weather music update would otherwise
    ; consume the fade to keep Rain playing.
    LDA.b #$F1
    STA.w $012C
    STA.w $0130
    RTL

EndRainAndInitializePrayerIris:
    JSL EndRain
    JML $87E9EF                 ; Run hi-jacked instruction (InitializePrayerIris)

FinishDesertPrayerMusic:
    LDA.w $0130
    CMP.b #$F1                  ; Set by FadeRainForDesertPrayer.
    BEQ .light_world_music

    ; Run hi-jacked instructions:
    LDA.b #$F3
    STA.w $012C

    RTL

.light_world_music
    LDA.b #$02
    STA.w $012C
    RTL

;---------------------------------------------------------------------------------------------------
; Storm tint.
;
; During the storm, areas whose BG1 is an authored backdrop show no rain. Darken
; their palettes instead, averaging each color with the one that fills most of
; the rain tilemap, as rain's color math does elsewhere. The asset loader tints
; BG colors in the source palette. OBJ source colors stay untinted, since vanilla
; loads them separately; UpdateRainSpritePalettes tints the displayed ones.
;---------------------------------------------------------------------------------------------------

assert pc() <= !SelectStormTint
org !SelectStormTint
SelectStormTint:
assert SelectStormTint == !SelectStormTint
    LDA.b $10
    AND.w #$00FF
    CMP.w #$0019                ; The Triforce room and credits have no storm.
    BCS .none

    JSL !GetRainContext
    CMP.w #$0003
    BCC .none
    BEQ .light
    LDA.w #$08C4
    BRA .store

.light
    LDA.w #$14A5
    BRA .store

.none
    LDA.w #$0000

.store
    STA.l !StormTintColor
    RTL

assert pc() <= !TintStormColor
org !TintStormColor
TintStormColor:
assert TintStormColor == !TintStormColor
    PHA
    EOR.l !StormTintColor
    AND.w #$7BDE              ; Clear each component's low bit before halving.
    LSR A
    PHA
    LDA.b $03,S
    AND.l !StormTintColor
    CLC
    ADC.b $01,S
    STA.b $03,S
    PLA
    PLA
    RTL

assert pc() <= !TintBackdropColor
org !TintBackdropColor
TintBackdropColor:
assert TintBackdropColor == !TintBackdropColor
    PHP
    PHX
    PHA
    LDA.b $8A
    AND.w #$00FF
    TAX
    JSL !SelectStormTint
    BEQ .untinted
    PLA
    JSL !TintStormColor
    BRA .done

.untinted
    PLA
.done
    PLX
    PLP
    RTL

; A8/X8. Return to untinted source colors for gameplay.
FinishMirrorWarpFadeIn:
    REP #$30
    LDA.b $8A
    AND.w #$00FF
    TAX
    JSL !SelectStormTint
    SEP #$30
    BEQ .done
    JSR RestoreFilterSpritePalettes

.done
    ; Run hi-jacked instructions:
    REP #$20
    LDA.w #$2641

    RTL

; Tint Link's equipment and mail colors as soon as they are displayed, since a
; mirror warp reloads them long before the next UpdateRainSpritePalettes.
; Preserves X, which the poof that ends a mirror warp expects to be left at zero.
FinishEquipmentPaletteLoad:
    SEP #$30                    ; Run hi-jacked instruction
    PHX

    LDA.b $1B
    BNE .done
    REP #$30
    LDA.b $8A
    AND.w #$00FF
    TAX
    JSL !SelectStormTint
    SEP #$10
    BEQ .done

    LDX.b #$B0                ; Sword and shield.
.next_color
    LDA.l $7EC400,X
    JSL !TintStormColor
    STA.l $7EC600,X
    INX
    INX
    BEQ .done
    CPX.b #$C0
    BNE .next_color
    LDX.b #$E0                ; Mail and gloves.
    BRA .next_color

.done
    SEP #$20
    PLX

    ; Run hi-jacked instructions:
    INC.b $15
    RTL

; Have the next gameplay frame rebuild the displayed OBJ palettes.
; A16/X16. Preserves X/Y.
BeginDisplayedPaletteLoad:
    SEP #$20
    LDA.b #$FF
    STA.l !RainSpritePaletteState
    REP #$20

    ; Run hi-jacked instructions:
    LDA.w #$009B
    STA.b $02

    RTL

;---------------------------------------------------------------------------------------------------
; Scrolling between rain and a storm tint.
;
; Scrolling uses BG1 for the authored backdrop, so rain cannot show at the same
; time. Leaving rain, switch to the equivalent tint before the scroll starts.
; Entering rain, keep the tint until the scroll ends, upload rain's tilemap
; while BG1 is hidden, then switch.
;---------------------------------------------------------------------------------------------------

assert pc() <= !PrepareStormScroll
org !PrepareStormScroll
PrepareStormScroll:
assert PrepareStormScroll == !PrepareStormScroll
    REP #$20
    LDA.b $8A
    AND.w #$00FF
    TAX
    JSL !SelectStormTint
    BNE .tinted_destination
    JSL !GetRainContext
    BEQ .done
    LDA.b $8C
    AND.w #$00FF
    CMP.w #$009F
    BEQ .done
    LDA.w #$0002
    STA.l !RainSuspended
.done
    SEP #$20
    RTL

.tinted_destination
    LDA.b $8C
    AND.w #$00FF
    CMP.w #$009F
    BNE .done

    ; Tint the source area's colors, except the HUD's.
    LDX.w #$0000
.next_color
    LDA.l $7EC300,X
    JSL !TintStormColor
    STA.l $7EC300,X
    STA.l $7EC500,X
    INX
    INX
    CPX.w #$0002
    BNE .check_end
    LDX.w #$0040
.check_end
    CPX.w #$0100
    BNE .next_color

    SEP #$20
    STZ.b $8C
    STZ.b $1D
    LDA.b #$00
    STA.l !BackgroundSettings
    LDA.b #$20
    STA.b $9A
    LDA.b #$05                  ; SFX1.05: silence rain.
    STA.w $012D
    JSL !RebuildRainSpritePalettes
    RTL

assert pc() <= !ResumeRain
org !ResumeRain
ResumeRain:
assert ResumeRain == !ResumeRain
    LDA.l !RainSuspended
    BEQ .done
    LDA.b #$00
    STA.l !RainSuspended

    LDA.b #$9F
    STA.b $8C
    LDA.b #$FF                  ; Rain bypasses the generated BG1 camera.
    STA.l !BackgroundSettings
    JSL !ReloadOverworldPalettes
    JSL $8BFE70                 ; Overworld_SetFixedColAndScroll

    REP #$30
    LDX.w #$01FE
.next_color
    LDA.l $7EC300,X
    STA.l $7EC500,X
    DEX
    DEX
    BPL .next_color
    SEP #$30
    JSL !RebuildRainSpritePalettes

    LDA.b #$16
    STA.b $1C
    LDA.b #$01
    STA.b $1D
    STA.w $012D                 ; SFX1.01: rain.
    LDA.b #$72
    STA.b $9A
.done
    RTL

; A8/X8.
AdvanceScrollEaseOff:
    LDA.l !RainSuspended
    BEQ .advance
    LDA.b $B0
    CMP.b #$08
    BCS .advance

    REP #$30
    LDA.b $8A
    AND.w #$00FF
    TAX
    JSL !GetRainContext
    SEC
    SBC.w #$0003                ; Suspended rain has a storm tint's context.
    ASL A
    ASL A
    ASL A
    SEP #$20
    ORA.b $B0
    REP #$20
    ASL A
    ASL A
    ASL A
    CLC
    ADC.w #RainUploadLists
    STA.b $35
    SEP #$30
    LDA.b #RainUploadLists>>16
    STA.b $37
    LDA.b #$03                  ; Generated asset list.
    STA.b $17

.advance
    ; Run hi-jacked instructions:
    INC.b $B0
    LDA.b $B0

    RTL

; For each of the two rain tilemaps, one asset list per 512-byte part.
RainUploadLists:
!part = 0
while !part < 16
    db !RainTilemaps>>16
    dw !RainTilemaps+(!part*$0200)
    db $E8+(!part&7), $00       ; Partial-row flag and VRAM word address.
    dw $0200
    db $00
    !part #= !part+1
endwhile

assert pc() <= !free_space_bank_b2_end
