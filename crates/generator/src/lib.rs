//! Logical generation on vanilla or pool-selected world layouts.

pub mod adjustment;
pub mod cost_metrics;
pub mod graph;
pub mod inputs;
pub mod interpreter;
pub mod key_assignment;
pub mod local_state_reducer;
pub mod map;
pub mod metadata;
pub mod placement;
pub mod progression;
pub mod spoiler;
pub mod state;
pub mod strat_check;
pub mod traversal;

pub use seed_data::{GenerationSettings, SeedData};

use adjustment::{delay_progression, drop_unneeded_items};
use anyhow::{Result, bail, ensure};
use common_types::Item;
use graph::{TraversalGraph, build_graph, check_item_locations_connected};
use inputs::{GenerationInputs, prepare_inputs};
use key_assignment::{KeyAssignmentExhausted, KeyPlacementState, KeyScope, assign_keys};
use logic_catalog::{ItemLocationIndex, LogicCatalog};
use map::{MapPool, build_connections, build_vanilla_rooms, select_borders};
use placement::{PlacementState, PlacementStep, select_fairy_upgrades};
use progression::{Progression, analyze_progression, check_hint_fixed};
use rand::{Rng, seq::SliceRandom};
use retiling_catalog::palette::{
    PALETTE_ATTEMPTS, PaletteProfiles, allocate_palettes, select_palette_profiles,
};
use seed_data::{
    ItemPlacement, ItemProgressionSettings, KeySetting, MapLayoutSetting, MapPlacementSetting,
    ResolvedGenerationSettings, RoomData, SeedMetadata, WorldLayout,
};
use std::{collections::BTreeMap, time::Instant};

const MAX_GENERATION_ATTEMPTS: usize = 1000;
const MAX_CANDIDATE_ATTEMPTS: usize = 100;
const PENDANTS: [Item; 3] = [
    Item::PendantOfCourage,
    Item::PendantOfPower,
    Item::PendantOfWisdom,
];
const CRYSTALS: [Item; 7] = [
    Item::Crystal1,
    Item::Crystal2,
    Item::Crystal3,
    Item::Crystal4,
    Item::Crystal5,
    Item::Crystal6,
    Item::Crystal7,
];

#[derive(Debug)]
pub struct GenerationTimeout;

impl std::fmt::Display for GenerationTimeout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("seed generation timed out")
    }
}

impl std::error::Error for GenerationTimeout {}

/// Generate fully collectible placements using player settings and the selected world layout.
/// Each complete attempt assigns dungeon keys and prizes before placing items.
/// The optional deadline is checked before each attempt. An attempt in progress runs to completion.
/// The caller supplies RNG state and metadata; generation needs no ROM or filesystem.
#[allow(clippy::too_many_arguments)]
pub fn generate(
    resolved: ResolvedGenerationSettings,
    logic_catalog: &LogicCatalog,
    palette_profiles: &PaletteProfiles,
    theme_name: &str,
    map_pool: Option<&[u8]>,
    metadata: SeedMetadata,
    deadline: Option<Instant>,
    rng: &mut impl Rng,
) -> Result<SeedData> {
    let ResolvedGenerationSettings {
        values: settings,
        document: settings_document,
    } = resolved;
    ensure!(
        common_types::SUPPORTED_THEMES.contains(&theme_name),
        "unsupported theme {theme_name}"
    );
    log::info!(
        "Generating with RNG seed {} and settings {}",
        metadata.rng_seed,
        serde_json::to_string(&settings_document)?
    );
    let inputs = prepare_inputs(logic_catalog, &settings)?;
    let pool = if settings.map_layout == MapLayoutSetting::Random {
        Some(MapPool::decode(
            map_pool.ok_or_else(|| anyhow::anyhow!("random maps require a map pool"))?,
            logic_catalog,
        )?)
    } else {
        None
    };

    let palette_seed = metadata.rng_seed.parse()?;
    // Area themes do not depend on room positions, so the vanilla layout supplies them.
    let vanilla_layout = WorldLayout {
        vanilla: true,
        rooms: build_vanilla_rooms(logic_catalog, theme_name),
        borders: Vec::new(),
    };
    let mut area_themes = Vec::new();
    for (area, theme) in vanilla_layout.build_area_themes() {
        area_themes.push((usize::from(area), theme));
    }
    let profiles = select_palette_profiles(palette_profiles, area_themes)?;

    for attempt in 1..=MAX_GENERATION_ATTEMPTS {
        if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            return Err(GenerationTimeout.into());
        }
        log::info!("Starting generation attempt {attempt}/{MAX_GENERATION_ATTEMPTS}");
        let mut world_layout = WorldLayout {
            vanilla: pool.is_none(),
            rooms: if let Some(pool) = &pool {
                pool.select_rooms(logic_catalog, theme_name, rng)?
            } else {
                vanilla_layout.rooms.clone()
            },
            borders: Vec::new(),
        };
        let mut graph = if pool.is_some() {
            select_borders(logic_catalog, &mut world_layout, rng)?;
            let connections = build_connections(logic_catalog, &world_layout);
            if !check_item_locations_connected(logic_catalog, &connections) {
                log::info!("Rejected map: some item location has no path from the start");
                continue;
            }
            let graph = build_graph(logic_catalog, &connections, &inputs.endgame);
            if !KeyPlacementState::discover_all_items(logic_catalog, &graph, &inputs)? {
                log::info!("Rejected map: some item location is undiscovered with full inventory");
                continue;
            }
            graph
        } else {
            build_graph(
                logic_catalog,
                &logic_catalog.vanilla_connections,
                &inputs.endgame,
            )
        };
        if allocate_palettes(
            &profiles,
            &world_layout.build_scrollable_transition_pairs(),
            palette_seed,
        )
        .is_none()
        {
            if pool.is_some() {
                log::info!(
                    "Rejected map: no palette assignment found in {PALETTE_ATTEMPTS} passes"
                );
                continue;
            }
            bail!(
                "no palette assignment found for the vanilla layout in {PALETTE_ATTEMPTS} passes"
            );
        }
        let (items, analyzed) = match generate_items(
            logic_catalog,
            &mut graph,
            &inputs,
            settings.key_placement,
            settings.map_placement,
            &settings.item_progression,
            rng,
        ) {
            Ok(Some(result)) => result,
            Ok(None) => continue,
            Err(error) if pool.is_some() && error.is::<KeyAssignmentExhausted>() => {
                log::info!("Rejected map: {error:#}");
                continue;
            }
            Err(error) => return Err(error),
        };
        // Empty steps are omitted. Within a step, locations are ordered by item, then by sphere,
        // so that copies of an item are hinted in the order a player reaches them, then by
        // catalog order.
        let mut steps = vec![Vec::new(); analyzed.step_count];
        for (index, step) in analyzed.steps.iter().enumerate() {
            if let Some(step) = *step {
                steps[step].push(index);
            }
        }
        let mut progression = Vec::new();
        for mut step in steps {
            if step.is_empty() {
                continue;
            }
            step.sort_by_key(|&index| (items[index], analyzed.spheres[index]));
            let mut locations = Vec::new();
            for index in step {
                locations.push(logic_catalog.item_locations[index].id);
            }
            progression.push(locations);
        }
        let mut rooms = BTreeMap::new();
        for placement in &world_layout.rooms {
            let room_id = placement.room_id;
            rooms.insert(
                room_id,
                RoomData {
                    room_id,
                    position: Some([placement.position % 8, placement.position / 8]),
                    theme: Some(placement.theme.clone()),
                    items: Vec::new(),
                },
            );
        }
        for (location, item) in logic_catalog.item_locations.iter().zip(items) {
            let room_id = location.id.room_id;
            let room = rooms.entry(room_id).or_insert_with(|| RoomData {
                room_id,
                position: None,
                theme: None,
                items: Vec::new(),
            });
            room.items.push(ItemPlacement {
                item_id: location.id.item_id,
                item,
            });
        }
        return Ok(SeedData {
            metadata,
            settings,
            settings_document,
            added_scopes: Vec::new(),
            vanilla_map: world_layout.vanilla,
            rooms: rooms.into_values().collect(),
            borders: world_layout.borders,
            progression,
        });
    }
    bail!("generation exhausted {MAX_GENERATION_ATTEMPTS} complete attempts")
}

/// Shuffle prizes and assign dungeon keys and Great Fairy upgrades, then run one complete
/// item-placement attempt and adjust it as the item progression settings select. Order the
/// pendants and crystals by progression. Return the items by location and the progression for
/// hints.
fn generate_items(
    catalog: &LogicCatalog,
    graph: &mut TraversalGraph,
    inputs: &GenerationInputs,
    keys: KeySetting,
    maps: MapPlacementSetting,
    item_progression: &ItemProgressionSettings,
    rng: &mut impl Rng,
) -> Result<Option<(Vec<Item>, Progression)>> {
    let mut prize_items = inputs.prize_pool.clone();
    prize_items.shuffle(rng);
    let mut prizes = Vec::new();
    for (&location_idx, item) in inputs.prize_locations.iter().zip(prize_items) {
        prizes.push((location_idx, item));
    }
    let key_placements = match keys {
        KeySetting::Fixed => {
            let mut keys = Vec::new();
            for &(location, door) in &catalog.simple_keys {
                keys.push((location, Item::SmallKey(door)));
            }
            for dungeon in &inputs.dungeons {
                if let Some(location) = dungeon.big_key_location {
                    keys.push((location, Item::BigKey(dungeon.room_id)));
                }
            }
            keys
        }
        // A key may be gated by a prize, so the prizes are placed first.
        KeySetting::Subdungeon | KeySetting::Dungeon | KeySetting::World | KeySetting::Anywhere => {
            let initial = KeyPlacementState::initialize(catalog, graph, inputs, Some(&prizes))?;
            let scope = KeyScope::new(catalog, inputs, keys);
            assign_keys(catalog, graph, inputs, &scope, &initial, rng)?
        }
    };
    let fairy_items = select_fairy_upgrades(inputs, rng)?;
    graph.apply_fairy_upgrades(catalog, &fairy_items);
    let Some(mut state) = PlacementState::initialize(
        catalog,
        graph,
        inputs,
        &key_placements,
        &fairy_items,
        &prizes,
        maps,
        rng,
    )?
    else {
        return Ok(None);
    };
    let mut wave = 0;
    while state.placements.contains(&None) {
        wave += 1;
        log::info!("Starting placement wave {wave}");
        let mut accepted = false;
        for _ in 0..MAX_CANDIDATE_ATTEMPTS {
            if let PlacementStep::Accepted = state.place_items(catalog, graph, inputs, rng)? {
                accepted = true;
                break;
            }
        }
        if !accepted {
            return Ok(None);
        }
    }
    if state.global.collected_item_locations.contains(&false) {
        return Ok(None);
    }
    let mut items = Vec::new();
    for item in state.placements {
        items.push(item.unwrap());
    }
    let mut known_routes = None;
    if item_progression.delay_progression || item_progression.drop_unneeded_items {
        let start = Instant::now();
        // Health items and keys can be delayed and dropped like any other item.
        let fixed = vec![false; items.len()];
        let progression = analyze_progression(catalog, graph, inputs, &items, &fixed, None, rng)?;
        if item_progression.drop_unneeded_items {
            drop_unneeded_items(
                inputs,
                &progression,
                &state.first_step_locations,
                &mut items,
            );
        }
        if item_progression.delay_progression {
            delay_progression(
                catalog,
                graph,
                inputs,
                keys,
                maps,
                &progression,
                &state.first_step_locations,
                &mut items,
                rng,
            )?;
        }
        // The adjustments keep each step's needed items available, so the routes still hold.
        known_routes = Some(progression.routes);
        log::info!("Adjusted placement in {:?}", start.elapsed());
    }
    let start = Instant::now();
    let mut fixed = Vec::new();
    for (index, &item) in items.iter().enumerate() {
        fixed.push(check_hint_fixed(
            catalog,
            inputs,
            ItemLocationIndex(index as u32),
            item,
        ));
    }
    let progression = analyze_progression(
        catalog,
        graph,
        inputs,
        &items,
        &fixed,
        known_routes.as_ref(),
        rng,
    )?;
    log::info!("Analyzed progression in {:?}", start.elapsed());
    // Pendants (green, blue, red) and crystals (by number) are ordered by sphere, randomly
    // within a sphere, with those first reached at or after the goal's sphere last. Logic counts
    // prizes of each kind without regard to their identity, so reordering leaves the progression
    // valid.
    for prize_order in [&PENDANTS[..], &CRYSTALS[..]] {
        let mut locations = Vec::new();
        for &location_idx in &inputs.prize_locations {
            let index = location_idx.0 as usize;
            if prize_order.contains(&items[index]) {
                locations.push(index);
            }
        }
        locations.shuffle(rng);
        locations.sort_by_key(|&index| progression.spheres[index].unwrap_or(usize::MAX));
        for (index, &prize) in locations.into_iter().zip(prize_order) {
            items[index] = prize;
        }
    }
    Ok(Some((items, progression)))
}
