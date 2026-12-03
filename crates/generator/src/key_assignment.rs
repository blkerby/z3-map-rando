//! Preliminary key assignment, assuming a full non-key item loadout.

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
use seed_data::KeySetting;
use rand::{Rng, seq::SliceRandom};

const MAX_KEY_ATTEMPTS: usize = 1000;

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
}

/// A key still to be placed.
#[derive(Clone, Copy)]
struct Key {
    /// Position in the full key list.
    id: usize,
    item: Item,
    dungeon_idx: usize,
    /// The door a Small Key opens.
    door_idx: Option<DoorIndex>,
    /// Whether a Semi-random Small Key stays within its door's `key_placement_sub_areas`.
    restricted: bool,
}

/// Place every dungeon's movable keys one at a time, starting from the closure without keys, in
/// which prizes are collected at their placed locations. The key setting allows each key a
/// location in its dungeon, or any ordinary location in Cross Dungeon; a fixed loose Small Key
/// location allows only Small Keys of its dungeon. Each step draws a collectible empty location,
/// weighted by the number of keys it is expected to hold, then places a random key allowed there.
/// A Small Key must open a door that is already open or whose locked side has been reached, so
/// each key advances its dungeon from the current frontier. After each placement, the remaining
/// keys must still fit the remaining allowed locations, with every empty fixed loose location
/// taking one.
pub fn assign_keys(
    catalog: &LogicCatalog,
    graph: &TraversalGraph,
    inputs: &GenerationInputs,
    setting: KeySetting,
    initial: &KeyPlacementState,
    rng: &mut impl Rng,
) -> Result<Vec<(ItemLocationIndex, Item)>> {
    let mut location_dungeons = vec![None; catalog.item_locations.len()];
    let mut fixed_location_dungeons = vec![None; catalog.item_locations.len()];
    let mut key_locations = Vec::new();
    if setting == KeySetting::CrossDungeon {
        key_locations.extend_from_slice(&inputs.ordinary_locations);
    }
    let mut keys = Vec::new();
    let mut fixed_assignments = Vec::new();
    for (index, dungeon) in inputs.dungeons.iter().enumerate() {
        for &location_idx in &dungeon.ordinary_locations {
            location_dungeons[location_idx.0 as usize] = Some(index);
        }
        if setting != KeySetting::CrossDungeon {
            key_locations.extend_from_slice(&dungeon.ordinary_locations);
        }
        for &location_idx in &dungeon.fixed_small_key_locations {
            fixed_location_dungeons[location_idx.0 as usize] = Some(index);
            key_locations.push(location_idx);
        }
        for &door_idx in &dungeon.small_key_doors {
            keys.push(Key {
                id: keys.len(),
                item: Item::SmallKey(inputs.door_ids[door_idx.0 as usize]),
                dungeon_idx: index,
                door_idx: Some(door_idx),
                restricted: false,
            });
        }
        for &door_idx in &dungeon.restricted_small_key_doors {
            keys.push(Key {
                id: keys.len(),
                item: Item::SmallKey(inputs.door_ids[door_idx.0 as usize]),
                dungeon_idx: index,
                door_idx: Some(door_idx),
                restricted: true,
            });
        }
        if let Some(location_idx) = dungeon.big_key_location {
            let item = Item::BigKey(dungeon.room_id);
            if dungeon.big_key_fixed {
                fixed_assignments.push((location_idx, item));
            } else {
                keys.push(Key {
                    id: keys.len(),
                    item,
                    dungeon_idx: index,
                    door_idx: None,
                    restricted: false,
                });
            }
        }
    }
    let check_allowed = |key: &Key, location_idx: ItemLocationIndex| {
        let index = location_idx.0 as usize;
        if let Some(dungeon_idx) = fixed_location_dungeons[index] {
            if key.door_idx.is_none() || dungeon_idx != key.dungeon_idx {
                return false;
            }
        } else if setting != KeySetting::CrossDungeon
            && location_dungeons[index] != Some(key.dungeon_idx)
        {
            return false;
        }
        if !key.restricted {
            return true;
        }
        let door_id = inputs.door_ids[key.door_idx.unwrap().0 as usize];
        let areas = &catalog.key_placement_sub_areas[&door_id];
        let location = catalog.item_location(location_idx);
        (location.loose_key || location.is_chest)
            && location
                .sub_area
                .as_ref()
                .is_some_and(|area| areas.contains(area))
    };
    // Locations that allow the same keys are interchangeable, so weights are computed per group.
    let mut groups: Vec<Vec<bool>> = Vec::new();
    let mut fixed_groups = Vec::new();
    let mut location_groups = vec![0; catalog.item_locations.len()];
    for &location_idx in &key_locations {
        let mut allowed = Vec::new();
        for key in &keys {
            allowed.push(check_allowed(key, location_idx));
        }
        let group = match groups.iter().position(|other| *other == allowed) {
            Some(group) => group,
            None => {
                groups.push(allowed);
                fixed_groups.push(fixed_location_dungeons[location_idx.0 as usize].is_some());
                groups.len() - 1
            }
        };
        location_groups[location_idx.0 as usize] = group;
    }
    // The groups that share an allowed key with each group, itself included.
    let mut related_groups = vec![Vec::new(); groups.len()];
    for (group, allowed) in groups.iter().enumerate() {
        for (other, other_allowed) in groups.iter().enumerate() {
            for (&a, &b) in allowed.iter().zip(other_allowed) {
                if a && b {
                    related_groups[group].push(other);
                    break;
                }
            }
        }
    }

    'attempt: for _ in 0..MAX_KEY_ATTEMPTS {
        let mut state = initial.clone();
        let mut assignments = fixed_assignments.clone();
        for &(location_idx, item) in &fixed_assignments {
            state.placements[location_idx.0 as usize] = Some(item);
        }
        let mut remaining = keys.clone();
        while !remaining.is_empty() {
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
            // A door that no edge depends on, such as Turtle Rock's Door to Nowhere, gates
            // nothing, so its key may be placed at any time.
            let check_door_reached = |door_idx: DoorIndex| {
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
            let mut placeable = Vec::new();
            for (key_index, key) in remaining.iter().enumerate() {
                if key.door_idx.is_none_or(check_door_reached) {
                    placeable.push(key_index);
                }
            }
            let mut locations = Vec::new();
            for &location_idx in &key_locations {
                let index = location_idx.0 as usize;
                if state.global.reachable_item_locations[index]
                    && state.placements[index].is_none()
                {
                    for &key_index in &placeable {
                        if check_allowed(&remaining[key_index], location_idx) {
                            locations.push(location_idx);
                            break;
                        }
                    }
                }
            }
            // Choose a location, then a key allowed there whose placement leaves room for the
            // other keys.
            // Weight each location by the number of keys it is expected to hold: one for a fixed
            // loose location, and for another location, the keys allowed there that the empty
            // fixed locations do not need, shared among the empty locations they are allowed at.
            let mut empty_counts = vec![0; groups.len()];
            for &location_idx in &key_locations {
                if state.placements[location_idx.0 as usize].is_none() {
                    empty_counts[location_groups[location_idx.0 as usize]] += 1;
                }
            }
            let mut weights = vec![0.0; groups.len()];
            for group in 0..groups.len() {
                if fixed_groups[group] {
                    weights[group] = 1.0;
                    continue;
                }
                let mut allowed_keys = 0;
                for key in &remaining {
                    if groups[group][key.id] {
                        allowed_keys += 1;
                    }
                }
                let mut fixed_empty = 0;
                let mut other_empty = 0;
                for &other in &related_groups[group] {
                    if fixed_groups[other] {
                        fixed_empty += empty_counts[other];
                    } else {
                        other_empty += empty_counts[other];
                    }
                }
                if allowed_keys > fixed_empty {
                    weights[group] = (allowed_keys - fixed_empty) as f64 / other_empty as f64;
                }
            }
            // Order the locations by weighted sampling without replacement.
            let mut order = Vec::new();
            for &location_idx in &locations {
                let weight = weights[location_groups[location_idx.0 as usize]];
                if weight > 0.0 {
                    order.push((rng.random::<f64>().powf(1.0 / weight), location_idx));
                }
            }
            order.sort_by(|a, b| b.0.total_cmp(&a.0));
            placeable.shuffle(rng);
            let mut chosen = None;
            'search: for &(_, location_idx) in &order {
                let mut other_locations = Vec::new();
                for &other_idx in &key_locations {
                    if other_idx != location_idx && state.placements[other_idx.0 as usize].is_none()
                    {
                        other_locations.push(other_idx);
                    }
                }
                for &key_index in &placeable {
                    if !check_allowed(&remaining[key_index], location_idx) {
                        continue;
                    }
                    let mut other_keys = remaining.clone();
                    other_keys.swap_remove(key_index);
                    if check_keys_fit(
                        &other_keys,
                        &other_locations,
                        &fixed_location_dungeons,
                        &check_allowed,
                    ) {
                        chosen = Some((key_index, location_idx));
                        break 'search;
                    }
                }
            }
            let Some((key_index, location_idx)) = chosen else {
                continue 'attempt;
            };
            let key = remaining.swap_remove(key_index);
            state.placements[location_idx.0 as usize] = Some(key.item);
            assignments.push((location_idx, key.item));
        }
        return Ok(assignments);
    }
    Err(anyhow::Error::new(KeyAssignmentExhausted)
        .context(format!("key assignment exhausted {MAX_KEY_ATTEMPTS} attempts")))
}

/// Return whether each key can take a distinct allowed location, with every fixed loose location
/// among `locations` taking one.
fn check_keys_fit(
    keys: &[Key],
    locations: &[ItemLocationIndex],
    fixed_location_dungeons: &[Option<usize>],
    check_allowed: &impl Fn(&Key, ItemLocationIndex) -> bool,
) -> bool {
    let mut key_adjacency = vec![Vec::new(); keys.len()];
    let mut location_adjacency = vec![Vec::new(); locations.len()];
    for (key_index, key) in keys.iter().enumerate() {
        for (location_index, &location_idx) in locations.iter().enumerate() {
            if check_allowed(key, location_idx) {
                key_adjacency[key_index].push(location_index);
                location_adjacency[location_index].push(key_index);
            }
        }
    }
    // Match the fixed locations first. Augmenting paths keep matched vertices matched, so they
    // stay filled while the remaining keys are matched.
    let mut key_locations = vec![None; keys.len()];
    for (location_index, &location_idx) in locations.iter().enumerate() {
        if fixed_location_dungeons[location_idx.0 as usize].is_some() {
            let mut visited = vec![false; keys.len()];
            if !find_augmenting_path(
                location_index,
                &location_adjacency,
                &mut visited,
                &mut key_locations,
            ) {
                return false;
            }
        }
    }
    let mut location_keys = vec![None; locations.len()];
    for (key_index, location_index) in key_locations.iter().enumerate() {
        if let Some(location_index) = *location_index {
            location_keys[location_index] = Some(key_index);
        }
    }
    for (key_index, location_index) in key_locations.iter().enumerate() {
        if location_index.is_none() {
            let mut visited = vec![false; locations.len()];
            if !find_augmenting_path(key_index, &key_adjacency, &mut visited, &mut location_keys) {
                return false;
            }
        }
    }
    true
}

/// Match `from` to a vertex of the other side, moving earlier matches to other vertices if
/// needed. `matches` holds each other-side vertex's partner.
fn find_augmenting_path(
    from: usize,
    adjacency: &[Vec<usize>],
    visited: &mut [bool],
    matches: &mut [Option<usize>],
) -> bool {
    for &to in &adjacency[from] {
        if visited[to] {
            continue;
        }
        visited[to] = true;
        let available = match matches[to] {
            None => true,
            Some(other) => find_augmenting_path(other, adjacency, visited, matches),
        };
        if available {
            matches[to] = Some(from);
            return true;
        }
    }
    false
}
