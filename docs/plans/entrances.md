# Overworld entrances in layers

Store overworld entrances in the retiling project's layers instead of reading them from vanilla tables at patch time, so the editor can show them and layers can move them. The import fills each Main layer with the vanilla entrances, and other layers override them. The entrance data describes everything on the overworld side: the trigger tiles, where Link exits, and the kind of door. Its destination selects the vanilla `EntranceData` record, which describes the underworld side. The patcher writes the vanilla tables from the entrance data, without changing the code that reads them. [Entrances](../reference/engine/entrances.md)

## Format

The layer format is in the [editor reference](../reference/editor.md#layers): an optional `entrances` list identified within an area by destination, with fields taken from the last selected layer that sets them. ALTTPRetiling's Main layers hold the vanilla entrances, with the Hyrule Castle main door's exit 8 px lower than vanilla so Link starts clear of its trigger. Entrances belong to themes like the rest of the layer data, since each theme draws its own doors.

A door's `door` field gives the door drawn opened when Link exits: `wooden`, `bombable`, `sanctuary`, or `castle`, or none. The opened graphics come from each theme's art through the dynamic tiles.

## Generated tables

- **Entrance lists**: each area's ordinary and pit lists come from the resolved entrances' tiles.
- **Exit records**: for a door into a room with an exit record, Link's position is the top-left trigger tile plus `exit_offset`. The scroll and camera triggers are computed from it as for the start location, with zero scroll adjustments, so vanilla exits are framed slightly differently (up to about 20 px). The door graphic is the trigger tile plus one row for a wooden or bombable door, with bit 15 for a bombable one, and the door graphic location is the trigger tile for a big door, with bit 15 for Hyrule Castle's. Record `$3D`, the Houlihan room's exit, follows Link's house's door.
- **`EntranceData` door words**: for a door into a room that returns to where Link entered, the word is the trigger tile plus one row, with bit 15 for a bombable entrance. The game keys this word by entrance ID, so such a door's ID must be used in only one area. `$FFFF`, which makes Link exit facing up, is a property of the destination and stays unchanged.
- **Unchanged**: the bombable entrance's secret and its restored opening (`$82EB29`), until secrets become layer data, and the spoiler and fortune-teller markers, which use the vanilla positions.

## Steps

1. Done: add `door` to the format, the importer, and ALTTPRetiling.
2. Done: resolve entrances in the patcher with layer selection (`retiling/areas.rs`) and generate the tables above (`entrances.rs`, called from `topology.rs`, which relocates the remaining exit records).
3. Editor: a Show entrances toggle drawing labeled boxes at the positions given by the visible layers; dragging a box records an override in the selected layer, and clicking one shows its kind, destination, door, exit offset, and defining layer, with a button to remove the selected layer's override.
4. Verify that vanilla entrances, exits, door animations, and pits behave as before in a few areas and themes, and that a moved door works, then move the lasting design into the reference docs and remove this plan.
