# Overworld entrances in layers

Store overworld entrances in the retiling project's layers instead of reading them from vanilla tables at patch time, so the editor can show them and layers can move them. The import fills each Main layer with the vanilla entrances, and other layers override them. Everything else the game needs about an entrance's position, such as its exit and door graphics, is derived from its tiles. [Entrances](../reference/engine/entrances.md) · [Dynamic tiles](../reference/engine/dynamic_tiles.md)

## Format

The layer format is in the [editor reference](../reference/editor.md#layers): an optional `entrances` list identified within an area by destination, with fields taken from the last selected layer that sets them. ALTTPRetiling's Main layers hold the vanilla entrances, with the Hyrule Castle main door's exit 8 px lower than vanilla so Link starts clear of its trigger. Entrances belong to themes like the rest of the layer data, since each theme draws its own doors.

## Derived data

- **Entrance lists**: the patcher builds each area's ordinary and pit lists from the resolved entrances instead of `load_overworld_entrances`.
- **Exits**: Link's position is the top-left trigger tile plus `exit_offset`. The scroll and camera triggers are computed from it as for the start location, with zero scroll adjustments, so vanilla exits are framed slightly differently (up to about 20 px).
- **Door graphics on exit**: the exit code tries the wooden-door and bombable-entrance groups one row below the top-left trigger tile, and the Sanctuary and Hyrule Castle door groups at the trigger tile itself, drawing whichever matches. A big-door match also plays the opening animation and uses the longer walk out. This replaces the vanilla door descriptors (`$0696`, `$0698`), the persistent bombable-entrance offsets at `$82EB29`, and the fixed Link's house doorway location.
- **Markers**: the spoiler map and fortune-teller markers come from the resolved entrances instead of the vanilla entrance lists (`map_points::locate_entrance`). A pit marker sits a fixed offset below its top-left tile, within 1.5 tiles of each vanilla hole.

## Steps

1. Resolve entrances in the patcher with layer selection, and drop the Hyrule Castle main door case from `topology.rs`.
2. Generate entrance lists, exit records, and markers from the resolved entrances. Change the exit door drawing in ASM.
3. Editor: a Show entrances toggle drawing labeled boxes at the positions given by the visible layers; dragging a box records an override in the selected layer, and clicking one shows its kind, destination, exit offset, and defining layer, with a button to remove the selected layer's override.
4. Verify that vanilla entrances, exits, door animations, and pits behave as before in a few areas and themes, then move the lasting design into the reference docs and remove this plan.

## Open questions

- Whether any vanilla entrance without a door descriptor has door art that the inferred drawing would open on exit.
- What the reverse-facing door descriptor (`$FFFF`) does, and how the two exits below their trigger tiles in area `$45` (rooms `$003C` and `$002C`) walk out.
