//! Adjustments of a complete placement using the progression analysis: dropping unneeded items
//! and delaying progression. See docs/reference/generation/placement.md.

use crate::{
    graph::TraversalGraph,
    inputs::GenerationInputs,
    key_assignment::KeyScope,
    local_state_reducer::LocalStateReducer,
    placement::check_map_item_allowed,
    progression::Progression,
    state::{GlobalState, LocalState},
    traversal::compute_closure,
};
use anyhow::Result;
use common_types::{Item, ItemTier};
use hashbrown::HashSet;
use logic_catalog::{ItemLocationIndex, LogicCatalog};
use rand::{Rng, seq::SliceRandom};
use seed_data::{KeySetting, MapPlacementSetting};
use std::cmp::Reverse;

/// Replace every item that the progression does not need with Nothing, except prizes, Maps,
/// Compasses, and the items at `first_step_locations`.
pub fn drop_unneeded_items(
    inputs: &GenerationInputs,
    progression: &Progression,
    first_step_locations: &[ItemLocationIndex],
    items: &mut [Item],
) {
    let mut count = 0;
    for (index, item) in items.iter_mut().enumerate() {
        if progression.steps[index].is_none()
            && !matches!(
                item,
                Item::Nothing
                    | Item::DungeonMap(_)
                    | Item::DungeonCompass(_)
                    | Item::OverworldMap(_)
                    | Item::OverworldCompass(_)
            )
            && !inputs
                .prize_locations
                .contains(&ItemLocationIndex(index as u32))
            && !first_step_locations.contains(&ItemLocationIndex(index as u32))
        {
            *item = Item::Nothing;
            count += 1;
        }
    }
    log::info!("Dropped {count} unneeded items");
}

/// Move items to later locations by swapping them with lower-tier items.
///
/// Each ordinary location has a level: the first step at whose start it is reachable, collecting
/// only the needed items of earlier steps. Locations reached only with every needed item have the
/// level after the last step, and locations not reached even then take no part, nor do
/// `first_step_locations`. A needed item may go to a location of at most its step's level, and an
/// unneeded item to any level. Each non-junk item, highest target level first and then highest
/// tier first, swaps with the lowest-tier item strictly below its own tier at the latest level
/// that is later than its current location's, if the placement settings allow both items at their
/// new locations.
///
/// Each step's inventory is unchanged, so the progression stays valid: a needed item stays
/// reachable at its step, and its partner only moves earlier. Swaps stay among reached
/// locations, so every location that was collectible remains so.
#[allow(clippy::too_many_arguments)]
pub fn delay_progression(
    catalog: &LogicCatalog,
    graph: &TraversalGraph,
    inputs: &GenerationInputs,
    key_setting: KeySetting,
    map_setting: MapPlacementSetting,
    progression: &Progression,
    first_step_locations: &[ItemLocationIndex],
    items: &mut [Item],
    rng: &mut impl Rng,
) -> Result<()> {
    let step_count = progression.step_count;
    let mut levels = vec![None; items.len()];
    let mut global = GlobalState::initialize(catalog, inputs);
    let mut local_states = vec![LocalStateReducer::default(); graph.outgoing.len()];
    local_states[graph.start_vertex_idx.0 as usize].insert(LocalState::initialize());
    let mut placements = vec![None; items.len()];
    let mut start_vertices = vec![graph.start_vertex_idx];
    for level in 0..=step_count {
        if level > 0 {
            for (index, &step) in progression.steps.iter().enumerate() {
                if step == Some(level - 1) {
                    placements[index] = Some(items[index]);
                }
            }
        }
        compute_closure(
            catalog,
            graph,
            inputs,
            &mut global,
            &mut local_states,
            &placements,
            std::mem::take(&mut start_vertices),
            HashSet::new(),
            |_, _| {},
            &mut (),
        )?;
        for (index, location_level) in levels.iter_mut().enumerate() {
            if location_level.is_none() && global.reachable_item_locations[index] {
                *location_level = Some(level);
            }
        }
    }

    let get_tier = |item: Item| catalog.item_tiers[&item.get_kind()];
    let key_scope = KeyScope::new(catalog, inputs, key_setting);
    let check_allowed = |item: Item, location: usize| {
        let location_idx = ItemLocationIndex(location as u32);
        match item {
            Item::SmallKey(_) | Item::BigKey(_) => {
                key_scope.check_item_allowed(catalog, inputs, item, location_idx)
            }
            Item::DungeonMap(_)
            | Item::DungeonCompass(_)
            | Item::OverworldMap(_)
            | Item::OverworldCompass(_) => {
                check_map_item_allowed(catalog, inputs, map_setting, item, location_idx)
            }
            _ => true,
        }
    };

    let mut level_locations = vec![Vec::new(); step_count + 1];
    for &location_idx in &inputs.ordinary_locations {
        let location = location_idx.0 as usize;
        if let Some(level) = levels[location]
            && !first_step_locations.contains(&location_idx)
        {
            level_locations[level].push(location);
        }
    }
    // Items are identified by their original locations.
    let mut movers = Vec::new();
    for locations in &level_locations {
        for &location in locations {
            if get_tier(items[location]) > ItemTier::Junk {
                movers.push(location);
            }
        }
    }
    movers.shuffle(rng);
    movers.sort_by_key(|&origin| {
        Reverse((
            progression.steps[origin].unwrap_or(step_count),
            get_tier(items[origin]),
        ))
    });
    let mut positions: Vec<usize> = (0..items.len()).collect();
    let mut origins = positions.clone();
    let mut count = 0;
    for origin in movers {
        let target = progression.steps[origin].unwrap_or(step_count);
        let from = positions[origin];
        let item = items[from];
        let tier = get_tier(item);
        let from_level = levels[from].unwrap();
        for level in (from_level + 1..=target).rev() {
            let mut best = Vec::new();
            let mut best_tier = tier;
            for &to in &level_locations[level] {
                let other_tier = get_tier(items[to]);
                if other_tier > best_tier
                    || other_tier == tier
                    || !check_allowed(item, to)
                    || !check_allowed(items[to], from)
                {
                    continue;
                }
                if other_tier < best_tier {
                    best.clear();
                    best_tier = other_tier;
                }
                best.push(to);
            }
            if !best.is_empty() {
                let to = best[rng.random_range(0..best.len())];
                let other = origins[to];
                items.swap(from, to);
                origins[to] = origin;
                origins[from] = other;
                positions[origin] = to;
                positions[other] = from;
                count += 1;
                break;
            }
        }
    }
    log::info!("Delayed {count} items");
    Ok(())
}
