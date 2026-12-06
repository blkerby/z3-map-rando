//! Progression analysis: the placed items needed to reach the goal, each assigned to the latest
//! step at which it can be collected. See docs/generation/progression.md.

use crate::{
    graph::TraversalGraph,
    inputs::GenerationInputs,
    local_state_reducer::LocalStateReducer,
    state::{GlobalDependency, GlobalState, LocalState},
    traversal::compute_closure,
};
use anyhow::{Context, Result, bail};
use common_types::{Item, SourceRoomId};
use hashbrown::HashSet;
use logic_catalog::{ItemLocationIndex, LogicCatalog, VertexIndex, VertexOrigin};
use rand::{Rng, seq::SliceRandom};

/// The goal is defeating Agahnim 2 in Ganon's Tower while owning the Master Sword. This is a
/// temporary stand-in for collecting the Triforce: the source data does not yet model the Ganon
/// fight or open the Pyramid, so the Master Sword is the only fight requirement checked.
const GOAL_ROOM_ID: SourceRoomId = SourceRoomId(140);
const GOAL_NODE_ID: u32 = 60;
const GOAL_SWORD_LEVEL: u8 = 2;

/// Traversal state at the start of a step: after the closure that collects the items of all
/// earlier steps.
#[derive(Clone)]
struct StepState {
    global: GlobalState,
    local_states: Vec<LocalStateReducer>,
    placements: Vec<Option<Item>>,
}

/// The outcome of trying to move items to the next step.
enum Trial {
    /// The state at the start of the next step, with the moving items left uncollected.
    Passed(Box<StepState>),
    /// The next step's locations that were missed; empty if only the goal was missed.
    Missed(Vec<usize>),
}

struct Analysis<'a> {
    catalog: &'a LogicCatalog,
    graph: &'a TraversalGraph,
    inputs: &'a GenerationInputs,
    items: &'a [Item],
    goal_step: usize,
    goal_vertex_idx: VertexIndex,
    /// Needed-item candidates, lowest priority first, with items of one kind adjacent.
    order: Vec<usize>,
}

/// Return the needed item locations grouped by step, in collection order, with empty steps
/// omitted. Within a step, locations are ordered by item, then by catalog order.
///
/// Steps start as classic spheres of the complete placement, up to the sphere at which the goal
/// becomes reachable. Items with no logical effect, and items first reached at or after that
/// sphere, are not needed. Forward sweeps then move items to later steps until a sweep moves
/// nothing, so that no single item can be moved later; an item moved past the last step before
/// the goal is not needed.
pub fn analyze_progression(
    catalog: &LogicCatalog,
    graph: &TraversalGraph,
    inputs: &GenerationInputs,
    items: &[Item],
    rng: &mut impl Rng,
) -> Result<Vec<Vec<ItemLocationIndex>>> {
    let mut goal_vertex_idx = None;
    for (index, metadata) in catalog.vertex_metadata.iter().enumerate() {
        let room = &catalog.rooms[catalog.vertices[index].room_idx.0 as usize];
        if matches!(metadata.origin, VertexOrigin::Node)
            && room.room_id == Some(GOAL_ROOM_ID)
            && room.nodes[metadata.node_idx.0 as usize].node_id == GOAL_NODE_ID
        {
            goal_vertex_idx = Some(VertexIndex(index as u32));
        }
    }
    let goal_vertex_idx = goal_vertex_idx.context("goal vertex is not in the logic catalog")?;
    let mut analysis = Analysis {
        catalog,
        graph,
        inputs,
        items,
        goal_step: 0,
        goal_vertex_idx,
        order: Vec::new(),
    };

    // Sphere s holds the locations newly reachable with the items of earlier spheres. Only items
    // with a delay group are collected, as in the sweeps.
    let mut steps = vec![None; items.len()];
    let mut state = analysis.initialize_state()?;
    let mut reached = vec![false; items.len()];
    while !analysis.check_goal_reached(&state) {
        let mut found = false;
        for index in 0..items.len() {
            if state.global.reachable_item_locations[index] && !reached[index] {
                reached[index] = true;
                found = true;
                if get_delay_group(items[index]).is_some() {
                    steps[index] = Some(analysis.goal_step);
                    state.placements[index] = Some(items[index]);
                }
            }
        }
        if !found {
            bail!("the goal is unreachable with every placed item");
        }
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
        analysis.goal_step += 1;
    }

    // Lower groups are moved first, so they give way to higher-tier items that can do the same
    // job.
    for (index, step) in steps.iter().enumerate() {
        if step.is_some() {
            analysis.order.push(index);
        }
    }
    analysis.order.shuffle(rng);
    analysis
        .order
        .sort_by_key(|&index| (get_delay_group(items[index]), items[index].get_kind()));
    let mut blockers = vec![None; items.len()];
    while analysis.run_sweep(&mut steps, &mut blockers)? {}

    let mut progression = vec![Vec::new(); analysis.goal_step];
    for (index, step) in steps.iter().enumerate() {
        if let Some(step) = step {
            progression[*step].push(ItemLocationIndex(index as u32));
        }
    }
    progression.retain(|step| !step.is_empty());
    for step in &mut progression {
        step.sort_by_key(|location| items[location.0 as usize]);
    }
    Ok(progression)
}

impl Analysis<'_> {
    /// Return the state at the start of the first step.
    fn initialize_state(&self) -> Result<StepState> {
        let mut state = StepState {
            global: GlobalState::initialize(self.catalog, self.inputs),
            local_states: vec![LocalStateReducer::default(); self.graph.outgoing.len()],
            placements: vec![None; self.items.len()],
        };
        state.local_states[self.graph.start_vertex_idx.0 as usize].insert(LocalState::initialize());
        compute_closure(
            self.catalog,
            self.graph,
            self.inputs,
            &mut state.global,
            &mut state.local_states,
            &state.placements,
            vec![self.graph.start_vertex_idx],
            HashSet::new(),
            |_, _| {},
        )?;
        Ok(state)
    }

    /// Walk the steps forward, moving to the next step as many of each step's items as it can
    /// spare, lower priority first, including items moved there earlier in the sweep. Moving a
    /// set of items from step N to N+1 changes only the inventory at N+1, so each move is checked
    /// there. Return whether any item moved.
    ///
    /// `blockers` holds, for an item that failed to move alone, the locations its trial missed.
    /// The next step's inventory only shrinks over the analysis, so the item stays blocked while
    /// any of those locations remains assigned to the next step, and is not tried again. An
    /// empty list means the goal was missed, which blocks the item permanently.
    fn run_sweep(
        &self,
        steps: &mut [Option<usize>],
        blockers: &mut [Option<Vec<usize>>],
    ) -> Result<bool> {
        let mut state = self.initialize_state()?;
        let mut moved = false;
        for step in 0..self.goal_step {
            let mut candidates = Vec::new();
            for &index in &self.order {
                if steps[index] != Some(step) {
                    continue;
                }
                if let Some(missed) = &blockers[index]
                    && (missed.is_empty()
                        || missed
                            .iter()
                            .any(|&location| steps[location] == Some(step + 1)))
                {
                    continue;
                }
                candidates.push(index);
            }
            // Try moving every candidate, then each kind as a whole, then its items one by one.
            // An item left behind failed to move when tried, and later additions only shrink the
            // inventory further, so no single remaining item could move.
            let mut moving = vec![false; self.items.len()];
            for &index in &candidates {
                moving[index] = true;
            }
            let mut next_state = None;
            if !candidates.is_empty()
                && let Trial::Passed(trial_state) = self.try_move(&state, steps, step, &moving)?
            {
                next_state = Some(*trial_state);
            }
            if next_state.is_none() {
                moving.fill(false);
                let mut start = 0;
                while start < candidates.len() {
                    let kind = self.items[candidates[start]].get_kind();
                    let mut end = start + 1;
                    while end < candidates.len() && self.items[candidates[end]].get_kind() == kind {
                        end += 1;
                    }
                    for &index in &candidates[start..end] {
                        moving[index] = true;
                    }
                    match self.try_move(&state, steps, step, &moving)? {
                        Trial::Passed(trial_state) => next_state = Some(*trial_state),
                        Trial::Missed(missed) => {
                            for &index in &candidates[start..end] {
                                moving[index] = false;
                            }
                            if end - start == 1 {
                                blockers[candidates[start]] = Some(missed);
                            } else {
                                for &index in &candidates[start..end] {
                                    moving[index] = true;
                                    match self.try_move(&state, steps, step, &moving)? {
                                        Trial::Passed(trial_state) => {
                                            next_state = Some(*trial_state)
                                        }
                                        Trial::Missed(missed) => {
                                            moving[index] = false;
                                            blockers[index] = Some(missed);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    start = end;
                }
            }
            state = match next_state {
                Some(next_state) => next_state,
                None => self.advance_without_moves(&state, steps, step)?,
            };
            for &index in &candidates {
                if moving[index] {
                    blockers[index] = None;
                    steps[index] = if step + 1 < self.goal_step {
                        Some(step + 1)
                    } else {
                        None
                    };
                    moved = true;
                }
            }
        }
        Ok(moved)
    }

    /// Collect the items of `step` except the moving ones, and check the next step with the
    /// moving items assigned to it.
    fn try_move(
        &self,
        state: &StepState,
        steps: &[Option<usize>],
        step: usize,
        moving: &[bool],
    ) -> Result<Trial> {
        let next_state = self.advance_step(state, steps, step, moving)?;
        let missed = self.find_missed_locations(&next_state, steps, step + 1);
        if missed.is_empty() && (step + 1 < self.goal_step || self.check_goal_reached(&next_state))
        {
            Ok(Trial::Passed(Box::new(next_state)))
        } else {
            Ok(Trial::Missed(missed))
        }
    }

    /// Collect all items of `step` and return the state at the start of the next step. The
    /// previous sweep collected the next step's locations, or reached the goal, with this same
    /// inventory, so the step is accepted even if this traversal misses them: reachability that
    /// depends on collection order is logged and the missed locations are admitted as reached.
    fn advance_without_moves(
        &self,
        state: &StepState,
        steps: &[Option<usize>],
        step: usize,
    ) -> Result<StepState> {
        let mut next_state =
            self.advance_step(state, steps, step, &vec![false; self.items.len()])?;
        if step + 1 == self.goal_step {
            if !self.check_goal_reached(&next_state) {
                log::warn!("Progression replay missed the goal reached by the previous sweep");
            }
            return Ok(next_state);
        }
        let missed = self.find_missed_locations(&next_state, steps, step + 1);
        if missed.is_empty() {
            return Ok(next_state);
        }
        let mut changes = HashSet::new();
        for &index in &missed {
            log::warn!(
                "Progression replay missed {} at step {}, reached by the previous sweep",
                self.catalog.item_locations[index].name,
                step + 1
            );
            next_state.global.reachable_item_locations[index] = true;
            changes.insert(GlobalDependency::ItemLocation(ItemLocationIndex(
                index as u32,
            )));
        }
        compute_closure(
            self.catalog,
            self.graph,
            self.inputs,
            &mut next_state.global,
            &mut next_state.local_states,
            &next_state.placements,
            Vec::new(),
            changes,
            |_, _| {},
        )?;
        Ok(next_state)
    }

    /// Collect the items of `step` except the moving ones, advancing to the start of the next
    /// step.
    fn advance_step(
        &self,
        state: &StepState,
        steps: &[Option<usize>],
        step: usize,
        moving: &[bool],
    ) -> Result<StepState> {
        let mut next_state = state.clone();
        for (index, &assigned_step) in steps.iter().enumerate() {
            if assigned_step == Some(step) && !moving[index] {
                next_state.placements[index] = Some(self.items[index]);
            }
        }
        compute_closure(
            self.catalog,
            self.graph,
            self.inputs,
            &mut next_state.global,
            &mut next_state.local_states,
            &next_state.placements,
            Vec::new(),
            HashSet::new(),
            |_, _| {},
        )?;
        Ok(next_state)
    }

    /// Return the locations assigned to `step` that `state` does not reach.
    fn find_missed_locations(
        &self,
        state: &StepState,
        steps: &[Option<usize>],
        step: usize,
    ) -> Vec<usize> {
        let mut missed = Vec::new();
        for (index, &assigned_step) in steps.iter().enumerate() {
            if assigned_step == Some(step) && !state.global.reachable_item_locations[index] {
                missed.push(index);
            }
        }
        missed
    }

    fn check_goal_reached(&self, state: &StepState) -> bool {
        state.global.sword_level >= GOAL_SWORD_LEVEL
            && !state.local_states[self.goal_vertex_idx.0 as usize]
                .get_states()
                .is_empty()
    }
}

/// The group in which an item is delayed: None for an item that grants nothing traversal reads,
/// which can always be delayed past the goal; otherwise keys and prizes first, then the tiers in
/// data/items.json from minor to major.
fn get_delay_group(item: Item) -> Option<u8> {
    match item {
        Item::Arrow
        | Item::TenArrows
        | Item::Bomb
        | Item::ThreeBombs
        | Item::TenBombs
        | Item::Heart
        | Item::SmallMagic
        | Item::OneRupee
        | Item::FiveRupees
        | Item::TwentyRupees
        | Item::FiftyRupees
        | Item::OneHundredRupees
        | Item::ThreeHundredRupees
        | Item::Map(_)
        | Item::Compass(_)
        | Item::Nothing => None,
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
        | Item::Crystal7 => Some(0),
        Item::PieceOfHeart | Item::BombCapacityUpgrade | Item::ArrowCapacityUpgrade => Some(1),
        Item::HeartContainer | Item::Shield => Some(2),
        Item::Sword
        | Item::Mail
        | Item::Boomerang
        | Item::Bottle
        | Item::Bee
        | Item::Fairy
        | Item::GoldBee
        | Item::RedPotion
        | Item::GreenPotion
        | Item::BluePotion
        | Item::CaneOfByrna
        | Item::Shovel
        | Item::Cape
        | Item::Mushroom
        | Item::MagicPowder
        | Item::BugCatchingNet
        | Item::HalfMagic => Some(3),
        Item::Glove
        | Item::Bow
        | Item::FireRod
        | Item::IceRod
        | Item::Hammer
        | Item::Hookshot
        | Item::Bombos
        | Item::Ether
        | Item::Quake
        | Item::Lamp
        | Item::Ocarina
        | Item::CaneOfSomaria
        | Item::MagicMirror
        | Item::BookOfMudora
        | Item::Flippers
        | Item::MoonPearl
        | Item::PegasusBoots
        | Item::Triforce => Some(4),
    }
}
