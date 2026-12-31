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
use seed_data::{DungeonItemPlacement, KeyRestriction};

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
    /// Start with full non-key inventory. For key assignment, collect prizes and fixed keys
    /// at their locations. For map discovery, start with all prizes.
    fn initialize(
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
                for &(location_idx, item) in prizes.iter().chain(&inputs.fixed_keys) {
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
}

/// Movable keys shared by initial placement and later progression adjustments.
pub struct KeyScope {
    keys: Vec<Key>,
}

impl KeyScope {
    pub fn new(inputs: &GenerationInputs) -> Self {
        let mut keys = Vec::new();
        for (index, dungeon) in inputs.dungeons.iter().enumerate() {
            for &door in &dungeon.small_key_doors {
                keys.push(Key {
                    item: Item::SmallKey(door),
                    dungeon_idx: index,
                    door_idx: Some(inputs.door_indices[&door]),
                });
            }
            if dungeon.has_movable_big_key {
                keys.push(Key {
                    item: Item::BigKey(dungeon.room_id),
                    dungeon_idx: index,
                    door_idx: None,
                });
            }
        }
        Self { keys }
    }

    fn check_allowed(
        &self,
        catalog: &LogicCatalog,
        inputs: &GenerationInputs,
        key: &Key,
        location_idx: ItemLocationIndex,
    ) -> bool {
        let rules = inputs.dungeon_items;
        let location = catalog.item_location(location_idx);
        let setting = match key.item {
            Item::SmallKey(_) => rules.small_keys,
            Item::BigKey(_) => rules.big_keys,
            _ => unreachable!(),
        };
        let room = catalog.room(catalog.vertex(location.vertex_idx).room_idx);
        let same_dungeon = room.dungeon_idx == Some(DungeonIndex(key.dungeon_idx as u32));
        let allowed = match setting {
            DungeonItemPlacement::Dungeon => same_dungeon,
            DungeonItemPlacement::Overworld if room.dungeon_idx.is_some() => same_dungeon,
            DungeonItemPlacement::Overworld | DungeonItemPlacement::World => {
                let dungeon = catalog.dungeons[key.dungeon_idx];
                Some(inputs.get_location_world(catalog, location_idx))
                    == inputs.interior_worlds[dungeon.0 as usize]
            }
            DungeonItemPlacement::Anywhere => true,
        };
        if !allowed || !same_dungeon || rules.key_restriction == KeyRestriction::Unconstrained {
            return allowed;
        }
        if let Item::SmallKey(door) = key.item
            && let (Some(bad), Some(area)) =
                (catalog.key_bad_sub_areas.get(&door), &location.sub_area)
            && bad.contains(area)
        {
            return false;
        }
        if rules.key_restriction == KeyRestriction::Moderate {
            return true;
        }
        let areas = match key.item {
            Item::SmallKey(_) if location.pickup_type == PickupType::BigChest => return false,
            Item::SmallKey(door) => catalog.key_friendly_sub_areas.get(&door),
            Item::BigKey(room_id) => catalog.big_key_friendly_sub_areas.get(&room_id),
            _ => unreachable!(),
        };
        let Some(areas) = areas else {
            return true;
        };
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
/// each movable key a distinct allowed location.
///
/// The first phase chooses the order in which keys are collected, starting from the closure
/// in which prizes and fixed keys are collected at their placed locations. Each step collects a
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
    prizes: &[(ItemLocationIndex, Item)],
    rng: &mut impl Rng,
) -> Result<Vec<(ItemLocationIndex, Item)>> {
    let initial = KeyPlacementState::initialize(catalog, graph, inputs, Some(prizes))?;
    let key_locations = &inputs.ordinary_locations;
    let keys = &scope.keys;
    let mut allowed = vec![Vec::new(); keys.len()];
    for (location_index, &location_idx) in key_locations.iter().enumerate() {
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
    let mut initial_matches = vec![None; key_locations.len()];
    for key_index in 0..keys.len() {
        let mut visited = vec![false; key_locations.len()];
        if !find_augmenting_path(
            key_index,
            &allowed,
            &|_, _| true,
            &mut visited,
            &mut initial_matches,
        ) {
            return Err(exhausted());
        }
    }

    'attempt: for _ in 0..MAX_KEY_ATTEMPTS {
        let mut location_keys = initial_matches.clone();
        let mut state = initial.clone();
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
                // Rematch the key to a location reachable by its collection step.
                location_keys[location_index] = None;
                let check_edge = |key_index: usize, location_index: usize| {
                    reached_steps[location_index] <= steps[key_index]
                };
                let mut visited = vec![false; key_locations.len()];
                if find_augmenting_path(
                    key_index,
                    &allowed,
                    &check_edge,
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
                None => location_keys[from] = None,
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

        let mut assignments = inputs.fixed_keys.clone();
        for (key_index, key) in keys.iter().enumerate() {
            assignments.push((key_locations[key_matches[key_index]], key.item));
        }
        return Ok(assignments);
    }
    Err(exhausted())
}

/// Match a key to an allowed location, moving earlier matches to other locations as needed.
fn find_augmenting_path(
    from: usize,
    adjacency: &[Vec<usize>],
    check_edge: &impl Fn(usize, usize) -> bool,
    visited: &mut [bool],
    matches: &mut [Option<usize>],
) -> bool {
    for &to in &adjacency[from] {
        if visited[to] || !check_edge(from, to) {
            continue;
        }
        visited[to] = true;
        let available = match matches[to] {
            None => true,
            Some(other) => find_augmenting_path(other, adjacency, check_edge, visited, matches),
        };
        if available {
            matches[to] = Some(from);
            return true;
        }
    }
    false
}
