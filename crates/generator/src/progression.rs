//! Progression analysis: the placed items needed to reach the goal, each assigned to the latest
//! step at which it can be collected. See docs/reference/generation/progression.md.

use crate::{
    graph::{TraversalEdgeIndex, TraversalGraph},
    inputs::GenerationInputs,
    interpreter::{GlobalDiscoveries, Interpreter},
    local_state_reducer::LocalStateReducer,
    state::{GlobalDependency, GlobalState, HealthState, LocalState, NO_TRAIL},
    traversal::{TraversalRecorder, compute_closure},
};
use anyhow::{Context, Result, bail};
use common_types::Item;
use hashbrown::{HashMap, HashSet};
use logic_catalog::{
    BottleContent, FlagIndex, ItemLocationIndex, LogicCatalog, OcarinaState, VertexIndex,
};
use rand::{Rng, seq::SliceRandom};
use std::cell::Cell;
use std::cmp::Reverse;

/// The goal is defeating Ganon with the crystals the settings require to face him. Ganon's fight
/// in the source data does not depend on crystals: without them, his room is empty and its floor
/// lets Link fall out, which leaves the goal unreached.
pub const GOAL_FLAG: &str = "DefeatedGanon";

/// Traversal state at the start of a step: after the closure that collects the items of all
/// earlier steps.
struct StepState {
    global: GlobalState,
    local_states: Vec<LocalStateReducer>,
    placements: Vec<Option<Item>>,
}

/// The outcome of trying to move items to the next step.
enum Trial {
    /// The state advanced to the start of the next step, with the moving items left uncollected.
    Passed,
    /// The state was rolled back. Holds the next step's locations that were missed; empty if only
    /// the goal was missed.
    Missed(Vec<usize>),
}

/// A retained state, derived over `edge` from the state with trail `source` in the given wave.
/// It can rely only on discoveries of earlier waves, which are applied between waves.
struct Trail {
    state: LocalState,
    source: u32,
    edge: TraversalEdgeIndex,
    wave: u32,
}

/// The state with trail `source` discovers the target over `edge` in the given wave.
struct Target {
    source: u32,
    edge: TraversalEdgeIndex,
    wave: u32,
}

/// The trails and targets a grow round checked, each after those it relies on. Trail IDs are
/// those of the recorder whose routes were checked.
#[derive(Default)]
struct Proof {
    records: Vec<ProofRecord>,
    /// The trail in the current recorder of the starting state that dominates a checked route's
    /// trail, by the latter's ID.
    bases: HashMap<u32, u32>,
}

enum ProofRecord {
    Trail {
        id: u32,
        source: u32,
        edge: TraversalEdgeIndex,
        state: LocalState,
    },
    Target {
        target: GlobalDependency,
        source: u32,
        edge: TraversalEdgeIndex,
    },
}

/// Records the trails of a sweep's states, and restores a step state after a trial closure: the
/// global state and placements as a whole, each reducer the closure may have changed, saved
/// before its first change, and the trails and targets it recorded.
pub struct SweepRecorder {
    trails: Vec<Trail>,
    targets: HashMap<GlobalDependency, Target>,
    /// Counts the waves of all closures, so that it orders them across closures.
    wave: u32,
    /// The global state before the trial being recorded, if one is neither rolled back nor
    /// kept.
    global: Option<GlobalState>,
    placements: Vec<Option<Item>>,
    reducers: Vec<(VertexIndex, LocalStateReducer)>,
    saved: Vec<bool>,
    trail_count: usize,
    new_targets: Vec<GlobalDependency>,
}

impl SweepRecorder {
    fn new(vertex_count: usize) -> Self {
        Self {
            trails: Vec::new(),
            targets: HashMap::new(),
            wave: 0,
            global: None,
            placements: Vec::new(),
            reducers: Vec::new(),
            saved: vec![false; vertex_count],
            trail_count: 0,
            new_targets: Vec::new(),
        }
    }

    /// Start recording a trial from `state`.
    fn begin(&mut self, state: &StepState) {
        self.global = Some(state.global.clone());
        self.placements.clone_from(&state.placements);
        self.trail_count = self.trails.len();
    }

    /// Restore `state` from before the recorded trial, if there is one.
    fn roll_back(&mut self, state: &mut StepState) {
        let Some(global) = self.global.take() else {
            return;
        };
        state.global = global;
        std::mem::swap(&mut state.placements, &mut self.placements);
        for (vertex_idx, reducer) in self.reducers.drain(..) {
            self.saved[vertex_idx.0 as usize] = false;
            state.local_states[vertex_idx.0 as usize] = reducer;
        }
        self.trails.truncate(self.trail_count);
        for target in self.new_targets.drain(..) {
            self.targets.remove(&target);
        }
    }

    /// Keep the recorded trial's changes.
    fn keep(&mut self) {
        self.global = None;
        for (vertex_idx, _) in self.reducers.drain(..) {
            self.saved[vertex_idx.0 as usize] = false;
        }
        self.new_targets.clear();
    }
}

impl TraversalRecorder for SweepRecorder {
    const RECORDS_TRAILS: bool = true;

    fn save_reducer(&mut self, vertex_idx: VertexIndex, reducer: &LocalStateReducer) {
        if self.global.is_some() && !self.saved[vertex_idx.0 as usize] {
            self.saved[vertex_idx.0 as usize] = true;
            self.reducers.push((vertex_idx, reducer.clone()));
        }
    }

    fn get_next_trail(&self) -> u32 {
        self.trails.len() as u32
    }

    fn record_trail(&mut self, source: u32, edge: TraversalEdgeIndex, state: LocalState) {
        self.trails.push(Trail {
            state,
            source,
            edge,
            wave: self.wave,
        });
    }

    fn finish_wave(&mut self, discoveries: &GlobalDiscoveries) {
        for (&target, source) in discoveries {
            self.targets.insert(
                target,
                Target {
                    source: source.trail,
                    edge: source.edge_idx,
                    wave: self.wave,
                },
            );
            if self.global.is_some() {
                self.new_targets.push(target);
            }
        }
        self.wave += 1;
    }
}

struct Analysis<'a> {
    catalog: &'a LogicCatalog,
    graph: &'a TraversalGraph,
    inputs: &'a GenerationInputs,
    items: &'a [Item],
    goal_step: usize,
    goal_flag_idx: FlagIndex,
    /// Whether each item location's item is fixed, by ItemLocationIndex.
    fixed: &'a [bool],
    /// Needed-item candidates, lowest priority first, with items of one kind adjacent.
    order: Vec<usize>,
    /// The number of grow rounds whose routes failed, so that their candidates were all tried.
    fallback_rounds: Cell<usize>,
}

/// The needed items, by the step at which each is collected.
pub struct Progression {
    /// The step of each item location's item, or None if the item is not needed.
    pub steps: Vec<Option<usize>>,
    /// The number of steps, including those left without items.
    pub step_count: usize,
    /// The sphere of each item location's item in the complete placement, or None for an item
    /// not collected in the analysis or first reached at or after the goal's sphere. A copy of an
    /// item in an earlier sphere than another never has a later step.
    pub spheres: Vec<Option<usize>>,
    /// The routes of the last sweep, which reach every step's locations and the goal.
    pub routes: SweepRecorder,
}

/// Return the step at which each needed item is collected.
///
/// Steps start as classic spheres of the complete placement, up to the sphere at which the goal
/// becomes reachable. Items with no logical effect, and items first reached at or after that
/// sphere, are not needed. Forward sweeps then move items to later steps until every item is
/// blocked, so that no single item can be moved later; an item moved past the last step before
/// the goal is not needed.
///
/// Items at locations marked in `fixed`, indexed by ItemLocationIndex, are collected wherever
/// traversal reaches them, are never assigned to a step, and are not reported; see
/// `check_hint_fixed`.
///
/// `known_routes` holds the routes of an earlier analysis whose steps are still valid for `items`.
/// They are used where traversal fails to find the goal.
pub fn analyze_progression(
    catalog: &LogicCatalog,
    graph: &TraversalGraph,
    inputs: &GenerationInputs,
    items: &[Item],
    fixed: &[bool],
    known_routes: Option<&SweepRecorder>,
    rng: &mut impl Rng,
) -> Result<Progression> {
    let mut goal_flag_idx = None;
    for (index, flag) in catalog.flags.iter().enumerate() {
        if flag == GOAL_FLAG {
            goal_flag_idx = Some(FlagIndex(index as u32));
        }
    }
    let goal_flag_idx = goal_flag_idx.context("goal flag is not in the logic catalog")?;
    let mut analysis = Analysis {
        catalog,
        graph,
        inputs,
        items,
        goal_step: 0,
        goal_flag_idx,
        fixed,
        order: Vec::new(),
        fallback_rounds: Cell::new(0),
    };

    // Sphere s holds the locations newly reachable with the items of earlier spheres. Only items
    // with a delay group are collected, as in the sweeps; fixed items are already placed.
    let mut steps = vec![None; items.len()];
    let mut recorder = SweepRecorder::new(graph.outgoing.len());
    let mut state = analysis.initialize_state(&mut recorder)?;
    let mut reached = vec![false; items.len()];
    while !analysis.check_goal_reached(&state) {
        let mut found = false;
        for index in 0..items.len() {
            if state.global.reachable_item_locations[index] && !reached[index] {
                reached[index] = true;
                found = true;
                if get_delay_group(items[index]).is_some() && !fixed[index] {
                    steps[index] = Some(analysis.goal_step);
                    state.placements[index] = Some(items[index]);
                }
            }
        }
        if !found {
            if let Some(route) = known_routes {
                let mut targets = Vec::new();
                for (&target, recorded) in &route.targets {
                    targets.push((recorded.wave, target));
                }
                targets.sort();
                let proof = {
                    let mut round = GrowRound::new(
                        &analysis,
                        route,
                        &state.global,
                        &state.local_states,
                        HashMap::new(),
                        &[],
                    );
                    for (_, target) in targets {
                        round.check_target(target)?;
                        // A route that fails does not affect the others.
                        round.failed = false;
                    }
                    round.proof
                };
                if analysis.import_proof(&mut state, &mut recorder, proof)? {
                    continue;
                }
            }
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
            &mut recorder,
        )?;
        analysis.goal_step += 1;
    }

    // Lower groups are moved first, so they give way to higher-tier items that can do the same
    // job. Copies of one kind are moved later sphere first: moving either of two copies in a
    // step changes the next step's inventory alike, so an earlier-sphere copy moves only after
    // a later-sphere one has, and never ends in a later step.
    for (index, step) in steps.iter().enumerate() {
        if step.is_some() {
            analysis.order.push(index);
        }
    }
    analysis.order.shuffle(rng);
    analysis.order.sort_by_key(|&index| {
        (
            get_delay_group(items[index]),
            items[index].get_kind(),
            Reverse(steps[index]),
        )
    });
    let spheres = steps.clone();
    let mut blockers = vec![None; items.len()];
    let mut previous = recorder;
    loop {
        let mut unblocked = false;
        for index in 0..items.len() {
            if steps[index].is_some() && !check_blocked(&steps, &blockers, index) {
                unblocked = true;
                break;
            }
        }
        if !unblocked {
            break;
        }
        previous = analysis.run_sweep(&mut steps, &mut blockers, &previous)?;
    }

    let fallback_rounds = analysis.fallback_rounds.get();
    if fallback_rounds > 0 {
        log::info!("Grow rounds that fell back to trying every candidate: {fallback_rounds}");
    }

    Ok(Progression {
        steps,
        step_count: analysis.goal_step,
        spheres,
        routes: previous,
    })
}

/// A grow round: checks recorded routes edge by edge against an inventory that starts as that
/// of the step's start with the kept items, adding back the undecided candidates and the
/// discoveries that failing edges need. See docs/reference/generation/progression.md.
struct GrowRound<'a, 'b> {
    analysis: &'a Analysis<'b>,
    route: &'a SweepRecorder,
    start_global: &'a GlobalState,
    /// The reducers at the start of the step, except those in `saved`.
    local_states: &'a [LocalStateReducer],
    saved: HashMap<usize, &'a LocalStateReducer>,
    /// Lowest priority first.
    undecided: &'a [usize],
    /// The checked inventory: the step's start, the kept and needed items, and the checked
    /// discoveries.
    global: GlobalState,
    needed: Vec<bool>,
    checked_discoveries: HashSet<GlobalDependency>,
    checked_trails: HashSet<u32>,
    proof: Proof,
    /// Whether a target has no route, or a requirement failed even with everything added back, so
    /// that the round proves nothing more.
    failed: bool,
}

impl<'a, 'b> GrowRound<'a, 'b> {
    fn new(
        analysis: &'a Analysis<'b>,
        route: &'a SweepRecorder,
        start_global: &'a GlobalState,
        local_states: &'a [LocalStateReducer],
        saved: HashMap<usize, &'a LocalStateReducer>,
        undecided: &'a [usize],
    ) -> Self {
        Self {
            analysis,
            route,
            start_global,
            local_states,
            saved,
            undecided,
            global: start_global.clone(),
            needed: vec![false; analysis.items.len()],
            checked_discoveries: HashSet::new(),
            checked_trails: HashSet::new(),
            proof: Proof::default(),
            failed: false,
        }
    }

    /// Return the checked inventory with `items` collected and `discoveries` set.
    fn build_global(
        &self,
        items: &[usize],
        discoveries: &[GlobalDependency],
    ) -> Result<GlobalState> {
        let mut global = self.global.clone();
        for &index in items {
            global.collect_item(
                self.analysis.inputs,
                self.analysis.items[index],
                ItemLocationIndex(index as u32),
            )?;
        }
        for &discovery in discoveries {
            self.analysis.apply_discovery(&mut global, discovery)?;
        }
        global.update_usable_capacities();
        Ok(global)
    }

    fn get_trail_state(&self, id: u32) -> LocalState {
        if id == NO_TRAIL {
            LocalState::initialize()
        } else {
            self.route.trails[id as usize].state.clone()
        }
    }

    /// Check the route to a discovery, unless the step's start or an earlier check has it.
    fn check_target(&mut self, target: GlobalDependency) -> Result<()> {
        if self.checked_discoveries.contains(&target) || check_discovered(self.start_global, target)
        {
            return Ok(());
        }
        let Some(recorded) = self.route.targets.get(&target) else {
            self.failed = true;
            return Ok(());
        };
        let (source, edge_idx, wave) = (recorded.source, recorded.edge, recorded.wave);
        self.check_trail(source)?;
        let source_state = self.get_trail_state(source);
        let analysis = self.analysis;
        self.check_requirement(wave, |global| {
            let (_, discoveries) = analysis.evaluate_single(global, edge_idx, &source_state);
            discoveries.contains_key(&target)
        })?;
        if self.failed {
            return Ok(());
        }
        self.checked_discoveries.insert(target);
        self.proof.records.push(ProofRecord::Target {
            target,
            source,
            edge: edge_idx,
        });
        self.analysis.apply_discovery(&mut self.global, target)?;
        self.global.update_usable_capacities();
        Ok(())
    }

    /// Check the records of a route, oldest first, back to the first one already checked or
    /// dominated at its vertex at the start of the step.
    fn check_trail(&mut self, id: u32) -> Result<()> {
        let mut chain = Vec::new();
        let mut id = id;
        while id != NO_TRAIL && !self.checked_trails.contains(&id) {
            let trail = &self.route.trails[id as usize];
            let vertex = self.analysis.get_destination(trail.edge).0 as usize;
            let reducer = match self.saved.get(&vertex) {
                Some(reducer) => reducer,
                None => &self.local_states[vertex],
            };
            if let Some(state) = reducer
                .get_states()
                .iter()
                .find(|state| state.dominates(&trail.state, self.global.health_capacity))
            {
                self.proof.bases.insert(id, state.trail);
                break;
            }
            chain.push(id);
            id = trail.source;
        }
        for &id in chain.iter().rev() {
            let trail = &self.route.trails[id as usize];
            let (source, edge_idx, recorded, wave) =
                (trail.source, trail.edge, trail.state.clone(), trail.wave);
            let source_state = self.get_trail_state(source);
            let analysis = self.analysis;
            self.check_requirement(wave, |global| {
                let (outputs, _) = analysis.evaluate_single(global, edge_idx, &source_state);
                let interpreter = Interpreter {
                    catalog: analysis.catalog,
                    skill: &analysis.inputs.skill,
                    global,
                };
                outputs
                    .get_states()
                    .iter()
                    .any(|output| check_covered(&interpreter, output, &recorded))
            })?;
            if self.failed {
                return Ok(());
            }
            self.checked_trails.insert(id);
            self.proof.records.push(ProofRecord::Trail {
                id,
                source,
                edge: edge_idx,
                state: recorded,
            });
        }
        Ok(())
    }

    /// Make `passes` hold for the checked inventory. If it fails, add back the undecided
    /// candidates and the discoveries of waves before `wave` that are not checked yet, including
    /// reached locations of fixed items, which traversal collects between waves; then
    /// remove the added items one at a time, lowest priority first, and then the
    /// discoveries, keeping those whose removal makes it fail. The kept items are needed; the
    /// kept discoveries are checked in turn.
    ///
    /// Even with everything added back, a requirement can fail: having more items can change an
    /// edge's results without improving them, and a reducer can drop the only result that
    /// dominates the recorded state in favor of one that wins its cost metrics. The round then
    /// fails and proves nothing.
    fn check_requirement(
        &mut self,
        wave: u32,
        passes: impl Fn(&GlobalState) -> bool,
    ) -> Result<()> {
        if self.failed || passes(&self.global) {
            return Ok(());
        }
        let mut items = Vec::new();
        for &index in self.undecided {
            if !self.needed[index] {
                items.push(index);
            }
        }
        let mut discoveries = Vec::new();
        for (&target, recorded) in &self.route.targets {
            let relevant = match target {
                GlobalDependency::ItemLocation(idx) => self.analysis.fixed[idx.0 as usize],
                _ => true,
            };
            if recorded.wave < wave
                && relevant
                && !self.checked_discoveries.contains(&target)
                && !check_discovered(self.start_global, target)
            {
                discoveries.push((recorded.wave, target));
            }
        }
        discoveries.sort();
        let mut discoveries: Vec<GlobalDependency> =
            discoveries.into_iter().map(|(_, target)| target).collect();
        if !passes(&self.build_global(&items, &discoveries)?) {
            self.failed = true;
            return Ok(());
        }
        let mut position = 0;
        while position < items.len() {
            let mut reduced = items.clone();
            reduced.remove(position);
            if passes(&self.build_global(&reduced, &discoveries)?) {
                items = reduced;
            } else {
                position += 1;
            }
        }
        let mut position = 0;
        while position < discoveries.len() {
            let mut reduced = discoveries.clone();
            reduced.remove(position);
            if passes(&self.build_global(&items, &reduced)?) {
                discoveries = reduced;
            } else {
                position += 1;
            }
        }
        self.global = self.build_global(&items, &[])?;
        for &index in &items {
            self.needed[index] = true;
        }
        for target in discoveries {
            self.check_target(target)?;
        }
        Ok(())
    }
}

/// Return whether `state`, after drinking potions or being revived by a Fairy, can dominate
/// `recorded`. Bottles are used only when needed, so a state that kept a bottle can use it
/// whenever the recorded state used it.
fn check_covered(interpreter: &Interpreter, state: &LocalState, recorded: &LocalState) -> bool {
    let global = interpreter.global;
    if state.dominates(recorded, global.health_capacity) {
        return true;
    }
    if state.bottles_used >= recorded.bottles_used {
        return false;
    }
    for content in [
        BottleContent::RedPotion,
        BottleContent::GreenPotion,
        BottleContent::BluePotion,
    ] {
        if let Some(refilled) = interpreter.use_potion(state, content)
            && check_covered(interpreter, &refilled, recorded)
        {
            return true;
        }
    }
    if interpreter.have_bottle_content(state, BottleContent::Fairy)
        && state.bottles_used < global.bottles_owned
    {
        let mut revived = state.clone();
        revived.bottles_used += 1;
        revived.health = HealthState::Remaining(global.health_capacity.min(56));
        if check_covered(interpreter, &revived, recorded) {
            return true;
        }
    }
    false
}

/// Return whether the item at `index` is blocked: its trial missed the goal, or a location
/// that is still assigned to the step after the item's.
fn check_blocked(steps: &[Option<usize>], blockers: &[Option<Vec<usize>>], index: usize) -> bool {
    let Some(missed) = &blockers[index] else {
        return false;
    };
    let next_step = steps[index].map(|step| step + 1);
    missed.is_empty() || missed.iter().any(|&location| steps[location] == next_step)
}

/// Return whether `global` has the discovery that `target` names.
pub(crate) fn check_discovered(global: &GlobalState, target: GlobalDependency) -> bool {
    use GlobalDependency as D;
    match target {
        D::ItemLocation(idx) => global.reachable_item_locations[idx.0 as usize],
        D::Flag(idx) => global.flags[idx.0 as usize],
        D::Door(idx) => global.unlocked_doors[idx.0 as usize],
        D::Ocarina => global.ocarina == OcarinaState::Active,
        D::Magic => global.refills.magic,
        D::Bombs => global.refills.bombs,
        D::Arrows => global.refills.arrows,
        D::RedPotion => global.refills.red_potion,
        D::GreenPotion => global.refills.green_potion,
        D::BluePotion => global.refills.blue_potion,
        D::Fairy => global.refills.fairy,
        D::Item(_)
        | D::Sword
        | D::Shield
        | D::Glove
        | D::Mail
        | D::Boomerang
        | D::BigKey(_)
        | D::Health
        | D::Bottles => unreachable!("not a discovery"),
    }
}

impl Analysis<'_> {
    /// Apply a discovery to `global`, collecting a fixed item at a reached location, as traversal
    /// does between waves. Usable capacities are not updated.
    fn apply_discovery(&self, global: &mut GlobalState, target: GlobalDependency) -> Result<()> {
        global.apply_discovery(target);
        if let GlobalDependency::ItemLocation(idx) = target
            && self.fixed[idx.0 as usize]
        {
            global.collect_item(self.inputs, self.items[idx.0 as usize], idx)?;
        }
        Ok(())
    }

    /// Return the state at the start of the first step.
    fn initialize_state(&self, recorder: &mut SweepRecorder) -> Result<StepState> {
        let mut state = StepState {
            global: GlobalState::initialize(self.catalog, self.inputs),
            local_states: vec![LocalStateReducer::default(); self.graph.outgoing.len()],
            placements: vec![None; self.items.len()],
        };
        for (index, &item) in self.items.iter().enumerate() {
            if self.fixed[index] {
                state.placements[index] = Some(item);
            }
        }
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
            recorder,
        )?;
        Ok(state)
    }

    /// Walk the steps forward, moving to the next step as many of each step's items as it can
    /// spare, lower priority first, including items moved there earlier in the sweep. Moving a
    /// set of items from step N to N+1 changes only the inventory at N+1, so each move is checked
    /// there. Return the sweep's trails.
    ///
    /// `blockers` holds, for an item that failed to move alone, the locations its trial missed.
    /// The next step's inventory only shrinks over the analysis, so the item stays blocked while
    /// any of those locations remains assigned to the next step, and is not tried again. An
    /// empty list means the goal was missed, which blocks the item permanently.
    ///
    /// A step's other items are candidates, decided in priority order. A grow round checks the
    /// recorded routes to the next step's targets, from `previous` (the trails of the previous
    /// sweep, or of the sphere pass) or from the last passing trial, and finds the candidates
    /// they need. A candidate no route needs moves without a closure; the others are tried one
    /// at a time. A passing trial makes the round's findings out of date, so the remaining
    /// candidates get a new round from the trial's trails. A step without candidates still gets a
    /// round, for its proof that the next step's targets are reachable.
    fn run_sweep(
        &self,
        steps: &mut [Option<usize>],
        blockers: &mut [Option<Vec<usize>>],
        previous: &SweepRecorder,
    ) -> Result<SweepRecorder> {
        let mut recorder = SweepRecorder::new(self.graph.outgoing.len());
        let mut state = self.initialize_state(&mut recorder)?;
        for step in 0..self.goal_step {
            let mut kept = Vec::new();
            let mut undecided = Vec::new();
            for &index in &self.order {
                if steps[index] != Some(step) {
                    continue;
                }
                if check_blocked(steps, blockers, index) {
                    kept.push(index);
                } else {
                    undecided.push(index);
                }
            }
            let mut moving = vec![false; self.items.len()];
            // Whether the recorded trial, if any, has exactly the moving items.
            let mut trial_current = false;
            let mut from_trial = false;
            let mut proof;
            loop {
                let route = if from_trial { &recorder } else { previous };
                let needed;
                (needed, proof) = self.find_needed_candidates(
                    route, &recorder, &state, steps, step, &kept, &undecided,
                )?;
                let mut remaining = Vec::new();
                let mut passed = false;
                for &index in &undecided {
                    if passed {
                        remaining.push(index);
                        continue;
                    }
                    moving[index] = true;
                    if !needed[index] {
                        trial_current = false;
                        continue;
                    }
                    match self.try_move(&mut state, &mut recorder, steps, step, &moving)? {
                        Trial::Passed => {
                            trial_current = true;
                            passed = true;
                        }
                        Trial::Missed(missed) => {
                            moving[index] = false;
                            blockers[index] = Some(missed);
                            kept.push(index);
                            trial_current = false;
                        }
                    }
                }
                undecided = remaining;
                from_trial = true;
                if undecided.is_empty() {
                    break;
                }
            }
            if recorder.global.is_some() && trial_current {
                recorder.keep();
            } else {
                recorder.roll_back(&mut state);
                self.advance_decided(&mut state, &mut recorder, steps, step, &moving, proof)?;
            }
            for index in 0..self.items.len() {
                if moving[index] {
                    blockers[index] = None;
                    steps[index] = if step + 1 < self.goal_step {
                        Some(step + 1)
                    } else {
                        None
                    };
                }
            }
        }
        Ok(recorder)
    }

    /// Check the routes in `route` to the targets of the step after `step` against the inventory
    /// at the start of `step` with the `kept` items. Return which `undecided` candidates the
    /// routes need and the round's proof, or all of the candidates and no proof if the round
    /// fails. `current` holds the reducers a recorded trial changed, saved as they were at the
    /// start of the step.
    #[allow(clippy::too_many_arguments)]
    fn find_needed_candidates(
        &self,
        route: &SweepRecorder,
        current: &SweepRecorder,
        state: &StepState,
        steps: &[Option<usize>],
        step: usize,
        kept: &[usize],
        undecided: &[usize],
    ) -> Result<(Vec<bool>, Option<Proof>)> {
        let start_global = current.global.as_ref().unwrap_or(&state.global);
        let mut saved = HashMap::new();
        for (vertex_idx, reducer) in &current.reducers {
            saved.insert(vertex_idx.0 as usize, reducer);
        }
        let mut round = GrowRound::new(
            self,
            route,
            start_global,
            &state.local_states,
            saved,
            undecided,
        );
        round.global = round.build_global(kept, &[])?;
        if step + 1 < self.goal_step {
            for (index, &assigned_step) in steps.iter().enumerate() {
                if assigned_step == Some(step + 1) {
                    round.check_target(GlobalDependency::ItemLocation(ItemLocationIndex(
                        index as u32,
                    )))?;
                }
            }
        } else {
            round.check_target(GlobalDependency::Flag(self.goal_flag_idx))?;
        }
        if round.failed {
            self.fallback_rounds.set(self.fallback_rounds.get() + 1);
            for &index in undecided {
                round.needed[index] = true;
            }
            return Ok((round.needed, None));
        }
        Ok((round.needed, Some(round.proof)))
    }

    /// Apply the discoveries of `proof` that `state` lacks, add their routes to `recorder`, and
    /// extend the closure from them. Return whether there were any.
    fn import_proof(
        &self,
        state: &mut StepState,
        recorder: &mut SweepRecorder,
        proof: Proof,
    ) -> Result<bool> {
        let mut ids = proof.bases;
        ids.insert(NO_TRAIL, NO_TRAIL);
        let mut changes = HashSet::new();
        for record in proof.records {
            match record {
                ProofRecord::Trail {
                    id,
                    source,
                    edge,
                    state,
                } => {
                    ids.insert(id, recorder.get_next_trail());
                    recorder.record_trail(ids[&source], edge, state);
                }
                ProofRecord::Target {
                    target,
                    source,
                    edge,
                } => {
                    if check_discovered(&state.global, target) {
                        continue;
                    }
                    recorder.targets.insert(
                        target,
                        Target {
                            source: ids[&source],
                            edge,
                            wave: recorder.wave,
                        },
                    );
                    // Later records can rely on this discovery.
                    recorder.wave += 1;
                    state.global.apply_discovery(target);
                    changes.insert(target);
                }
            }
        }
        if changes.is_empty() {
            return Ok(false);
        }
        state.global.update_usable_capacities();
        compute_closure(
            self.catalog,
            self.graph,
            self.inputs,
            &mut state.global,
            &mut state.local_states,
            &state.placements,
            Vec::new(),
            changes,
            |_, _| {},
            recorder,
        )?;
        Ok(true)
    }

    /// Evaluate an edge for one source state against `global`, returning the outputs and the
    /// discoveries.
    fn evaluate_single(
        &self,
        global: &GlobalState,
        edge_idx: TraversalEdgeIndex,
        state: &LocalState,
    ) -> (LocalStateReducer, GlobalDiscoveries) {
        let interpreter = Interpreter {
            catalog: self.catalog,
            skill: &self.inputs.skill,
            global,
        };
        let mut sources = LocalStateReducer::default();
        sources.insert(state.clone());
        let mut outputs = LocalStateReducer::default();
        let mut discoveries = GlobalDiscoveries::default();
        interpreter.evaluate_edge(
            edge_idx,
            &self.graph.outgoing[edge_idx.from_vertex_idx.0 as usize][edge_idx.outgoing_idx],
            sources,
            &mut discoveries,
            &mut outputs,
            &mut (),
        );
        (outputs, discoveries)
    }

    fn get_destination(&self, edge_idx: TraversalEdgeIndex) -> VertexIndex {
        self.graph.outgoing[edge_idx.from_vertex_idx.0 as usize][edge_idx.outgoing_idx]
            .edge
            .to_vertex_idx
    }

    /// Roll back any earlier trial, collect the items of `step` except the moving ones, and check
    /// the next step with the moving items assigned to it. A failed trial is rolled back; a
    /// passing one stays recorded in `recorder`.
    fn try_move(
        &self,
        state: &mut StepState,
        recorder: &mut SweepRecorder,
        steps: &[Option<usize>],
        step: usize,
        moving: &[bool],
    ) -> Result<Trial> {
        recorder.roll_back(state);
        recorder.begin(state);
        self.advance_step(state, steps, step, moving, recorder)?;
        let missed = self.find_missed_locations(state, steps, step + 1);
        if missed.is_empty() && (step + 1 < self.goal_step || self.check_goal_reached(state)) {
            Ok(Trial::Passed)
        } else {
            recorder.roll_back(state);
            Ok(Trial::Missed(missed))
        }
    }

    /// Collect the items of `step` except the moving ones, advancing to the start of the next
    /// step. The traversal can miss the next step's locations or the goal even though a route to
    /// them exists, since which states the reducers keep depends on collection order. `proof`, from
    /// the step's last grow round, then supplies the routes. Without one, a trial of this step or
    /// the previous sweep reached them with this same inventory, so the step is accepted anyway:
    /// the miss is logged and the missed locations are admitted as reached.
    fn advance_decided(
        &self,
        state: &mut StepState,
        recorder: &mut SweepRecorder,
        steps: &[Option<usize>],
        step: usize,
        moving: &[bool],
        proof: Option<Proof>,
    ) -> Result<()> {
        self.advance_step(state, steps, step, moving, recorder)?;
        if let Some(proof) = proof
            && (!self
                .find_missed_locations(state, steps, step + 1)
                .is_empty()
                || (step + 1 == self.goal_step && !self.check_goal_reached(state)))
        {
            self.import_proof(state, recorder, proof)?;
        }
        if step + 1 == self.goal_step {
            if !self.check_goal_reached(state) {
                log::warn!(
                    "Progression replay missed the goal, reached with the same inventory before"
                );
            }
            return Ok(());
        }
        let missed = self.find_missed_locations(state, steps, step + 1);
        if missed.is_empty() {
            return Ok(());
        }
        let mut changes = HashSet::new();
        for &index in &missed {
            log::warn!(
                "Progression replay missed {} at step {}, reached with the same inventory before",
                self.catalog.item_locations[index].name,
                step + 1
            );
            state.global.reachable_item_locations[index] = true;
            changes.insert(GlobalDependency::ItemLocation(ItemLocationIndex(
                index as u32,
            )));
        }
        compute_closure(
            self.catalog,
            self.graph,
            self.inputs,
            &mut state.global,
            &mut state.local_states,
            &state.placements,
            Vec::new(),
            changes,
            |_, _| {},
            recorder,
        )
    }

    /// Collect the items of `step` except the moving ones, advancing to the start of the next
    /// step.
    fn advance_step(
        &self,
        state: &mut StepState,
        steps: &[Option<usize>],
        step: usize,
        moving: &[bool],
        recorder: &mut impl TraversalRecorder,
    ) -> Result<()> {
        for (index, &assigned_step) in steps.iter().enumerate() {
            if assigned_step == Some(step) && !moving[index] {
                state.placements[index] = Some(self.items[index]);
            }
        }
        compute_closure(
            self.catalog,
            self.graph,
            self.inputs,
            &mut state.global,
            &mut state.local_states,
            &state.placements,
            Vec::new(),
            HashSet::new(),
            |_, _| {},
            recorder,
        )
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
        state.global.flags[self.goal_flag_idx.0 as usize]
    }
}

/// Return whether `item` at `location_idx` is fixed in the progression analysis for hints.
/// Heart Containers, Pieces of Heart, and Mail are fixed: their requirements are flexible enough
/// that they make poor hints. Small Keys and Big Keys in their own dungeon are fixed too, since
/// they would make trivial hints.
pub fn check_hint_fixed(
    catalog: &LogicCatalog,
    inputs: &GenerationInputs,
    location_idx: ItemLocationIndex,
    item: Item,
) -> bool {
    let key_dungeon = match item {
        Item::HeartContainer | Item::PieceOfHeart | Item::Mail => return true,
        Item::SmallKey(door_id) => {
            let door = catalog.door(inputs.door_indices[&door_id]);
            catalog.room(door.room_idx).dungeon_idx
        }
        Item::BigKey(room_id) => Some(inputs.dungeon_indices[&room_id]),
        _ => return false,
    };
    let vertex = catalog.item_location(location_idx).vertex_idx;
    key_dungeon == catalog.room(catalog.vertex(vertex).room_idx).dungeon_idx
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
        | Item::DungeonMap(_)
        | Item::DungeonCompass(_)
        | Item::OverworldMap(_)
        | Item::OverworldCompass(_)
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
