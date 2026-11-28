//! Preliminary dungeon key assignment, settling one dungeon at a time.
//! This assumes a full item loadout, with the exception of the given
//! dungeon's keys while they are being assigned.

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
        let mut state = Self::initialize(catalog, graph, inputs)?;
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
    /// Build the shared full-inventory closure without dungeon keys or placed items.
    pub fn initialize(
        catalog: &LogicCatalog,
        graph: &TraversalGraph,
        inputs: &GenerationInputs,
    ) -> Result<Self> {
        let mut global = GlobalState::initialize(catalog, inputs);
        for &item in &inputs.ordinary_pool {
            global.grant_non_key_item(item.get_kind());
        }
        for &item in &inputs.prize_pool {
            global.grant_non_key_item(item.get_kind());
        }
        let mut initial = Self {
            global,
            local_states: vec![LocalStateReducer::default(); graph.outgoing.len()],
            placements: vec![None; catalog.item_locations.len()],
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
        let baseline = Self::initialize(catalog, graph, inputs)?;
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
    for _ in 0..MAX_DUNGEON_ATTEMPTS {
        let mut doors = dungeon.small_key_doors.clone();
        let mut assignments = Vec::new();
        let mut state = initial.clone();
        let mut locations = dungeon.ordinary_locations.clone();
        locations.shuffle(rng);
        let mut key_locations = dungeon.loose_small_key_locations.clone();
        let movable_keys = doors.len() - key_locations.len();
        key_locations.extend_from_slice(&locations[..movable_keys]);
        if let Some(vanilla_location) = dungeon.big_key_location {
            let location = if catalog.item_location(vanilla_location).loose_key {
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

        while required_locations
            .iter()
            .any(|idx| !state.global.reachable_item_locations[idx.0 as usize])
        {
            let mut keys = Vec::new();
            for &location_idx in &key_locations {
                if state.global.reachable_item_locations[location_idx.0 as usize]
                    && state.placements[location_idx.0 as usize].is_none()
                {
                    keys.push(location_idx);
                }
            }
            if keys.is_empty() {
                failure_reason = "no collectible unassigned Small Keys remain";
                break;
            }
            let mut accepted = false;
            for _ in 0..MAX_CANDIDATE_ATTEMPTS {
                doors.shuffle(rng);
                let mut candidate = state.clone();
                for (&location_idx, &door_idx) in keys.iter().zip(&doors) {
                    candidate.placements[location_idx.0 as usize] =
                        Some(Item::SmallKey(inputs.door_ids[door_idx.0 as usize]));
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
                    doors.drain(..keys.len());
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
            // Every remaining pickup is collectible, so its door can be chosen freely.
            doors.shuffle(rng);
            for location in key_locations {
                let item = match state.placements[location.0 as usize] {
                    Some(item) => item,
                    None => {
                        let door = doors.pop().unwrap();
                        Item::SmallKey(inputs.door_ids[door.0 as usize])
                    }
                };
                assignments.push((location, item));
            }
            return Ok(assignments);
        }

        inaccessible_locations.clear();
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
