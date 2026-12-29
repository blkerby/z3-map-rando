# Overworld backgrounds

The patcher compiles each area's BG1 layers, composition mode, and camera behavior from ALTTPRetiling. Generated tables replace vanilla's screen-specific BG1 selection, color-math, and scrolling branches. The patcher builds the maps in [`retiling.rs`](../../../crates/patcher/src/retiling.rs) and [`rom.rs`](../../../crates/patcher/src/rom.rs); the engine loads them in [`overworld_map_data.asm`](../../../patches/src/overworld_map_data.asm) and streams them in [`overworld_bg_tilemaps.asm`](../../../patches/src/overworld_bg_tilemaps.asm). Table addresses are in [`symbols.inc`](../../../patches/src/symbols.inc) and the [ROM map](../../../patches/rom_map/).

## Source model

An ALTTPRetiling area provides ordered layers, each assigned to BG1 or BG2, a composition mode (`none`, `half_add`, or `backdrop`), and horizontal and vertical camera-follow multipliers and drift rates.

Layers on the same PPU background resolve at 8x8-tile granularity: a placement in a higher layer replaces the complete lower placement at that coordinate, including its color-zero pixels. Only the final BG1 and BG2 images are composited per pixel by the PPU. Alternative BG1 layers, described below, are never composited with each other.

## BG1 maps

An authored BG1 has the same dimensions as BG2 in its area: a 4x4-screen area uses a 64x64 grid of Map16 tiles in `$7E4000-$7E5FFF`, and a 2x2-screen area uses one 32x32-Map16 flat map. The patcher resolves the selected BG1 layers into one optional placement per 8x8 cell, interns 2x2 cells as Map16 definitions using the area's allocated characters and palettes, and emits the same arrangement of flat maps as BG2. Absent placements use a transparent 8x8 word, and BG1-only Map16 definitions have zero collision properties. BG1 maps share the flat-map format and interner with BG2.

`BG1FlatMap16ScreenPointers` maps each screen to its BG1 map, parallel to the BG2 screen table; a zero pointer means the area has no authored BG1. When BG1 is active, every map covered by the area's BG2 dimensions is initialized, so transparent or filled regions never keep data from the previous area. BG1 placements take part in palette and character allocation with BG2 and dynamic tiles, so BG1 Map16 words refer to assets in the area's full-reload record.

## Alternatives

Two areas select between BG1 alternatives at runtime, so the assets of both alternatives coexist in the area's record:

- **Lost Woods** shows `Woods Fog` until the Master Sword is pulled (`$7EF300 & $40`), then `Woods Clear`, whose maps are in `LostWoodsClearBG1FlatMap16Pointers`.
- **Area `$80`** contains both Sacred Grove and Under the Bridge in one BG2 map. Entering through `$A0 == $0181` selects `Bridge Shadow`; the other entrance selects `Grove Fog` unless the Master Sword has been pulled, which leaves no authored BG1. Taking the pedestal item fades the screen to white and disables BG1 at full white, so the fog clears without reloading the area. Sacred Grove (room 142) is entered from Lost Woods (room 1), and Under the Bridge (room 143) from Camper's Bridge (room 28). The camera stays in the part entered. Both use the Lost Woods theme because the patcher assigns one theme and asset record to the shared area. The two BG1 maps are in `Area80BG1FlatMap16Pointers`. `Bridge Shadow` scrolls in lockstep with BG2, including vanilla's `$0100` vertical offset, and has no drift. See [splitting area $80](../../plans/splitting_area_80.md) for giving the two parts separate themes.

## Composition and camera

The area record's composition and camera fields (see [overworld asset loading](overworld_assets.md#area-record)) configure BG1 enablement, main and subscreen selection, and color math, with the value `$FF` keeping vanilla behavior. Screen IDs do not otherwise select presentation behavior in the engine.

Camera-follow values are dimensionless multipliers and drift values are signed pixels per frame, both in eighths. For each axis:

```text
background_delta = camera_delta * follow + drift
```

The runtime keeps background positions in eighth-pixel fixed point and derives the integer BG1 scroll and streamer coordinate from them. A full area load initializes the position from the camera's local coordinate within the area multiplied by `follow` and resets the fractional drift phase. During gameplay, unshaken camera movement and drift advance the position, and screen shake applies only to the presented scroll. With generated camera behavior, BG1 coordinates wrap at the area's dimensions, 64 tiles for a 2x2-screen area and 128 for a 4x4-screen area, so no area needs camera clamps; the Pyramid's authored fill covers its full camera range.

## Rain

Rain is not an ALTTPRetiling layer. It is a static 64x32 background of 8x8 tiles with its existing four-step offset animation, splashes, thunder flashes, sound, and state triggers, and it bypasses the BG1 streamer. Rain is selected only when the game state satisfies the rain predicate and the area has no authored BG1. An area with an authored `backdrop` BG1 shows a [storm tint](#storm-tint) instead, and one with a `half_add` BG1 keeps its normal appearance.

The patcher generates two sets of rain tiles with the same shapes, using pixel indices that match their allocated ALTTPRetiling palettes, and adds their palette and character dependencies to every area without authored BG1. `RainContexts` selects the set per screen: `1` for Light World rain and `2` for Dark World rain. `3` and `4` select the corresponding storm tints.

| Context | Palette | Nontransparent colors and indices |
| --- | ---: | --- |
| Light World | `3` (`Light World 1`) | `1=[5,5,5]`, `10=[6,9,15]`, `11=[7,12,21]`, `12=[14,22,30]` |
| Dark World (sampled from Mire) | `8` (`Dark World 1`) | `11=[4,6,2]`, `13=[0,10,5]`, `14=[6,17,12]` |

## Storm tint

Rain needs BG1, so an area that uses BG1 as a backdrop cannot show it. During the storm these areas are darkened by the same amount, without streaks, splashes, or lightning. About 98% of the rain tilemap is a single color, `[5,5,5]` in the Light World and `[4,6,2]` in the Dark World, and rain's color math averages it with the rest of the screen. The storm tint averages palette colors with that color in software, leaving color math free to show BG1 behind BG2.

The asset loader tints background colors as it writes them to the source palette at `$7EC300`, so fades and flashes that work from the source palette need no special handling. The backdrop's fixed color is tinted when it is set. Sprite colors stay untinted in the source palette and are tinted in the displayed palette at `$7EC500`, extending the treatment that rain gives sprite palettes 0-3. Mosaic and mirror fades temporarily use the displayed sprite colors as their source. Ending the storm inside a tinted area restores its background colors on the next load. The HUD is not tinted.

### Scrolling between rain and a storm tint

A scrolling transition uses BG1 for the authored backdrop, so rain cannot show during one that enters or leaves a tinted area. The tint stands in for rain while the screen scrolls:

- Leaving rain, `PrepareStormScroll` hides rain and tints the source area's palettes in the same frame, before the scroll starts. The crossing then proceeds as from any area without BG1.
- Entering rain, it sets `RainSuspended`, which makes `GetRainContext` report the matching storm tint for rainy areas, so the destination's palettes load tinted. The scroll streams the backdrop out and hides BG1. Easing off then takes 8 or 9 frames with no asset uploads scheduled, and the first 8 upload rain's 4 KiB tilemap in 512-byte parts. As Link's entry begins, `ResumeRain` reloads the destination's palettes untinted and shows rain.

The patcher writes both 64x32 rain tilemaps to ROM at `RainTilemaps` for this upload. Other loads build the tilemap from the Map16 maps. Every full area load clears `RainSuspended`, since the flute map can interrupt a scroll.
