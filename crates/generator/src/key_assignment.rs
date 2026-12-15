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
use logic_catalog::{
    DoorIndex, DungeonIndex, ItemLocationIndex, LockKind, LogicCatalog, PickupType,
};
use rand::{Rng, seq::SliceRandom};
use seed_data::KeySetting;

const MAX_KEY_ATTEMPTS: usize = 1000;
const WALK_STEPS_PER_KEY: usize = 200;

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
            &mut (),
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
            &mut (),
        )?;
        Ok(initial)
    }
}

/// A movable key.
#[derive(Clone, Copy)]
struct Key {
    item: Item,
    dungeon_idx: usize,
    /// The door a Small Key opens.
    door_idx: Option<DoorIndex>,
    /// Whether a Subdungeon Small Key stays within its door's `key_placement_sub_areas`.
    restricted: bool,
}

/// The movable keys of every dungeon, and the locations the key setting allows them.
pub struct KeyScope {
    setting: KeySetting,
    keys: Vec<Key>,
    /// The locations that can hold a movable key: the ordinary locations in the setting's scope,
    /// then the fixed loose Small Key locations.
    key_locations: Vec<ItemLocationIndex>,
    /// Big Keys that stay at their vanilla locations.
    fixed_assignments: Vec<(ItemLocationIndex, Item)>,
    /// The dungeon of each ordinary location in a dungeon, indexed by ItemLocationIndex.
    location_dungeons: Vec<Option<usize>>,
    /// The dungeon of each fixed loose Small Key location, indexed by ItemLocationIndex.
    fixed_location_dungeons: Vec<Option<usize>>,
}

impl KeyScope {
    pub fn new(catalog: &LogicCatalog, inputs: &GenerationInputs, setting: KeySetting) -> Self {
        let mut location_dungeons = vec![None; catalog.item_locations.len()];
        let mut fixed_location_dungeons = vec![None; catalog.item_locations.len()];
        let mut key_locations = Vec::new();
        if matches!(setting, KeySetting::World | KeySetting::Anywhere) {
            key_locations.extend_from_slice(&inputs.ordinary_locations);
        }
        let mut keys = Vec::new();
        let mut fixed_assignments = Vec::new();
        for (index, dungeon) in inputs.dungeons.iter().enumerate() {
            for &location_idx in &dungeon.ordinary_locations {
                location_dungeons[location_idx.0 as usize] = Some(index);
            }
            if !matches!(setting, KeySetting::World | KeySetting::Anywhere) {
                key_locations.extend_from_slice(&dungeon.ordinary_locations);
            }
            for &location_idx in &dungeon.fixed_small_key_locations {
                fixed_location_dungeons[location_idx.0 as usize] = Some(index);
                key_locations.push(location_idx);
            }
            for &door_idx in &dungeon.small_key_doors {
                keys.push(Key {
                    item: Item::SmallKey(inputs.door_ids[door_idx.0 as usize]),
                    dungeon_idx: index,
                    door_idx: Some(door_idx),
                    restricted: false,
                });
            }
            for &door_idx in &dungeon.restricted_small_key_doors {
                keys.push(Key {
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
                        item,
                        dungeon_idx: index,
                        door_idx: None,
                        restricted: false,
                    });
                }
            }
        }
        Self {
            setting,
            keys,
            key_locations,
            fixed_assignments,
            location_dungeons,
            fixed_location_dungeons,
        }
    }

    /// Return whether the key setting allows `key` at the location. A fixed loose Small Key
    /// location allows only Small Keys of its dungeon.
    fn check_allowed(
        &self,
        catalog: &LogicCatalog,
        inputs: &GenerationInputs,
        key: &Key,
        location_idx: ItemLocationIndex,
    ) -> bool {
        let index = location_idx.0 as usize;
        if let Some(dungeon_idx) = self.fixed_location_dungeons[index] {
            if key.door_idx.is_none() || dungeon_idx != key.dungeon_idx {
                return false;
            }
        } else if self.setting == KeySetting::World {
            let room = catalog.dungeons[key.dungeon_idx];
            if Some(inputs.get_location_world(catalog, location_idx))
                != inputs.interior_worlds[room.0 as usize]
            {
                return false;
            }
        } else if self.setting != KeySetting::Anywhere
            && self.location_dungeons[index] != Some(key.dungeon_idx)
        {
            return false;
        }
        let location = catalog.item_location(location_idx);
        if self.setting == KeySetting::Subdungeon
            && key.door_idx.is_some()
            && location.pickup_type == PickupType::BigChest
        {
            return false;
        }
        if !key.restricted {
            return true;
        }
        let door_id = inputs.door_ids[key.door_idx.unwrap().0 as usize];
        let areas = &catalog.key_placement_sub_areas[&door_id];
        (location.loose_key || location.pickup_type.is_chest())
            && location
                .sub_area
                .as_ref()
                .is_some_and(|area| areas.contains(area))
    }

    /// Return whether `item`, a Small Key or Big Key, is movable and allowed at the location.
    pub fn check_item_allowed(
        &self,
        catalog: &LogicCatalog,
        inputs: &GenerationInputs,
        item: Item,
        location_idx: ItemLocationIndex,
    ) -> bool {
        for key in &self.keys {
            if key.item == item {
                return self.check_allowed(catalog, inputs, key, location_idx);
            }
        }
        false
    }
}

/// Assign every dungeon's movable keys to locations, in two phases.
///
/// The key setting limits movable keys by placement scope (see [`KeyScope`]). A matching gives
/// each key a distinct allowed location and fills every fixed loose location.
///
/// The first phase chooses the order in which keys are collected, starting from the closure
/// without keys, in which prizes are collected at their placed locations. Each step collects a
/// random key whose Small Key door is already open or has its locked side reached, so each key
/// advances its dungeon from the current frontier. A collected key must be matched to a location
/// that was reachable before its step; the matching is repaired with an augmenting path when a
/// key is collected, and a key that cannot be matched is not collected at that step. Keys are
/// granted directly, so this phase never commits a key to a location.
///
/// The second phase samples the final locations from the valid matchings for that order, with a
/// random walk starting from the first phase's matching. Each step moves a random key to a random
/// location allowed for it, swapping with the key there if that key may take the vacated
/// location. Proposals are symmetric, so the walk tends toward the uniform distribution.
pub fn assign_keys(
    catalog: &LogicCatalog,
    graph: &TraversalGraph,
    inputs: &GenerationInputs,
    scope: &KeyScope,
    initial: &KeyPlacementState,
    rng: &mut impl Rng,
) -> Result<Vec<(ItemLocationIndex, Item)>> {
    let keys = &scope.keys;
    let key_locations = &scope.key_locations;
    // Keys and locations are numbered by their positions in `keys` and `key_locations`.
    let mut allowed = vec![Vec::new(); keys.len()];
    let mut fixed = Vec::new();
    for (location_index, &location_idx) in key_locations.iter().enumerate() {
        fixed.push(scope.fixed_location_dungeons[location_idx.0 as usize].is_some());
        for (key_index, key) in keys.iter().enumerate() {
            if scope.check_allowed(catalog, inputs, key, location_idx) {
                allowed[key_index].push(location_index);
            }
        }
    }
    let exhausted = || {
        anyhow::Error::new(KeyAssignmentExhausted).context(format!(
            "key assignment exhausted {MAX_KEY_ATTEMPTS} attempts"
        ))
    };
    let Some(initial_location_keys) = match_keys(&allowed, &fixed) else {
        return Err(exhausted());
    };

    'attempt: for _ in 0..MAX_KEY_ATTEMPTS {
        let mut state = initial.clone();
        for &(location_idx, item) in &scope.fixed_assignments {
            state.placements[location_idx.0 as usize] = Some(item);
        }
        let mut location_keys = initial_location_keys.clone();
        // The step at which each key is collected, and at which each location is first
        // reachable; `usize::MAX` means not yet. Key `k` may be matched to location `l` when
        // `reached_steps[l] <= steps[k]`.
        let mut steps = vec![usize::MAX; keys.len()];
        let mut reached_steps = vec![usize::MAX; key_locations.len()];
        let mut changes = HashSet::new();
        for step in 0..keys.len() {
            compute_closure(
                catalog,
                graph,
                inputs,
                &mut state.global,
                &mut state.local_states,
                &state.placements,
                Vec::new(),
                std::mem::take(&mut changes),
                |_, _| {},
                &mut (),
            )?;
            for (location_index, &location_idx) in key_locations.iter().enumerate() {
                if reached_steps[location_index] == usize::MAX
                    && state.global.reachable_item_locations[location_idx.0 as usize]
                {
                    reached_steps[location_index] = step;
                }
            }
            // A door that no edge depends on, such as Turtle Rock's Door to Nowhere, gates
            // nothing, so its key may be collected at any time.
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
            let mut candidates = Vec::new();
            for (key_index, key) in keys.iter().enumerate() {
                if steps[key_index] == usize::MAX && key.door_idx.is_none_or(check_door_reached) {
                    candidates.push(key_index);
                }
            }
            candidates.shuffle(rng);
            let mut collected = None;
            for key_index in candidates {
                steps[key_index] = step;
                let location_index = location_keys
                    .iter()
                    .position(|&other| other == Some(key_index))
                    .unwrap();
                if reached_steps[location_index] <= step {
                    collected = Some(key_index);
                    break;
                }
                // Rematch the key. The vacated location may end the path, and so may an empty
                // location unless the vacated one is fixed and must stay filled.
                location_keys[location_index] = None;
                let check_edge = |key_index: usize, location_index: usize| {
                    reached_steps[location_index] <= steps[key_index]
                };
                let check_free = |other: usize| other == location_index || !fixed[location_index];
                let mut visited = vec![false; key_locations.len()];
                if find_augmenting_path(
                    key_index,
                    &allowed,
                    &check_edge,
                    &check_free,
                    &mut visited,
                    &mut location_keys,
                ) {
                    collected = Some(key_index);
                    break;
                }
                location_keys[location_index] = Some(key_index);
                steps[key_index] = usize::MAX;
            }
            let Some(key_index) = collected else {
                continue 'attempt;
            };
            match keys[key_index].item {
                Item::SmallKey(door_id) => {
                    let door_idx = inputs.door_indices[&door_id];
                    state.global.unlocked_doors[door_idx.0 as usize] = true;
                    changes.insert(GlobalDependency::Door(door_idx));
                }
                Item::BigKey(room_id) => {
                    let dungeon_idx = inputs.dungeon_indices[&room_id];
                    state.global.big_keys[dungeon_idx.0 as usize] = true;
                    changes.insert(GlobalDependency::BigKey(dungeon_idx));
                }
                _ => unreachable!(),
            }
        }

        let mut key_matches = vec![0; keys.len()];
        for (location_index, key_index) in location_keys.iter().enumerate() {
            if let Some(key_index) = *key_index {
                key_matches[key_index] = location_index;
            }
        }
        let mut valid = vec![Vec::new(); keys.len()];
        for (key_index, locations) in allowed.iter().enumerate() {
            for &location_index in locations {
                if reached_steps[location_index] <= steps[key_index] {
                    valid[key_index].push(location_index);
                }
            }
        }
        for _ in 0..WALK_STEPS_PER_KEY * keys.len() {
            let key_index = rng.random_range(0..keys.len());
            let to = valid[key_index][rng.random_range(0..valid[key_index].len())];
            let from = key_matches[key_index];
            match location_keys[to] {
                None => {
                    if fixed[from] {
                        continue;
                    }
                    location_keys[from] = None;
                }
                Some(other) => {
                    if reached_steps[from] > steps[other]
                        || !scope.check_allowed(catalog, inputs, &keys[other], key_locations[from])
                    {
                        continue;
                    }
                    location_keys[from] = Some(other);
                    key_matches[other] = from;
                }
            }
            location_keys[to] = Some(key_index);
            key_matches[key_index] = to;
        }

        let mut assignments = scope.fixed_assignments.clone();
        for (key_index, key) in keys.iter().enumerate() {
            assignments.push((key_locations[key_matches[key_index]], key.item));
        }
        return Ok(assignments);
    }
    Err(exhausted())
}

/// Match each key to a distinct allowed location, with every fixed location taking one, and
/// return each location's key.
fn match_keys(allowed: &[Vec<usize>], fixed: &[bool]) -> Option<Vec<Option<usize>>> {
    let mut location_adjacency = vec![Vec::new(); fixed.len()];
    for (key_index, locations) in allowed.iter().enumerate() {
        for &location_index in locations {
            location_adjacency[location_index].push(key_index);
        }
    }
    let check_edge = |_: usize, _: usize| true;
    let check_free = |_: usize| true;
    // Match the fixed locations first. Augmenting paths keep matched vertices matched, so they
    // stay filled while the remaining keys are matched.
    let mut key_locations = vec![None; allowed.len()];
    for (location_index, &is_fixed) in fixed.iter().enumerate() {
        if is_fixed {
            let mut visited = vec![false; allowed.len()];
            if !find_augmenting_path(
                location_index,
                &location_adjacency,
                &check_edge,
                &check_free,
                &mut visited,
                &mut key_locations,
            ) {
                return None;
            }
        }
    }
    let mut location_keys = vec![None; fixed.len()];
    for (key_index, location_index) in key_locations.iter().enumerate() {
        if let Some(location_index) = *location_index {
            location_keys[location_index] = Some(key_index);
        }
    }
    for (key_index, location_index) in key_locations.iter().enumerate() {
        if location_index.is_none() {
            let mut visited = vec![false; fixed.len()];
            if !find_augmenting_path(
                key_index,
                allowed,
                &check_edge,
                &check_free,
                &mut visited,
                &mut location_keys,
            ) {
                return None;
            }
        }
    }
    Some(location_keys)
}

/// Match `from` to a vertex of the other side over the edges `check_edge` accepts, moving earlier
/// matches to other vertices if needed. An unmatched vertex ends the path if `check_free` accepts
/// it. `matches` holds each other-side vertex's partner.
fn find_augmenting_path(
    from: usize,
    adjacency: &[Vec<usize>],
    check_edge: &impl Fn(usize, usize) -> bool,
    check_free: &impl Fn(usize) -> bool,
    visited: &mut [bool],
    matches: &mut [Option<usize>],
) -> bool {
    for &to in &adjacency[from] {
        if visited[to] || !check_edge(from, to) {
            continue;
        }
        visited[to] = true;
        let available = match matches[to] {
            None => check_free(to),
            Some(other) => {
                find_augmenting_path(other, adjacency, check_edge, check_free, visited, matches)
            }
        };
        if available {
            matches[to] = Some(from);
            return true;
        }
    }
    false
}
