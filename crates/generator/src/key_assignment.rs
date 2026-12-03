//! Preliminary key assignment, assuming a full non-key item loadout. Within-dungeon modes settle
//! one dungeon at a time, assuming the other dungeons' keys; Cross Dungeon places all keys
//! together.

use crate::{
    graph::TraversalGraph,
    inputs::GenerationInputs,
    local_state_reducer::LocalStateReducer,
    state::{GlobalDependency, GlobalState, LocalState},
    traversal::compute_closure,
};
use anyhow::Result;
use common_types::Item;
use hashbrown::HashSet;
use logic_catalog::{DoorIndex, DungeonIndex, ItemLocationIndex, LockKind, LogicCatalog};
use rand::{Rng, seq::SliceRandom};

const MAX_DUNGEON_ATTEMPTS: usize = 1000;
const MAX_CANDIDATE_ATTEMPTS: usize = 100;

#[derive(Debug)]
pub struct KeyAssignmentExhausted;

impl std::fmt::Display for KeyAssignmentExhausted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("key assignment exhausted")
    }
}

impl std::error::Error for KeyAssignmentExhausted {}

/// Retained routes and placements, including the shared no-key baseline.
#[derive(Clone)]
pub struct KeyPlacementState {
    global: GlobalState,
    local_states: Vec<LocalStateReducer>,
    placements: Vec<Option<Item>>,
}

impl KeyPlacementState {
    pub fn discover_all_items(
        catalog: &LogicCatalog,
        graph: &TraversalGraph,
        inputs: &GenerationInputs,
    ) -> Result<bool> {
        let mut state = Self::initialize(catalog, graph, inputs, None)?;
        let mut changes = HashSet::new();
        for (index, key) in state.global.big_keys.iter_mut().enumerate() {
            *key = true;
            changes.insert(GlobalDependency::BigKey(DungeonIndex(index as u32)));
        }
        for (index, door) in catalog.doors.iter().enumerate() {
            if door.lock == LockKind::SmallKey {
                state.global.unlocked_doors[index] = true;
                changes.insert(GlobalDependency::Door(DoorIndex(index as u32)));
            }
        }
        compute_closure(
            catalog,
            graph,
            inputs,
            &mut state.global,
            &mut state.local_states,
            &state.placements,
            Vec::new(),
            changes,
            |_, _| {},
        )?;
        let mut missing = Vec::new();
        for (index, reachable) in state.global.reachable_item_locations.iter().enumerate() {
            if !reachable {
                missing.push(catalog.item_locations[index].id);
            }
        }
        if !missing.is_empty() {
            log::info!(
                "{} undiscovered item locations; first entries: {:?}",
                missing.len(),
                &missing[..missing.len().min(8)]
            );
        }
        Ok(missing.is_empty())
    }
    /// Build the shared full-inventory closure without dungeon keys. Prizes are owned from the
    /// start, unless `placed_prizes` places them at their locations to be collected there.
    pub fn initialize(
        catalog: &LogicCatalog,
        graph: &TraversalGraph,
        inputs: &GenerationInputs,
        placed_prizes: Option<&[(ItemLocationIndex, Item)]>,
    ) -> Result<Self> {
        let mut global = GlobalState::initialize(catalog, inputs);
        for &item in &inputs.ordinary_pool {
            global.grant_non_key_item(item.get_kind());
        }
        let mut placements = vec![None; catalog.item_locations.len()];
        match placed_prizes {
            Some(prizes) => {
                for &(location_idx, item) in prizes {
                    placements[location_idx.0 as usize] = Some(item);
                }
            }
            None => {
                for &item in &inputs.prize_pool {
                    global.grant_non_key_item(item.get_kind());
                }
            }
        }
        let mut initial = Self {
            global,
            local_states: vec![LocalStateReducer::default(); graph.outgoing.len()],
            placements,
        };
        initial.local_states[graph.start_vertex_idx.0 as usize].insert(LocalState::initialize());
        compute_closure(
            catalog,
            graph,
            inputs,
            &mut initial.global,
            &mut initial.local_states,
            &initial.placements,
            vec![graph.start_vertex_idx],
            HashSet::new(),
            |_, _| {},
        )?;
        Ok(initial)
    }

    /// Derive each dungeon's initial closure once, before randomized attempts.
    pub fn initialize_dungeons(
        catalog: &LogicCatalog,
        graph: &TraversalGraph,
        inputs: &GenerationInputs,
    ) -> Result<Vec<Self>> {
        let baseline = Self::initialize(catalog, graph, inputs, None)?;
        let mut initial_states = Vec::new();
        for index in 0..inputs.dungeons.len() {
            let dungeon_idx = DungeonIndex(index as u32);
            let mut initial = baseline.clone();
            let mut changes = HashSet::new();

            // Assume having all big and small keys except for the given dungeon.
            for index in 0..catalog.dungeons.len() {
                let other_dungeon_idx = DungeonIndex(index as u32);
                if other_dungeon_idx != dungeon_idx {
                    initial.global.big_keys[index] = true;
                    changes.insert(GlobalDependency::BigKey(other_dungeon_idx));
                }
            }
            for (index, door) in catalog.doors.iter().enumerate() {
                if door.lock == LockKind::SmallKey
                    && catalog.room(door.room_idx).dungeon_idx != Some(dungeon_idx)
                    && !initial.global.unlocked_doors[index]
                {
                    initial.global.unlocked_doors[index] = true;
                    changes.insert(GlobalDependency::Door(DoorIndex(index as u32)));
                }
            }
            compute_closure(
                catalog,
                graph,
                inputs,
                &mut initial.global,
                &mut initial.local_states,
                &initial.placements,
                Vec::new(),
                changes,
                |_, _| {},
            )?;
            initial_states.push(initial);
        }
        Ok(initial_states)
    }
}

/// Place each dungeon's keys and pair its Small Keys with distinct doors.
pub fn assign_keys(
    catalog: &LogicCatalog,
    graph: &TraversalGraph,
    inputs: &GenerationInputs,
    initial_states: &[KeyPlacementState],
    rng: &mut impl Rng,
) -> Result<Vec<(ItemLocationIndex, Item)>> {
    let mut items = Vec::new();
    for (index, &room_idx) in catalog.dungeons.iter().enumerate() {
        let dungeon_idx = DungeonIndex(index as u32);
        let mut required_locations = Vec::new();
        for (index, location) in catalog.item_locations.iter().enumerate() {
            if catalog.vertex(location.vertex_idx).room_idx == room_idx {
                required_locations.push(ItemLocationIndex(index as u32));
            }
        }
        let assignments = assign_dungeon_keys(
            catalog,
            graph,
            inputs,
            dungeon_idx,
            &required_locations,
            &initial_states[index],
            rng,
        )?;
        items.extend(assignments);
    }
    Ok(items)
}

fn assign_dungeon_keys(
    catalog: &LogicCatalog,
    graph: &TraversalGraph,
    inputs: &GenerationInputs,
    dungeon_idx: DungeonIndex,
    required_locations: &[ItemLocationIndex],
    initial: &KeyPlacementState,
    rng: &mut impl Rng,
) -> Result<Vec<(ItemLocationIndex, Item)>> {
    let dungeon = &inputs.dungeons[dungeon_idx.0 as usize];
    let mut inaccessible_locations = Vec::new();
    let mut failure_reason = "";
    // Semi-random restricts some doors' keys to chests and loose pickups in given subareas.
    let eligible = |door: DoorIndex, location: ItemLocationIndex| {
        if !dungeon.restricted_small_key_doors.contains(&door) {
            return true;
        }
        let areas = &catalog.key_placement_sub_areas[&inputs.door_ids[door.0 as usize]];
        let location = catalog.item_location(location);
        (location.loose_key || location.is_chest)
            && location
                .sub_area
                .as_ref()
                .is_some_and(|area| areas.contains(area))
    };
    for _ in 0..MAX_DUNGEON_ATTEMPTS {
        inaccessible_locations.clear();
        let mut doors = dungeon.small_key_doors.clone();
        doors.extend_from_slice(&dungeon.restricted_small_key_doors);
        let mut locations = dungeon.ordinary_locations.clone();
        locations.shuffle(rng);
        let mut key_locations = dungeon.fixed_small_key_locations.clone();
        let movable_keys = doors.len() - key_locations.len();
        key_locations.extend_from_slice(&locations[..movable_keys]);
        if pair_doors(&doors, &key_locations, &eligible).is_none() {
            failure_reason =
                "sampled key locations leave a restricted Small Key without an eligible location";
            continue;
        }

        let mut assignments = Vec::new();
        let mut state = initial.clone();
        if let Some(vanilla_location) = dungeon.big_key_location {
            let location = if dungeon.big_key_fixed {
                vanilla_location
            } else {
                locations[movable_keys]
            };
            let item = Item::BigKey(dungeon.room_id);
            assignments.push((location, item));
            state.placements[location.0 as usize] = Some(item);
            compute_closure(
                catalog,
                graph,
                inputs,
                &mut state.global,
                &mut state.local_states,
                &state.placements,
                Vec::new(),
                HashSet::new(),
                |_, _| {},
            )?;
        }

        // Each wave pairs the remaining doors with the remaining key locations, then keeps only
        // the pairs at collectible locations. The rest of the pairing shows that the remaining
        // doors can still all be paired.
        while required_locations
            .iter()
            .any(|idx| !state.global.reachable_item_locations[idx.0 as usize])
        {
            let mut spots = Vec::new();
            let mut collectible = false;
            for &location_idx in &key_locations {
                if state.placements[location_idx.0 as usize].is_none() {
                    spots.push(location_idx);
                    if state.global.reachable_item_locations[location_idx.0 as usize] {
                        collectible = true;
                    }
                }
            }
            if !collectible {
                failure_reason = "no collectible unassigned Small Keys remain";
                break;
            }
            let mut accepted = false;
            for _ in 0..MAX_CANDIDATE_ATTEMPTS {
                doors.shuffle(rng);
                spots.shuffle(rng);
                let pairs = pair_doors(&doors, &spots, &eligible).unwrap();
                let mut candidate = state.clone();
                let mut paired_doors = Vec::new();
                for (&location_idx, &door_idx) in spots.iter().zip(&pairs) {
                    if state.global.reachable_item_locations[location_idx.0 as usize] {
                        candidate.placements[location_idx.0 as usize] =
                            Some(Item::SmallKey(inputs.door_ids[door_idx.0 as usize]));
                        paired_doors.push(door_idx);
                    }
                }
                compute_closure(
                    catalog,
                    graph,
                    inputs,
                    &mut candidate.global,
                    &mut candidate.local_states,
                    &candidate.placements,
                    Vec::new(),
                    HashSet::new(),
                    |_, _| {},
                )?;

                let mut found_new_key = false;
                for &location_idx in &key_locations {
                    if candidate.global.reachable_item_locations[location_idx.0 as usize]
                        && !state.global.reachable_item_locations[location_idx.0 as usize]
                    {
                        found_new_key = true;
                        break;
                    }
                }
                if found_new_key
                    || required_locations
                        .iter()
                        .all(|idx| candidate.global.reachable_item_locations[idx.0 as usize])
                {
                    doors.retain(|door| !paired_doors.contains(door));
                    state = candidate;
                    accepted = true;
                    break;
                }
            }
            if !accepted {
                failure_reason = "candidate budget exhausted without exposing another Small Key or collecting every dungeon item";
                break;
            }
        }

        if required_locations
            .iter()
            .all(|idx| state.global.reachable_item_locations[idx.0 as usize])
        {
            // Every remaining pickup is collectible, so any valid pairing completes the dungeon.
            let mut spots = Vec::new();
            for &location in &key_locations {
                match state.placements[location.0 as usize] {
                    Some(item) => assignments.push((location, item)),
                    None => spots.push(location),
                }
            }
            doors.shuffle(rng);
            spots.shuffle(rng);
            let pairs = pair_doors(&doors, &spots, &eligible).unwrap();
            for (&location, &door) in spots.iter().zip(&pairs) {
                assignments.push((location, Item::SmallKey(inputs.door_ids[door.0 as usize])));
            }
            return Ok(assignments);
        }

        for &location_idx in required_locations {
            if !state.global.reachable_item_locations[location_idx.0 as usize] {
                inaccessible_locations.push(location_idx);
            }
        }
    }

    let mut inaccessible_names = Vec::new();
    for location_idx in inaccessible_locations {
        let location = catalog.item_location(location_idx);
        inaccessible_names.push(format!("{} ({:?})", location.name, location.id));
    }
    let dungeon = catalog.room(catalog.dungeons[dungeon_idx.0 as usize]);
    Err(anyhow::Error::new(KeyAssignmentExhausted).context(format!(
        "preliminary key assignment for {} ({:?}) exhausted {} dungeon attempts ({} candidates per wave); last attempt: {}; inaccessible locations: {}.",
        dungeon.name,
        dungeon.room_id,
        MAX_DUNGEON_ATTEMPTS,
        MAX_CANDIDATE_ATTEMPTS,
        failure_reason,
        inaccessible_names.join(", "),
    )))
}

/// Pair each door with a distinct eligible location, trying doors and locations in the given
/// order, and return the door for each location. Uses augmenting paths, so it finds a complete
/// pairing whenever one exists. There must be as many doors as locations.
fn pair_doors(
    doors: &[DoorIndex],
    locations: &[ItemLocationIndex],
    eligible: &impl Fn(DoorIndex, ItemLocationIndex) -> bool,
) -> Option<Vec<DoorIndex>> {
    let mut paired = vec![None; locations.len()];
    for &door in doors {
        let mut visited = vec![false; locations.len()];
        if !find_augmenting_path(door, locations, eligible, &mut visited, &mut paired) {
            return None;
        }
    }
    let mut pairs = Vec::new();
    for door in paired {
        pairs.push(door.unwrap());
    }
    Some(pairs)
}

/// Give `door` a location, moving earlier doors to other eligible locations if needed.
fn find_augmenting_path(
    door: DoorIndex,
    locations: &[ItemLocationIndex],
    eligible: &impl Fn(DoorIndex, ItemLocationIndex) -> bool,
    visited: &mut [bool],
    paired: &mut [Option<DoorIndex>],
) -> bool {
    for (index, &location) in locations.iter().enumerate() {
        if visited[index] || !eligible(door, location) {
            continue;
        }
        visited[index] = true;
        let available = match paired[index] {
            None => true,
            Some(other) => find_augmenting_path(other, locations, eligible, visited, paired),
        };
        if available {
            paired[index] = Some(door);
            return true;
        }
    }
    false
}

/// Place every dungeon's keys one at a time, starting from the closure without keys, in which
/// prizes are collected at their placed locations rather than owned. Each
/// key goes to a random collectible empty ordinary location, after collecting the keys placed
/// before it. A fixed loose Small Key location takes a random Small Key of its own dungeon once it
/// becomes collectible, so each dungeon's Small Keys needed by its empty fixed locations are held
/// back from other locations.
pub fn assign_cross_dungeon_keys(
    catalog: &LogicCatalog,
    graph: &TraversalGraph,
    inputs: &GenerationInputs,
    initial: &KeyPlacementState,
    rng: &mut impl Rng,
) -> Result<Vec<(ItemLocationIndex, Item)>> {
    'attempt: for _ in 0..MAX_DUNGEON_ATTEMPTS {
        let mut state = initial.clone();
        let mut assignments = Vec::new();
        let mut keys = Vec::new();
        for dungeon in &inputs.dungeons {
            for &door_idx in &dungeon.small_key_doors {
                keys.push(Item::SmallKey(inputs.door_ids[door_idx.0 as usize]));
            }
            if let Some(location_idx) = dungeon.big_key_location {
                let item = Item::BigKey(dungeon.room_id);
                if dungeon.big_key_fixed {
                    state.placements[location_idx.0 as usize] = Some(item);
                    assignments.push((location_idx, item));
                } else {
                    keys.push(item);
                }
            }
        }
        loop {
            compute_closure(
                catalog,
                graph,
                inputs,
                &mut state.global,
                &mut state.local_states,
                &state.placements,
                Vec::new(),
                HashSet::new(),
                |_, _| {},
            )?;
            let mut fixed_location = None;
            let mut spare_keys = vec![0; inputs.dungeons.len()];
            for &item in &keys {
                if let Item::SmallKey(door_id) = item {
                    spare_keys[inputs.dungeon_indices[&door_id.room_id].0 as usize] += 1;
                }
            }
            for (index, dungeon) in inputs.dungeons.iter().enumerate() {
                for &location_idx in &dungeon.fixed_small_key_locations {
                    if state.placements[location_idx.0 as usize].is_none() {
                        spare_keys[index] -= 1;
                        if state.global.reachable_item_locations[location_idx.0 as usize] {
                            fixed_location = Some((location_idx, dungeon.room_id));
                        }
                    }
                }
            }
            // A Small Key may only open a door that is already open or whose locked side has
            // been reached, so each key placed advances its dungeon from the current frontier.
            // A door that no edge depends on, such as Turtle Rock's Door to Nowhere, gates
            // nothing, so its key may be placed at any time.
            let check_door_reached = |door_id| {
                let door_idx = inputs.door_indices[&door_id];
                if state.global.unlocked_doors[door_idx.0 as usize] {
                    return true;
                }
                let Some(edges) = graph.dependencies.get(&GlobalDependency::Door(door_idx)) else {
                    return true;
                };
                for edge in edges {
                    let states = &state.local_states[edge.from_vertex_idx.0 as usize];
                    if !states.get_states().is_empty() {
                        return true;
                    }
                }
                false
            };
            let (location_idx, key_index) = if let Some((location_idx, room_id)) = fixed_location {
                let mut indices = Vec::new();
                let mut reached_indices = Vec::new();
                for (index, &item) in keys.iter().enumerate() {
                    if let Item::SmallKey(door_id) = item
                        && door_id.room_id == room_id
                    {
                        indices.push(index);
                        if check_door_reached(door_id) {
                            reached_indices.push(index);
                        }
                    }
                }
                // A fixed location must hold one of its dungeon's keys, even when none of their
                // doors has been reached.
                if !reached_indices.is_empty() {
                    indices = reached_indices;
                }
                (location_idx, indices[rng.random_range(0..indices.len())])
            } else {
                if keys.is_empty() {
                    return Ok(assignments);
                }
                let mut indices = Vec::new();
                for (index, &item) in keys.iter().enumerate() {
                    if let Item::SmallKey(door_id) = item
                        && (spare_keys[inputs.dungeon_indices[&door_id.room_id].0 as usize] == 0
                            || !check_door_reached(door_id))
                    {
                        continue;
                    }
                    indices.push(index);
                }
                let mut locations = Vec::new();
                for &location_idx in &inputs.ordinary_locations {
                    let index = location_idx.0 as usize;
                    if state.global.reachable_item_locations[index]
                        && state.placements[index].is_none()
                    {
                        locations.push(location_idx);
                    }
                }
                if indices.is_empty() || locations.is_empty() {
                    continue 'attempt;
                }
                (
                    locations[rng.random_range(0..locations.len())],
                    indices[rng.random_range(0..indices.len())],
                )
            };
            let key = keys.swap_remove(key_index);
            state.placements[location_idx.0 as usize] = Some(key);
            assignments.push((location_idx, key));
        }
    }
    Err(anyhow::Error::new(KeyAssignmentExhausted).context(format!(
        "cross-dungeon key assignment exhausted {MAX_DUNGEON_ATTEMPTS} attempts"
    )))
}
