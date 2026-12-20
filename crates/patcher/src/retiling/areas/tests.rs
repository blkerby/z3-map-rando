use super::is_overworld_overlay;
use anyhow::Result;
use retiling_catalog::condition::evaluate_condition;
use retiling_catalog::{Background, CutsceneAction, EdgeConditions, EntranceKind, RetilingCatalog};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourceRoom {
    id: u32,
    name: String,
    dark_world_name: String,
    position: [u8; 2],
    edge_variants: BTreeMap<String, Vec<SourceSegment>>,
    nodes: Vec<SourceNode>,
}

#[derive(Deserialize)]
struct SourceSegment {
    supported: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct SourceNode {
    #[serde(default)]
    entrances: Vec<SourceEntrance>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourceEntrance {
    id: u32,
    name: String,
    world: String,
    rom_entrance_id: Option<u16>,
}

#[derive(Deserialize)]
struct SourceEntranceConnections {
    entrances: Vec<SourceEntranceConnection>,
}

#[derive(Deserialize)]
struct SourceEntranceConnection {
    #[serde(rename = "type")]
    kind: String,
    overworld: SourceOverworldEndpoint,
    underworld: SourceInteriorEndpoint,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourceOverworldEndpoint {
    room_id: u32,
    entrance_id: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourceInteriorEndpoint {
    room_id: u32,
}

struct EdgeSlot {
    name: String,
    side: usize,
    segment: usize,
    variants: Vec<String>,
}

struct CollisionLayer<'a> {
    condition: &'a str,
    writes: Vec<(usize, u8)>,
}

struct CollisionArea<'a> {
    width: usize,
    height: usize,
    layers: Vec<CollisionLayer<'a>>,
}

fn build_retiling_catalog(root: &Path) -> Result<RetilingCatalog> {
    let temporary = tempfile::tempdir()?;
    let catalog_path = temporary.path().join("retiling.bin");
    catalog_builder::retiling::build_catalog(
        &root.join("ALTTPRetiling"),
        &catalog_path,
        &root.join("data/tile_fingerprints.json"),
        1,
    )?;
    retiling_catalog::decode_catalog(fs::File::open(catalog_path)?)
}

fn read_overworld_rooms(root: &Path) -> Result<Vec<SourceRoom>> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(root.join("z3-json-data/rooms/overworld"))? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            paths.push(path);
        }
    }
    paths.sort();
    let mut rooms = Vec::new();
    for path in paths {
        rooms.push(serde_json::from_slice(&fs::read(path)?)?);
    }
    Ok(rooms)
}

fn classify_collision(collision: u8) -> u8 {
    match collision {
        0x00 | 0x48 | 0x4a => 0x00,
        0x01 | 0x02 | 0x03 | 0x26 | 0x43 => 0x01,
        _ => collision,
    }
}

fn prepare_collision(catalog: &RetilingCatalog, area_id: u8) -> CollisionArea<'_> {
    let area = catalog
        .areas
        .values()
        .find(|area| area.vanilla_map_id == Some(area_id))
        .unwrap();
    let theme = &area.themes["desert"];
    let width = usize::from(theme.layers[0].grid.width);
    let height = usize::from(theme.layers[0].grid.height);
    let mut cutscene_layers = BTreeSet::new();
    for cutscene in &theme.cutscenes {
        for action in &cutscene.actions {
            if let CutsceneAction::Draw { layer } = action {
                cutscene_layers.insert(layer.as_str());
            }
        }
    }
    let mut layers = Vec::new();
    for layer in &theme.layers {
        if layer.background != Background::Bg2
            || is_overworld_overlay(usize::from(area_id), layer)
            || cutscene_layers.contains(layer.name.as_str())
        {
            continue;
        }
        let mut writes = Vec::with_capacity(layer.grid.tiles.len());
        for placement in &layer.grid.tiles {
            let mut property =
                catalog.palettes[&placement.palette].tiles[usize::from(placement.tile)].collision;
            if (0x10..0x1c).contains(&property) {
                property ^= placement.flip as u8;
            }
            writes.push((
                usize::from(placement.y) * width + usize::from(placement.x),
                classify_collision(property),
            ));
        }
        layers.push(CollisionLayer {
            condition: layer
                .condition
                .as_deref()
                .filter(|condition| !condition.trim().is_empty())
                .unwrap_or("true"),
            writes,
        });
    }
    CollisionArea {
        width,
        height,
        layers,
    }
}

fn compose_collision(
    area: &CollisionArea<'_>,
    conditions: &EdgeConditions,
    edges: &[(String, String)],
) -> Result<Vec<u8>> {
    let mut collision = vec![0xff; area.width * area.height];
    for layer in &area.layers {
        if !evaluate_condition(
            layer.condition,
            edges,
            &conditions.edge_variants,
            &conditions.edge_variant_aliases,
            &conditions.slot_aliases,
        )? {
            continue;
        }
        for &(offset, property) in &layer.writes {
            collision[offset] = property;
        }
    }
    Ok(collision)
}

// Builds a fresh Desert catalog from the source submodules without a ROM and
// enumerates every supported edge-variant combination in both worlds.
// Collision writes are prepared once per area; each combination still evaluates
// every layer condition and applies selected layers in their authored order.
//
// Checks four tiles of inward clearance for each opening from get_edge_openings, with
// a solid tile or correctly oriented slope at either end of the edge strip. Water
// variants' water openings must be deep water rather than ground, and specialized
// variants' openings may also end at a ledge or shallow water, where land meets water.
// Openings of light-only and light-and-mirror are checked only in the Light World.
// Inner and outer slopes must have their solid corner outside the aperture; inward from
// the edge strip, a specialized variant's opening may narrow diagonally at slopes or
// ledges. The end of a lake's land opening toward the water is unchecked.
// Shallow water counts as ground or deep water in the three strips inward from the edge strip.
// Collision classes combine ordinary/diggable ground and full-tile blockers,
// preserving slopes and direction.
//
// Distinct combinations must produce distinct paired-world collision layers;
// light-only and light-and-mirror count as one geometry choice.
// Uniqueness failures report one pair per room with the fewest differing slots.
// Aperture failures report the failing strip closest to the transition across
// all combinations, with an example combination.
//
// Run: cargo test -p patcher --release check_overworld_edge_geometry -- --nocapture
#[test]
fn check_overworld_edge_geometry() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let catalog = build_retiling_catalog(&root)?;
    let mut failures = BTreeMap::<String, Vec<(String, String)>>::new();
    let mut aperture_failures = BTreeMap::new();
    let mut configurations = 0;
    let mut apertures = 0;
    for room in read_overworld_rooms(&root)? {
        let area_id = room.position[1] * 8 + room.position[0];
        let mut slots = Vec::new();
        for (side, name) in ["north", "south", "east", "west"].into_iter().enumerate() {
            let segments = &room.edge_variants[name];
            for (segment, source) in segments.iter().enumerate() {
                let name = if segments.len() == 1 {
                    name.to_owned()
                } else {
                    format!("{name}-{}", segment + 1)
                };
                let mut variants = Vec::new();
                for variant in source.supported.keys() {
                    variants.push(variant.clone());
                }
                slots.push(EdgeSlot {
                    name,
                    side,
                    segment,
                    variants,
                });
            }
        }
        let collision_areas = [
            prepare_collision(&catalog, area_id),
            prepare_collision(&catalog, area_id + 0x40),
        ];
        let mut selection = vec![0; slots.len()];
        let mut seen = BTreeMap::<[u8; 32], Vec<Vec<(String, String)>>>::new();
        let mut duplicate = None;
        'combinations: loop {
            let mut edges = Vec::new();
            for (slot, &index) in slots.iter().zip(&selection) {
                let variant = &slot.variants[index];
                edges.push((slot.name.clone(), variant.clone()));
            }
            let mut combined = Vec::new();
            for (world, area) in [0, 0x40].into_iter().zip(&collision_areas) {
                let area_name = if world == 0 {
                    &room.name
                } else {
                    &room.dark_world_name
                };
                let collision = compose_collision(area, &catalog.conditions, &edges)?;
                let (width, height) = (area.width, area.height);
                for (slot, (_, variant)) in slots.iter().zip(&edges) {
                    // These openings exist only in the Light World.
                    if world == 0x40
                        && matches!(variant.as_str(), "light-only" | "light-and-mirror")
                    {
                        continue;
                    }
                    let openings = super::get_edge_openings(slot.side < 2, variant);
                    // Which openings are deep water, in get_edge_openings order; the rest are ground.
                    let water_openings: &[bool] = match variant.as_str() {
                        "horizontal-water-land"
                        | "horizontal-water-land-v2"
                        | "horizontal-water-land-v3"
                        | "vertical-water-land"
                        | "vertical-water-land-v2" => &[true, false],
                        "horizontal-land-water" | "lake" => &[false, true],
                        "land-water-land" => &[false, true, false],
                        _ => &[],
                    };
                    let specialized = !matches!(
                        variant.as_str(),
                        "small-1" | "small-2" | "dual-small" | "dual-upper" | "wide"
                    );
                    let boundary_slopes = match slot.side {
                        0 => [0x10, 0x11], // Northwest, northeast.
                        1 => [0x12, 0x13], // Southwest, southeast.
                        2 => [0x11, 0x13], // Northeast, southeast.
                        _ => [0x10, 0x12], // Northwest, southwest.
                    };
                    let mut strips = [[0; 64]; 4];
                    for (depth, strip) in strips.iter_mut().enumerate() {
                        for (along, property) in strip.iter_mut().enumerate() {
                            let offset = slot.segment * 64 + along;
                            let (x, y) = match slot.side {
                                0 => (offset, depth),
                                1 => (offset, height - 1 - depth),
                                2 => (width - 1 - depth, offset),
                                _ => (depth, offset),
                            };
                            *property = collision[y * width + x];
                        }
                    }
                    for (opening, &(start, end)) in openings.iter().enumerate() {
                        apertures += 1;
                        let fill = if water_openings.get(opening) == Some(&true) {
                            0x08
                        } else {
                            0x00
                        };
                        let mut expected = vec![fill; end - start + 2];
                        expected[0] = 0x01;
                        expected[end - start + 1] = 0x01;
                        let actual = &strips[0][start - 1..=end];
                        for (index, slope) in [
                            (0, boundary_slopes[0]),
                            (expected.len() - 1, boundary_slopes[1]),
                        ] {
                            let tile = actual[index];
                            // Where land meets water, a ledge or shallow water also bounds a
                            // specialized variant's opening.
                            if tile == slope
                                || tile == slope + 8
                                || (specialized && ((0x28..=0x2f).contains(&tile) || tile == 0x09))
                            {
                                expected[index] = tile;
                            }
                        }
                        // Where a lake's land meets its shallow water depends on neighboring
                        // layers, so that end of the land opening is unchecked.
                        if variant == "lake" && opening == 0 {
                            let last = expected.len() - 1;
                            expected[last] = actual[last];
                        }
                        for (depth, strip) in strips.iter().enumerate() {
                            let (first, last, expected) = if depth == 0 {
                                (start - 1, end, expected.as_slice())
                            } else {
                                (start, end - 1, &expected[1..expected.len() - 1])
                            };
                            let actual = &strip[first..=last];
                            let length = actual.len();
                            if actual.iter().zip(expected).enumerate().all(
                                |(index, (&actual, &expected))| {
                                    actual == expected
                                        || (depth > 0 && actual == 0x09 && expected != 0x01)
                                        // Banks and ledges may narrow a specialized opening
                                        // diagonally inward, by a tile per strip after the first.
                                        || (specialized
                                            && (index + 1 < depth || index + depth > length)
                                            && ((0x10..=0x1f).contains(&actual)
                                                || (0x28..=0x2f).contains(&actual)))
                                },
                            ) {
                                continue;
                            }
                            let key = (area_id + world, slot.name.clone(), variant.clone(), start);
                            if aperture_failures
                                .get(&key)
                                .is_none_or(|(previous_depth, _, _)| depth < *previous_depth)
                            {
                                let message = format!(
                                    "${:02X} {} {}={variant}, {depth} tiles inward, tiles {first}..={last}: expected {expected:02x?}, got {actual:02x?}",
                                    area_id + world,
                                    area_name,
                                    slot.name,
                                );
                                aperture_failures.insert(key, (depth, message, edges.clone()));
                            }
                            break;
                        }
                    }
                }
                combined.extend_from_slice(&collision);
            }
            configurations += 1;
            let fingerprint = Sha256::digest(&combined).into();
            // A one-slot difference is already globally minimal for this room.
            if duplicate.as_ref().is_none_or(|(count, _)| *count > 1) {
                let previous_combinations = seen.entry(fingerprint).or_default();
                for previous in previous_combinations.iter() {
                    let mut differences = 0;
                    let mut different_geometry = false;
                    for ((_, before), (_, after)) in previous.iter().zip(&edges) {
                        if before != after {
                            differences += 1;
                            if !matches!(
                                (before.as_str(), after.as_str()),
                                ("light-only", "light-and-mirror")
                                    | ("light-and-mirror", "light-only")
                                    | ("dual-small", "dual-upper")
                                    | ("dual-upper", "dual-small")
                            ) {
                                different_geometry = true;
                            }
                        }
                    }
                    if different_geometry
                        && duplicate
                            .as_ref()
                            .is_none_or(|(count, _)| differences < *count)
                    {
                        duplicate = Some((differences, [previous.clone(), edges.clone()]));
                        if differences == 1 {
                            break;
                        }
                    }
                }
                previous_combinations.push(edges.clone());
            }
            for index in (0..selection.len()).rev() {
                selection[index] += 1;
                if selection[index] < slots[index].variants.len() {
                    continue 'combinations;
                }
                selection[index] = 0;
            }
            break;
        }
        if let Some((differences, [first, second])) = duplicate {
            failures.insert(
                format!(
                    "{}: identical collision layers for {first:?} and {second:?} ({differences} differing slots)",
                    room.name
                ),
                second,
            );
        }
    }
    for (_, message, example) in aperture_failures.into_values() {
        failures.insert(message, example);
    }
    eprintln!("Checked {configurations} paired-world configurations and {apertures} apertures.");
    for (message, example) in &failures {
        eprintln!("{message}\n  example: {example:?}\n");
    }
    assert!(
        failures.is_empty(),
        "{} distinct geometry failures",
        failures.len()
    );
    Ok(())
}

// Every overworld entrance in the logic data must have a trigger in each theme of its area, or
// the runtime finds nothing there: a missing special trigger lets Link walk on to the screen edge
// instead. The trigger must come from the theme's Main layer, which the vanilla layout and every
// edge selection apply, so Main must be unconditional, and no layer may remove the entrance.
// Doors and drops must match their ROM entrance ID; special entrances match the special-area ID
// of their interior, with a walk direction.
//
// Run: cargo test -p patcher --release check_overworld_entrances -- --nocapture
#[test]
fn check_overworld_entrances() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let catalog = build_retiling_catalog(&root)?;
    let mut areas = BTreeMap::new();
    for (name, area) in &catalog.areas {
        if let Some(area_id) = area.vanilla_map_id {
            areas.insert(area_id, (name, area));
        }
    }
    let connections: SourceEntranceConnections = serde_json::from_slice(&fs::read(
        root.join("z3-json-data/connections/entrances.json"),
    )?)?;
    let mut connection_kinds = BTreeMap::new();
    for connection in &connections.entrances {
        // Logic rooms 142-144 (Sacred Grove, Under the Bridge, and Zora's Waterfall) are entered
        // through special-area IDs $0180-$0182.
        let special_area = match connection.underworld.room_id {
            142 => Some(0x0180),
            143 => Some(0x0181),
            144 => Some(0x0182),
            _ => None,
        };
        connection_kinds.insert(
            (
                connection.overworld.room_id,
                connection.overworld.entrance_id,
            ),
            (connection.kind.as_str(), special_area),
        );
    }

    let mut failures = Vec::new();
    let mut checked = 0;
    for room in read_overworld_rooms(&root)? {
        let area_id = room.position[1] * 8 + room.position[0];
        for node in &room.nodes {
            for entrance in &node.entrances {
                let (connection_kind, special_area) = connection_kinds[&(room.id, entrance.id)];
                let (destination, expected_kinds): (u16, &[EntranceKind]) = match (
                    entrance.rom_entrance_id,
                    special_area,
                ) {
                    (Some(rom_entrance_id), None) if connection_kind == "drop" => {
                        (rom_entrance_id, &[EntranceKind::Pit])
                    }
                    (Some(rom_entrance_id), None) => (rom_entrance_id, &[EntranceKind::Door]),
                    (None, Some(special_area)) => (special_area, &[EntranceKind::Special]),
                    _ => {
                        failures.push(format!(
                                "{}: logic entrance {} ({}) has neither a ROM entrance ID nor a special interior",
                                room.name, entrance.id, entrance.name
                            ));
                        continue;
                    }
                };
                let worlds: &[u8] = match entrance.world.as_str() {
                    "light" => &[0x00],
                    "dark" => &[0x40],
                    _ => &[0x00, 0x40],
                };
                for &world in worlds {
                    let (area_name, area) = areas[&(area_id + world)];
                    for (theme_name, theme) in &area.themes {
                        checked += 1;
                        let context = format!(
                            "${:02X} {area_name} {theme_name}: {} (${destination:X})",
                            area_id + world,
                            entrance.name
                        );
                        let Some(main) = theme.layers.iter().find(|layer| layer.name == "Main")
                        else {
                            failures.push(format!("{context}: no Main layer"));
                            continue;
                        };
                        let condition = main.condition.as_deref().unwrap_or("").trim();
                        if !condition.is_empty() && condition != "true" {
                            failures.push(format!("{context}: Main has condition {condition:?}"));
                        }
                        let Some(source) = main
                            .entrances
                            .iter()
                            .find(|source| source.destination == destination)
                        else {
                            failures.push(format!("{context}: missing from Main"));
                            continue;
                        };
                        if !source
                            .kind
                            .is_some_and(|kind| expected_kinds.contains(&kind))
                        {
                            failures.push(format!(
                                "{context}: kind {:?}, expected {expected_kinds:?}",
                                source.kind
                            ));
                        }
                        if source.tiles.as_ref().is_none_or(|tiles| tiles.is_empty()) {
                            failures.push(format!("{context}: no trigger tiles in Main"));
                        }
                        if special_area.is_some() && source.direction.is_none() {
                            failures.push(format!("{context}: no walk direction in Main"));
                        }
                        for layer in &theme.layers {
                            for source in &layer.entrances {
                                if source.destination == destination && source.removed {
                                    failures.push(format!(
                                        "{context}: removed by layer {}",
                                        layer.name
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    eprintln!("Checked {checked} entrance triggers.");
    for message in &failures {
        eprintln!("{message}");
    }
    assert!(
        failures.is_empty(),
        "{} entrance trigger failures",
        failures.len()
    );
    Ok(())
}
