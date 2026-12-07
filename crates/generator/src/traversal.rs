//! Normal route traversal and permanent-discovery closure for a partial placement.

use crate::{
    graph::{TraversalEdgeIndex, TraversalGraph},
    inputs::GenerationInputs,
    interpreter::{GlobalDiscoveries, Interpreter},
    local_state_reducer::LocalStateReducer,
    state::{GlobalDependency, GlobalState, LocalState, NO_TRAIL},
};
use anyhow::Result;
use common_types::Item;
use hashbrown::HashSet;
use logic_catalog::{ItemLocationIndex, LogicCatalog, VertexIndex};
use std::collections::VecDeque;

/// Observes traversal: changes to the reducers, the trails of retained states, and each wave's
/// discoveries. The unit type observes nothing.
pub trait TraversalRecorder {
    /// Whether trails are recorded.
    const RECORDS_TRAILS: bool;

    /// Called before the reducer at `vertex_idx` may change.
    fn save_reducer(&mut self, vertex_idx: VertexIndex, reducer: &LocalStateReducer);

    /// Return the ID that the next recorded trail will have.
    fn get_next_trail(&self) -> u32;

    /// Record a retained state, derived over `edge_idx` from the state with trail `source_trail`.
    fn record_trail(&mut self, source_trail: u32, edge_idx: TraversalEdgeIndex, state: LocalState);

    /// Called after each wave with its discoveries, before they are applied.
    fn finish_wave(&mut self, discoveries: &GlobalDiscoveries);
}

impl TraversalRecorder for () {
    const RECORDS_TRAILS: bool = false;

    fn save_reducer(&mut self, _vertex_idx: VertexIndex, _reducer: &LocalStateReducer) {}

    fn get_next_trail(&self) -> u32 {
        NO_TRAIL
    }

    fn record_trail(
        &mut self,
        _source_trail: u32,
        _edge_idx: TraversalEdgeIndex,
        _state: LocalState,
    ) {
    }

    fn finish_wave(&mut self, _discoveries: &GlobalDiscoveries) {}
}

/// Evaluate the initial edges, then propagate improved vertices without applying discoveries.
pub fn traverse<R: TraversalRecorder>(
    graph: &TraversalGraph,
    interpreter: &Interpreter<'_>,
    local_states: &mut [LocalStateReducer],
    initial_work: &[TraversalEdgeIndex],
    recorder: &mut R,
) -> GlobalDiscoveries {
    let mut discoveries = GlobalDiscoveries::default();
    let mut queue = VecDeque::new();
    let mut queued = vec![false; graph.outgoing.len()];
    for &index in initial_work {
        let states = local_states[index.from_vertex_idx.0 as usize].clone();
        let (destination, improved) = evaluate_traversal_edge(
            graph,
            interpreter,
            local_states,
            &states,
            index,
            &mut discoveries,
            recorder,
        );
        if improved && !queued[destination.0 as usize] {
            queue.push_back(destination);
            queued[destination.0 as usize] = true;
        }
    }

    while let Some(vertex_idx) = queue.pop_front() {
        // Self-loops may improve the stored reducer and schedule another expansion.
        queued[vertex_idx.0 as usize] = false;
        let states = local_states[vertex_idx.0 as usize].clone();
        for outgoing_idx in 0..graph.outgoing[vertex_idx.0 as usize].len() {
            let index = TraversalEdgeIndex {
                from_vertex_idx: vertex_idx,
                outgoing_idx,
            };
            let (destination, improved) = evaluate_traversal_edge(
                graph,
                interpreter,
                local_states,
                &states,
                index,
                &mut discoveries,
                recorder,
            );
            if improved && !queued[destination.0 as usize] {
                queue.push_back(destination);
                queued[destination.0 as usize] = true;
            }
        }
    }
    discoveries
}

/// Evaluate an edge for the given source states into its destination's reducer. Return the
/// destination and whether its reducer improved.
fn evaluate_traversal_edge<R: TraversalRecorder>(
    graph: &TraversalGraph,
    interpreter: &Interpreter<'_>,
    local_states: &mut [LocalStateReducer],
    sources: &LocalStateReducer,
    index: TraversalEdgeIndex,
    discoveries: &mut GlobalDiscoveries,
    recorder: &mut R,
) -> (VertexIndex, bool) {
    let edge = &graph.outgoing[index.from_vertex_idx.0 as usize][index.outgoing_idx];
    let destination = edge.edge.to_vertex_idx;
    recorder.save_reducer(destination, &local_states[destination.0 as usize]);
    let improved = interpreter.evaluate_edge(
        index,
        edge,
        sources.clone(),
        discoveries,
        &mut local_states[destination.0 as usize],
        recorder,
    );
    (destination, improved)
}

/// Extend retained routes, applying discoveries and reachable placed items between waves.
/// Placements have one entry per catalog item location, indexed by ItemLocationIndex.
/// None denotes an unfilled location.
/// Global state retains reachable and collected locations, including earlier waves.
/// Global changes seed only dependent edges with retained source states.
/// Initial changes report capabilities granted before this call.
/// Each wave's global state and discoveries are passed to on_wave before being applied.
/// The recorder observes changes to the local states.
pub fn compute_closure(
    catalog: &LogicCatalog,
    graph: &TraversalGraph,
    inputs: &GenerationInputs,
    global: &mut GlobalState,
    local_states: &mut [LocalStateReducer],
    placements: &[Option<Item>],
    initial_vertices: Vec<VertexIndex>,
    mut changes: HashSet<GlobalDependency>,
    mut on_wave: impl FnMut(&GlobalState, &GlobalDiscoveries),
    recorder: &mut impl TraversalRecorder,
) -> Result<()> {
    let mut initial_work = Vec::new();
    for vertex_idx in initial_vertices {
        for outgoing_idx in 0..graph.outgoing[vertex_idx.0 as usize].len() {
            initial_work.push(TraversalEdgeIndex {
                from_vertex_idx: vertex_idx,
                outgoing_idx,
            });
        }
    }
    // A new placement may occupy a slot already found by an earlier closure.
    collect_reachable_items(inputs, global, placements, &mut changes)?;
    loop {
        for dependency in changes.drain() {
            if let Some(edges) = graph.dependencies.get(&dependency) {
                for &index in edges {
                    if !local_states[index.from_vertex_idx.0 as usize]
                        .get_states()
                        .is_empty()
                    {
                        initial_work.push(index);
                    }
                }
            }
        }
        if initial_work.is_empty() {
            return Ok(());
        }
        // Discovery-set iteration must not affect metric ties or queue order.
        initial_work.sort_unstable();
        initial_work.dedup();
        let discoveries = traverse(
            graph,
            &Interpreter {
                catalog,
                skill: &inputs.skill,
                global,
            },
            local_states,
            &initial_work,
            recorder,
        );
        initial_work.clear();
        on_wave(global, &discoveries);
        recorder.finish_wave(&discoveries);
        for &discovery in discoveries.keys() {
            global.apply_discovery(discovery);
            changes.insert(discovery);
        }
        global.update_usable_capacities();
        collect_reachable_items(inputs, global, placements, &mut changes)?;
    }
}

fn collect_reachable_items(
    inputs: &GenerationInputs,
    global: &mut GlobalState,
    placements: &[Option<Item>],
    changes: &mut HashSet<GlobalDependency>,
) -> Result<()> {
    for (index, &item) in placements.iter().enumerate() {
        if global.reachable_item_locations[index] && !global.collected_item_locations[index] {
            if let Some(item) = item {
                if let Some(dependency) =
                    global.collect_item(inputs, item, ItemLocationIndex(index as u32))?
                {
                    changes.insert(dependency);
                }
            }
        }
    }
    Ok(())
}
