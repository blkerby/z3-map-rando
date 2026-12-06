//! Progression analysis: the placed items needed to reach the goal, each assigned to the latest
//! step at which it can be collected. See docs/generation/progression.md.

use crate::{
    graph::TraversalGraph,
    inputs::GenerationInputs,
    local_state_reducer::LocalStateReducer,
    state::{GlobalState, LocalState},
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

/// Return the needed item locations grouped by step, in collection order, with empty steps
/// omitted. Within a step, locations are ordered by item, then by catalog order.
///
/// Steps start as classic spheres of the complete placement, up to the sphere at which the goal
/// becomes reachable. Items with no logical effect, and items first reached at or after that
/// sphere, are not needed. Each other item is then delayed in turn, in an order that delays keys,
/// prizes, and lower tiers first: a replay without it finds the first step at which an assigned
/// location or the goal becomes unreachable, and the item moves to the step before it, or is not
/// needed if no step fails.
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

    // Sphere s holds the locations newly reachable with the items of earlier spheres.
    let mut steps = vec![None; items.len()];
    let mut goal_step = 0;
    let mut global = GlobalState::initialize(catalog, inputs);
    let mut local_states = vec![LocalStateReducer::default(); graph.outgoing.len()];
    local_states[graph.start_vertex_idx.0 as usize].insert(LocalState::initialize());
    let mut placements = vec![None; items.len()];
    compute_closure(
        catalog,
        graph,
        inputs,
        &mut global,
        &mut local_states,
        &placements,
        vec![graph.start_vertex_idx],
        HashSet::new(),
        |_, _| {},
    )?;
    // Only items with a delay group are collected, as in `find_failed_step`, so replaying this
    // assignment repeats these closures exactly.
    let mut reached = vec![false; items.len()];
    while !check_goal_reached(&global, &local_states, goal_vertex_idx) {
        let mut found = false;
        for index in 0..items.len() {
            if global.reachable_item_locations[index] && !reached[index] {
                reached[index] = true;
                found = true;
                if get_delay_group(items[index]).is_some() {
                    steps[index] = Some(goal_step);
                    placements[index] = Some(items[index]);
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
            &mut global,
            &mut local_states,
            &placements,
            Vec::new(),
            HashSet::new(),
            |_, _| {},
        )?;
        goal_step += 1;
    }

    // Lower groups are delayed first, so they give way to higher-tier items that can do the same
    // job.
    let mut order = Vec::new();
    for (index, step) in steps.iter().enumerate() {
        if step.is_some() {
            order.push(index);
        }
    }
    order.shuffle(rng);
    order.sort_by_key(|&index| get_delay_group(items[index]));
    for index in order {
        let step = steps[index];
        steps[index] = None;
        // The assignment is valid, and steps up to the item's own are replayed exactly as before,
        // so a failure is later.
        let Some(failed_step) = find_failed_step(
            catalog,
            graph,
            inputs,
            items,
            &steps,
            goal_step,
            goal_vertex_idx,
        )?
        else {
            continue;
        };
        steps[index] = Some(failed_step - 1);
        // Reachability can depend on when items are collected, not only on which, so collecting
        // the item later can break a later step. The item then keeps its step.
        if steps[index] != step
            && find_failed_step(
                catalog,
                graph,
                inputs,
                items,
                &steps,
                goal_step,
                goal_vertex_idx,
            )?
            .is_some()
        {
            steps[index] = step;
        }
    }

    let mut progression = vec![Vec::new(); goal_step];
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

/// Replay the steps, checking that each step's assigned locations are reachable with the items
/// of earlier steps, and at the goal step that the goal is. Return the first step that fails.
fn find_failed_step(
    catalog: &LogicCatalog,
    graph: &TraversalGraph,
    inputs: &GenerationInputs,
    items: &[Item],
    steps: &[Option<usize>],
    goal_step: usize,
    goal_vertex_idx: VertexIndex,
) -> Result<Option<usize>> {
    let mut global = GlobalState::initialize(catalog, inputs);
    let mut local_states = vec![LocalStateReducer::default(); graph.outgoing.len()];
    local_states[graph.start_vertex_idx.0 as usize].insert(LocalState::initialize());
    let mut placements = vec![None; items.len()];
    let mut initial_vertices = vec![graph.start_vertex_idx];
    for current_step in 0..=goal_step {
        compute_closure(
            catalog,
            graph,
            inputs,
            &mut global,
            &mut local_states,
            &placements,
            std::mem::take(&mut initial_vertices),
            HashSet::new(),
            |_, _| {},
        )?;
        for (index, &step) in steps.iter().enumerate() {
            if step == Some(current_step) {
                if !global.reachable_item_locations[index] {
                    return Ok(Some(current_step));
                }
                placements[index] = Some(items[index]);
            }
        }
    }
    if !check_goal_reached(&global, &local_states, goal_vertex_idx) {
        return Ok(Some(goal_step));
    }
    Ok(None)
}

fn check_goal_reached(
    global: &GlobalState,
    local_states: &[LocalStateReducer],
    goal_vertex_idx: VertexIndex,
) -> bool {
    global.sword_level >= GOAL_SWORD_LEVEL
        && !local_states[goal_vertex_idx.0 as usize]
            .get_states()
            .is_empty()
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
