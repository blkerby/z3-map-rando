//! Replay a saved seed's logical traversal to group its item locations into spheres or into its
//! progression steps, and trace routes to them and to the progress they depend on.

use crate::{
    graph::{TraversalEdgeIndex, TraversalGraph, build_graph},
    inputs::{GenerationInputs, SkillInputs, prepare_skill_inputs, prepare_spoiler_inputs},
    interpreter::{GlobalDiscoveries, Interpreter, check_skill_difference},
    local_state_reducer::LocalStateReducer,
    map::{build_connections, create_room_placement},
    progression::{GOAL_FLAG, check_discovered, check_hint_fixed},
    state::{GlobalDependency, GlobalState, HealthState, LocalState, RefillFlags},
    traversal::compute_closure,
};
use anyhow::{Context, Result, bail};
use common_types::{FAIRY_UPGRADE_LOCATIONS, Item, ItemLocationId};
use hashbrown::HashSet;
use logic_catalog::{
    Connection, DoorIndex, Effect, FlagIndex, ItemLocationIndex, LockKind, LogicCatalog,
    OcarinaState, VertexIndex,
};
use seed_data::{GenerationSettings, SeedData, SkillSettings, WorldLayout};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap},
};

/// Refills whose sources are route targets. A step that several bottle contents would do for is
/// attributed to an earlier one here, so to a Blue Potion only if no other content would do.
pub const REFILLS: [GlobalDependency; 7] = [
    GlobalDependency::Magic,
    GlobalDependency::Bombs,
    GlobalDependency::Arrows,
    GlobalDependency::RedPotion,
    GlobalDependency::GreenPotion,
    GlobalDependency::Fairy,
    GlobalDependency::BluePotion,
];

/// Cost of a step of the easiest difficulty tier in a route search, before any resources it uses.
const STEP_COST: u32 = 100;
/// How many times as much a step costs as one a difficulty tier easier.
const DIFFICULTY_COST_BASE: u32 = 4;
/// Cost of each eighth of a heart lost.
const HEALTH_COST: u32 = 1;
/// Cost of each base magic point used; a full meter holds 128.
const MAGIC_COST: u32 = 1;
const BOMB_COST: u32 = 5;
const ARROW_COST: u32 = 3;
/// Cost of each bottle used. It is higher because a route cannot refill bottles.
const BOTTLE_COST: u32 = 100;

/// How a replay groups item locations into rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpoilerGrouping {
    /// The seed's progression steps, which list only needed items.
    Progression,
    /// Spheres in which Small Keys, Big Keys, and prizes take effect within the sphere that
    /// collects them.
    CollapsedSpheres,
    /// Classic spheres.
    Spheres,
}

pub struct SpoilerReplay {
    /// Item locations of each row: those first collectible in each sphere, in catalog order, or
    /// the seed's progression steps.
    pub rows: Vec<Vec<ItemLocationIndex>>,
    /// Item locations that the current logic never reaches.
    pub unreachable: Vec<ItemLocationIndex>,
    /// The flag of defeating Ganon, whose route shows the way to the goal.
    pub goal_flag: FlagIndex,
    /// The row in which Ganon can first be defeated, which may be one past the last row, and is
    /// always so for progression steps; None if never.
    pub goal_row: Option<usize>,
    /// For sphere groupings, the first row at whose start each flag is set, indexed by
    /// `FlagIndex`, which may be one past the last row; None if never, and for progression
    /// steps, which hold only needed items.
    pub flag_rows: Vec<Option<usize>>,
    /// Likewise, the first row at whose start the Ocarina is activated.
    pub ocarina_row: Option<usize>,
    /// Likewise, the first row at whose start each refill has a source, indexed as `REFILLS`.
    pub refill_rows: [Option<usize>; REFILLS.len()],
    /// The seed's item at each location, indexed by `ItemLocationIndex`.
    pub items: Vec<Option<Item>>,
    /// The seed's progression steps.
    pub progression: Vec<Vec<ItemLocationIndex>>,
    /// Whether the progression analysis for hints fixed each location's item, indexed by
    /// `ItemLocationIndex`.
    fixed: Vec<bool>,
    /// The seed's room connections, indexed by `TraversalEdgeOrigin::Connection`.
    pub connections: Vec<Connection>,
    pub graph: TraversalGraph,
    inputs: GenerationInputs,
    /// Skill settings of each difficulty, easiest first.
    skill_presets: Vec<SkillSettings>,
    /// The replay's skill settings limited to each of `skill_presets`, then in full.
    skill_tiers: Vec<SkillInputs>,
    /// Global state at each closure fixpoint that first reaches item locations or starts a
    /// progression step: the items of all earlier rows and, when collapsing, the keys and prizes
    /// of earlier steps of the same sphere, with every discovery they allow.
    location_states: Vec<GlobalState>,
    /// Index into `location_states` for each item location, indexed by `ItemLocationIndex`: the
    /// start of its progression step if it is in one, and otherwise where it is first reached;
    /// None for a location never reached.
    location_state_indices: Vec<Option<usize>>,
    /// Global state of each wave that first discovers a flag, door, Ocarina activation, or refill:
    /// the progress of earlier waves, without the discovery or anything depending on it.
    discovery_states: Vec<GlobalState>,
    /// Index into `discovery_states` for each flag, indexed by `FlagIndex`; None for a flag
    /// never discovered, including one set from the start.
    flag_discoveries: Vec<Option<usize>>,
    /// Index into `discovery_states` for each door, indexed by `DoorIndex`; None for a door
    /// never discovered, including one unlocked by a Small Key.
    door_discoveries: Vec<Option<usize>>,
    ocarina_discovery: Option<usize>,
    /// Index into `discovery_states` for each refill, indexed as `REFILLS`; None for a refill
    /// never discovered.
    refill_discoveries: [Option<usize>; REFILLS.len()],
}

/// What a route leads to: collecting an item location, or a permanent discovery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteTarget {
    ItemLocation(ItemLocationIndex),
    Flag(FlagIndex),
    Door(DoorIndex),
    Ocarina,
    /// The first source of a refill, by its index in `REFILLS`.
    Refill(usize),
}

/// A route position: the edge taken to reach a vertex, and the local state on arrival.
#[derive(Clone)]
pub struct RouteStep {
    /// None for the route's start.
    pub edge: Option<TraversalEdgeIndex>,
    pub vertex_idx: VertexIndex,
    pub state: LocalState,
    /// Difficulty of the skills used for the step: an index into the skill presets that the
    /// replay was given, or their number if the step needs skills beyond them.
    pub tier: usize,
    /// Refills that the step depends on having a source for, by their indices in `REFILLS`.
    pub refills: Vec<usize>,
}

/// A search entry, linked to the entry it was reached from.
struct RouteEntry {
    step: RouteStep,
    parent_entry_idx: Option<usize>,
}

/// Replay the seed against the current logic catalog and the supplied settings, grouping its
/// item locations into rows as `grouping` selects. Sphere 1 holds the locations collectible with
/// the starting inventory, and each later sphere holds the locations newly collectible with the
/// items of all earlier spheres. Progression steps collect only the items of earlier steps and
/// the items the progression analysis for hints fixed, wherever reached. `skill_presets` holds the
/// skill settings of each difficulty, easiest first, by which routes weigh their steps.
pub fn replay_spoiler(
    catalog: &LogicCatalog,
    seed: &SeedData,
    settings: &GenerationSettings,
    skill_presets: Vec<SkillSettings>,
    grouping: SpoilerGrouping,
) -> Result<SpoilerReplay> {
    let inputs = prepare_spoiler_inputs(catalog, settings)?;

    let mut catalog_rooms = BTreeMap::new();
    for room in &catalog.rooms {
        if let Some(room_id) = room.room_id {
            catalog_rooms.insert(room_id, room);
        }
    }
    let mut location_indices = BTreeMap::new();
    for (index, location) in catalog.item_locations.iter().enumerate() {
        location_indices.insert(location.id, ItemLocationIndex(index as u32));
    }

    let mut rooms = Vec::new();
    let mut seed_placements = vec![None; catalog.item_locations.len()];
    for room in &seed.rooms {
        if let (Some([x, y]), Some(theme)) = (room.position, &room.theme) {
            let catalog_room = catalog_rooms.get(&room.room_id).with_context(|| {
                format!("seed room {:?} is not in the logic catalog", room.room_id)
            })?;
            rooms.push(create_room_placement(catalog_room, y * 8 + x, theme));
        }
        for placement in &room.items {
            let id = ItemLocationId {
                room_id: room.room_id,
                item_id: placement.item_id,
            };
            let Some(&index) = location_indices.get(&id) else {
                bail!("seed item location {id:?} is not in the logic catalog");
            };
            if let Item::SmallKey(door_id) = placement.item
                && !inputs.door_indices.contains_key(&door_id)
            {
                bail!("seed Small Key door {door_id:?} is not in the logic catalog");
            }
            seed_placements[index.0 as usize] = Some(placement.item);
        }
    }
    let mut fixed = Vec::new();
    for (index, &item) in seed_placements.iter().enumerate() {
        let location_idx = ItemLocationIndex(index as u32);
        fixed.push(item.is_some_and(|item| check_hint_fixed(catalog, &inputs, location_idx, item)));
    }
    let mut progression = Vec::new();
    for step in &seed.progression {
        let mut locations = Vec::new();
        for id in step {
            let Some(&index) = location_indices.get(id) else {
                bail!("seed progression location {id:?} is not in the logic catalog");
            };
            locations.push(index);
        }
        progression.push(locations);
    }
    let layout = WorldLayout {
        vanilla: seed.vanilla_map,
        rooms,
        borders: seed.borders.clone(),
    };
    let connections = build_connections(catalog, &layout);
    let mut graph = build_graph(catalog, &connections, &inputs.endgame);
    let mut fairy_items = Vec::new();
    for (index, location) in catalog.item_locations.iter().enumerate() {
        if FAIRY_UPGRADE_LOCATIONS.contains(&location.id)
            && let Some(item) = seed_placements[index]
        {
            fairy_items.push((ItemLocationIndex(index as u32), item));
        }
    }
    graph.apply_fairy_upgrades(catalog, &fairy_items);
    let mut goal_flag = None;
    for (index, flag) in catalog.flags.iter().enumerate() {
        if flag == GOAL_FLAG {
            goal_flag = Some(FlagIndex(index as u32));
        }
    }
    let goal_flag = goal_flag.context("goal flag is not in the logic catalog")?;
    let mut replay = SpoilerReplay {
        rows: Vec::new(),
        unreachable: Vec::new(),
        goal_flag,
        goal_row: None,
        flag_rows: Vec::new(),
        ocarina_row: None,
        refill_rows: [None; REFILLS.len()],
        items: seed_placements,
        progression,
        fixed,
        connections,
        graph,
        inputs,
        skill_presets,
        skill_tiers: Vec::new(),
        location_states: Vec::new(),
        location_state_indices: Vec::new(),
        discovery_states: Vec::new(),
        flag_discoveries: Vec::new(),
        door_discoveries: Vec::new(),
        ocarina_discovery: None,
        refill_discoveries: [None; REFILLS.len()],
    };
    replay.run_replay(catalog, &settings.skill, grouping)?;
    Ok(replay)
}

impl SpoilerReplay {
    /// Recompute rows and discovery states under new settings or grouping, reusing the seed's
    /// graph and placements.
    pub fn replay(
        &mut self,
        catalog: &LogicCatalog,
        settings: &GenerationSettings,
        grouping: SpoilerGrouping,
    ) -> Result<()> {
        self.inputs = prepare_spoiler_inputs(catalog, settings)?;
        self.run_replay(catalog, &settings.skill, grouping)
    }

    fn run_replay(
        &mut self,
        catalog: &LogicCatalog,
        skill_settings: &SkillSettings,
        grouping: SpoilerGrouping,
    ) -> Result<()> {
        self.skill_tiers.clear();
        for preset in &self.skill_presets {
            let mut tier = skill_settings.clone();
            for (tech_id, level) in &mut tier.proficiencies {
                if let Some(&limit) = preset.proficiencies.get(tech_id) {
                    *level = (*level).min(limit);
                }
            }
            for (tech_id, enabled) in &mut tier.tech {
                *enabled &= preset.tech.get(tech_id) == Some(&true);
            }
            for (room_id, notables) in &mut tier.notables {
                let limits = preset.notables.get(room_id);
                for (notable_id, enabled) in notables {
                    *enabled &= limits.and_then(|limits| limits.get(notable_id)) == Some(&true);
                }
            }
            self.skill_tiers.push(prepare_skill_inputs(catalog, &tier)?);
        }
        self.skill_tiers
            .push(prepare_skill_inputs(catalog, skill_settings)?);

        // Each closure collects only the placements of earlier rows, so the locations it newly
        // reaches are first collectible in the next row. Traversal state carries over, so each
        // closure only revisits edges affected by the newly collected items.
        let mut global = GlobalState::initialize(catalog, &self.inputs);
        let mut local_states = vec![LocalStateReducer::default(); self.graph.outgoing.len()];
        local_states[self.graph.start_vertex_idx.0 as usize].insert(LocalState::initialize());
        let mut placements = vec![None; catalog.item_locations.len()];
        if grouping == SpoilerGrouping::Progression {
            // As in the progression analysis, fixed items are collected wherever reached.
            for (index, &item) in self.items.iter().enumerate() {
                if self.fixed[index] {
                    placements[index] = item;
                }
            }
        }
        let mut discovery_states = Vec::new();
        let mut flag_discoveries = vec![None; catalog.flags.len()];
        let mut door_discoveries = vec![None; catalog.doors.len()];
        let mut ocarina_discovery = None;
        let mut refill_discoveries = [None; REFILLS.len()];
        // Discoveries are filtered against the wave's global state, so each is reported once.
        let mut record_wave = |global: &GlobalState, discoveries: &GlobalDiscoveries| {
            let state_idx = discovery_states.len();
            let mut found = false;
            for &discovery in discoveries.keys() {
                match discovery {
                    GlobalDependency::Flag(idx) => {
                        flag_discoveries[idx.0 as usize] = Some(state_idx);
                    }
                    GlobalDependency::Door(idx) => {
                        door_discoveries[idx.0 as usize] = Some(state_idx);
                    }
                    GlobalDependency::Ocarina => ocarina_discovery = Some(state_idx),
                    _ => {
                        let Some(refill) = REFILLS.iter().position(|&refill| refill == discovery)
                        else {
                            continue;
                        };
                        refill_discoveries[refill] = Some(state_idx);
                    }
                }
                found = true;
            }
            if found {
                discovery_states.push(global.clone());
            }
        };
        compute_closure(
            catalog,
            &self.graph,
            &self.inputs,
            &mut global,
            &mut local_states,
            &placements,
            vec![self.graph.start_vertex_idx],
            HashSet::new(),
            &mut record_wave,
            &mut (),
        )?;
        let mut assigned = vec![false; catalog.item_locations.len()];
        let mut location_states = Vec::new();
        let mut location_state_indices = vec![None; catalog.item_locations.len()];
        let goal_flag = self.goal_flag.0 as usize;
        let mut goal_row = None;
        let mut flag_rows = vec![None; catalog.flags.len()];
        let mut ocarina_row = None;
        let mut refill_rows = [None; REFILLS.len()];
        let rows = if grouping == SpoilerGrouping::Progression {
            // Stage s holds the locations newly reachable with the items of steps before s.
            for stage in 0..=self.progression.len() {
                let state_idx = location_states.len();
                location_states.push(global.clone());
                for index in 0..catalog.item_locations.len() {
                    if global.reachable_item_locations[index] && !assigned[index] {
                        assigned[index] = true;
                        location_state_indices[index] = Some(state_idx);
                    }
                }
                if stage == self.progression.len() {
                    // Defeating Ganon follows the last step, as the fortune tellers' hints do.
                    if global.flags[goal_flag] {
                        goal_row = Some(stage);
                    }
                    break;
                }
                for &location_idx in &self.progression[stage] {
                    let index = location_idx.0 as usize;
                    // Routes to the items of a step all start from the beginning of the step, even
                    // to those reached earlier.
                    if assigned[index] {
                        location_state_indices[index] = Some(state_idx);
                    }
                    placements[index] = self.items[index];
                }
                compute_closure(
                    catalog,
                    &self.graph,
                    &self.inputs,
                    &mut global,
                    &mut local_states,
                    &placements,
                    Vec::new(),
                    HashSet::new(),
                    &mut record_wave,
                    &mut (),
                )?;
            }
            self.progression.clone()
        } else {
            let mut spheres = Vec::new();
            loop {
                // A sphere is built in steps. When collapsing, each step after the first collects
                // the keys and prizes found by earlier steps of the sphere; other items wait for
                // the next sphere.
                let mut sphere = Vec::new();
                let mut deferred = Vec::new();
                loop {
                    for (flag, row) in flag_rows.iter_mut().enumerate() {
                        if row.is_none() && global.flags[flag] {
                            *row = Some(spheres.len());
                        }
                    }
                    if ocarina_row.is_none() && global.ocarina == OcarinaState::Active {
                        ocarina_row = Some(spheres.len());
                    }
                    for (refill, row) in refill_rows.iter_mut().enumerate() {
                        if row.is_none() && check_discovered(&global, REFILLS[refill]) {
                            *row = Some(spheres.len());
                        }
                    }
                    let state_idx = location_states.len();
                    let mut found = false;
                    let mut found_unlock = false;
                    for index in 0..catalog.item_locations.len() {
                        if global.reachable_item_locations[index] && !assigned[index] {
                            assigned[index] = true;
                            found = true;
                            location_state_indices[index] = Some(state_idx);
                            sphere.push(ItemLocationIndex(index as u32));
                            let unlock = matches!(
                                self.items[index],
                                Some(
                                    Item::SmallKey(_)
                                        | Item::BigKey(_)
                                        | Item::PendantOfCourage
                                        | Item::PendantOfWisdom
                                        | Item::PendantOfPower
                                        | Item::Crystal1
                                        | Item::Crystal2
                                        | Item::Crystal3
                                        | Item::Crystal4
                                        | Item::Crystal5
                                        | Item::Crystal6
                                        | Item::Crystal7
                                )
                            );
                            if grouping == SpoilerGrouping::CollapsedSpheres && unlock {
                                placements[index] = self.items[index];
                                found_unlock = true;
                            } else {
                                deferred.push(index);
                            }
                        }
                    }
                    if found {
                        location_states.push(global.clone());
                    }
                    if !found_unlock {
                        break;
                    }
                    compute_closure(
                        catalog,
                        &self.graph,
                        &self.inputs,
                        &mut global,
                        &mut local_states,
                        &placements,
                        Vec::new(),
                        HashSet::new(),
                        &mut record_wave,
                        &mut (),
                    )?;
                }
                if sphere.is_empty() {
                    break;
                }
                for index in deferred {
                    placements[index] = self.items[index];
                }
                sphere.sort();
                spheres.push(sphere);
                compute_closure(
                    catalog,
                    &self.graph,
                    &self.inputs,
                    &mut global,
                    &mut local_states,
                    &placements,
                    Vec::new(),
                    HashSet::new(),
                    &mut record_wave,
                    &mut (),
                )?;
            }
            goal_row = flag_rows[goal_flag];
            spheres
        };
        let mut unreachable = Vec::new();
        for (index, &assigned) in assigned.iter().enumerate() {
            if !assigned {
                unreachable.push(ItemLocationIndex(index as u32));
            }
        }
        self.rows = rows;
        self.goal_row = goal_row;
        self.flag_rows = flag_rows;
        self.ocarina_row = ocarina_row;
        self.refill_rows = refill_rows;
        self.unreachable = unreachable;
        self.location_states = location_states;
        self.location_state_indices = location_state_indices;
        self.discovery_states = discovery_states;
        self.flag_discoveries = flag_discoveries;
        self.door_discoveries = door_discoveries;
        self.ocarina_discovery = ocarina_discovery;
        self.refill_discoveries = refill_discoveries;
        Ok(())
    }

    /// Resolve a door to what unlocks it: the location of a Small Key door's key or a Big Key
    /// door's dungeon Big Key, or otherwise the door itself. Return None for a key not placed.
    pub fn resolve_door(&self, catalog: &LogicCatalog, door_idx: DoorIndex) -> Option<RouteTarget> {
        let door = catalog.door(door_idx);
        if !matches!(door.lock, LockKind::SmallKey | LockKind::BigKey) {
            return Some(RouteTarget::Door(door_idx));
        }
        for (index, item) in self.items.iter().enumerate() {
            let unlocks = match (door.lock, item) {
                (LockKind::SmallKey, Some(Item::SmallKey(door_id))) => {
                    self.inputs.door_indices[door_id] == door_idx
                }
                (LockKind::BigKey, Some(Item::BigKey(room_id))) => {
                    Some(self.inputs.dungeon_indices[room_id])
                        == catalog.room(door.room_idx).dungeon_idx
                }
                _ => false,
            };
            if unlocks {
                return Some(RouteTarget::ItemLocation(ItemLocationIndex(index as u32)));
            }
        }
        None
    }

    /// Return the fixed global state for routing to a target: the state recorded for an item
    /// location in `location_state_indices`, or the state of the wave first discovering a flag, door,
    /// Ocarina activation, or refill.
    /// Return None for a target the replay never reaches or discovers.
    pub fn get_route_state(&self, target: RouteTarget) -> Option<&GlobalState> {
        let state_idx = match target {
            RouteTarget::ItemLocation(idx) => {
                let state_idx = self.location_state_indices[idx.0 as usize]?;
                return Some(&self.location_states[state_idx]);
            }
            RouteTarget::Flag(idx) => self.flag_discoveries[idx.0 as usize],
            RouteTarget::Door(idx) => self.door_discoveries[idx.0 as usize],
            RouteTarget::Ocarina => self.ocarina_discovery,
            RouteTarget::Refill(refill) => self.refill_discoveries[refill],
        };
        Some(&self.discovery_states[state_idx?])
    }

    /// Find the refills that a step depends on having a source for, as indices in `REFILLS`:
    /// those without which its edge no longer leads from its source state to its state with the
    /// skills used for it.
    fn find_used_refills(
        &self,
        catalog: &LogicCatalog,
        skill: &SkillInputs,
        global: &GlobalState,
        from_state: &LocalState,
        edge_idx: TraversalEdgeIndex,
        to_state: &LocalState,
    ) -> Vec<usize> {
        let mut used = [false; REFILLS.len()];
        for (refill, used) in used.iter_mut().enumerate() {
            *used = check_discovered(global, REFILLS[refill]);
        }
        let mut reduced = global.clone();
        let mut result = Vec::new();
        // Drop each refill in turn, for good if the step does without it.
        for refill in (0..REFILLS.len()).rev() {
            if !used[refill] {
                continue;
            }
            used[refill] = false;
            reduced.refills = RefillFlags::default();
            for (other, &used) in used.iter().enumerate() {
                if used {
                    reduced.apply_discovery(REFILLS[other]);
                }
            }
            reduced.update_usable_capacities();
            let mut sources = LocalStateReducer::default();
            sources.insert(from_state.clone());
            let mut outputs = LocalStateReducer::default();
            let interpreter = Interpreter {
                catalog,
                skill,
                global: &reduced,
            };
            interpreter.evaluate_edge(
                edge_idx,
                &self.graph.outgoing[edge_idx.from_vertex_idx.0 as usize][edge_idx.outgoing_idx],
                sources,
                &mut GlobalDiscoveries::default(),
                &mut outputs,
                &mut (),
            );
            if !outputs.get_states().contains(to_state) {
                used[refill] = true;
                result.push(refill);
            }
        }
        result.reverse();
        result
    }

    /// Trace a minimum-cost route from the start to an edge that collects, sets, or provides the
    /// target, with the target's route state held fixed. Each edge costs
    /// `STEP_COST`, times `DIFFICULTY_COST_BASE` for each difficulty tier of the skills used for
    /// it, plus the cost of the resources it uses.
    /// Return None for a target without a route state, or if the search's state pruning loses
    /// every route.
    pub fn trace_route(
        &self,
        catalog: &LogicCatalog,
        target: RouteTarget,
    ) -> Option<Vec<RouteStep>> {
        let global = self.get_route_state(target)?;
        // The global state already holds everything the route may use, so discoveries only show
        // whether an edge provides a target refill.
        let mut discoveries = GlobalDiscoveries::default();

        // Per-vertex reducers admit the states worth expanding, as in normal traversal, while
        // the entries keep each state's predecessor. States are admitted as they are popped, so
        // in order of cost. Popping an entry that reaches the target ends the search, whether or
        // not its state would be admitted.
        let mut reducers = vec![LocalStateReducer::default(); self.graph.outgoing.len()];
        let start = RouteStep {
            edge: None,
            vertex_idx: self.graph.start_vertex_idx,
            state: LocalState::initialize(),
            tier: 0,
            refills: Vec::new(),
        };
        let mut entries = vec![RouteEntry {
            step: start,
            parent_entry_idx: None,
        }];
        let mut queue = BinaryHeap::new();
        queue.push(Reverse((0_u32, 0_usize, false)));
        while let Some(Reverse((cost, entry_idx, reached))) = queue.pop() {
            if reached {
                let mut route = Vec::new();
                let mut next_entry_idx = Some(entry_idx);
                while let Some(idx) = next_entry_idx {
                    let mut step = entries[idx].step.clone();
                    let skill = &self.skill_tiers[step.tier];
                    next_entry_idx = entries[idx].parent_entry_idx;
                    if let (Some(edge_idx), Some(parent_idx)) = (step.edge, next_entry_idx) {
                        step.refills = self.find_used_refills(
                            catalog,
                            skill,
                            global,
                            &entries[parent_idx].step.state,
                            edge_idx,
                            &step.state,
                        );
                    }
                    route.push(step);
                }
                route.reverse();
                return Some(route);
            }
            let vertex_idx = entries[entry_idx].step.vertex_idx;
            let from_state = entries[entry_idx].step.state.clone();
            if !reducers[vertex_idx.0 as usize].insert(from_state.clone()) {
                continue;
            }
            for (outgoing_idx, edge) in self.graph.outgoing[vertex_idx.0 as usize]
                .iter()
                .enumerate()
            {
                for (tier, skill) in self.skill_tiers.iter().enumerate() {
                    // Skills that the edge does not read would only repeat the easier tier's
                    // states. Others may lead to more states, such as ones with less damage.
                    if tier > 0
                        && !check_skill_difference(
                            &edge.edge.requirement,
                            &self.skill_tiers[tier - 1],
                            skill,
                        )
                    {
                        continue;
                    }
                    let interpreter = Interpreter {
                        catalog,
                        skill,
                        global,
                    };
                    let mut sources = LocalStateReducer::default();
                    sources.insert(from_state.clone());
                    let mut outputs = LocalStateReducer::default();
                    discoveries.clear();
                    interpreter.evaluate_edge(
                        TraversalEdgeIndex {
                            from_vertex_idx: vertex_idx,
                            outgoing_idx,
                        },
                        edge,
                        sources,
                        &mut discoveries,
                        &mut outputs,
                        &mut (),
                    );
                    let mut reaches = matches!(target, RouteTarget::Refill(refill)
                        if discoveries.contains_key(&REFILLS[refill]));
                    for effect in &edge.edge.effects {
                        reaches |= match (*effect, target) {
                            (Effect::CollectItem(idx), RouteTarget::ItemLocation(target_idx)) => {
                                idx == target_idx
                            }
                            (Effect::SetFlag(idx), RouteTarget::Flag(target_idx)) => {
                                idx == target_idx
                            }
                            (Effect::OpenDoor(idx), RouteTarget::Door(target_idx)) => {
                                idx == target_idx
                            }
                            (Effect::ActivateOcarina, RouteTarget::Ocarina) => true,
                            _ => false,
                        };
                    }
                    for state in outputs.into_states() {
                        // Only further usage is charged: a potion's recovery is no refund, and
                        // health is not comparable across a Fairy revival or dungeon death.
                        let health_lost = match (from_state.health, state.health) {
                            (HealthState::Consumed(from), HealthState::Consumed(to)) => {
                                to.saturating_sub(from)
                            }
                            (HealthState::Remaining(from), HealthState::Remaining(to)) => {
                                from.saturating_sub(to)
                            }
                            _ => 0,
                        };
                        let magic_used = state.magic_used.saturating_sub(from_state.magic_used);
                        let bombs_used = state.bombs_used.saturating_sub(from_state.bombs_used);
                        let arrows_used = state.arrows_used.saturating_sub(from_state.arrows_used);
                        let bottles_used = state.bottles_used - from_state.bottles_used;
                        let step_cost = STEP_COST * DIFFICULTY_COST_BASE.pow(tier as u32)
                            + HEALTH_COST * u32::from(health_lost)
                            + MAGIC_COST * u32::from(magic_used)
                            + BOMB_COST * u32::from(bombs_used)
                            + ARROW_COST * u32::from(arrows_used)
                            + BOTTLE_COST * u32::from(bottles_used);
                        entries.push(RouteEntry {
                            step: RouteStep {
                                edge: Some(TraversalEdgeIndex {
                                    from_vertex_idx: vertex_idx,
                                    outgoing_idx,
                                }),
                                vertex_idx: edge.edge.to_vertex_idx,
                                state,
                                tier,
                                refills: Vec::new(),
                            },
                            parent_entry_idx: Some(entry_idx),
                        });
                        queue.push(Reverse((cost + step_cost, entries.len() - 1, reaches)));
                    }
                }
            }
        }
        None
    }
}
