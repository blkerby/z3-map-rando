//! One candidate of logical item placement.

use crate::{
    graph::TraversalGraph,
    inputs::{GenerationInputs, InvalidSettings},
    local_state_reducer::LocalStateReducer,
    state::{GlobalState, LocalState},
    traversal::compute_closure,
};
use anyhow::Result;
use common_types::Item;
use hashbrown::HashSet;
use logic_catalog::{ItemLocationIndex, LogicCatalog};
use rand::{
    Rng,
    seq::{IndexedRandom, SliceRandom},
};
use seed_data::{
    DungeonItemPlacement, StartingBoomerang, StartingBow, StartingGlove, StartingMail,
    StartingShield, StartingSword,
};

const FAIRY_UPGRADE_ITEMS: [Item; 8] = [
    Item::Boomerang,
    Item::Mail,
    Item::Shield,
    Item::Sword,
    Item::Bow,
    Item::Glove,
    Item::BombCapacityUpgrade,
    Item::ArrowCapacityUpgrade,
];

/// Choose an upgrade item for each Great Fairy location sequentially and uniformly from the
/// eligible upgrade classes, allowing a class to repeat when enough copies remain to satisfy its
/// prerequisite outside the fairies, and leaving a copy of each first-step item. Fall back to
/// `Item::Nothing` when no eligible upgrade remains.
pub fn select_fairy_upgrades(
    inputs: &GenerationInputs,
    rng: &mut impl Rng,
) -> Result<Vec<(ItemLocationIndex, Item)>> {
    let equipment = &inputs.starting_state.equipment;
    let resources = &inputs.starting_state.resources;
    let mut remaining = [0_usize; 8];
    for (index, &upgrade) in FAIRY_UPGRADE_ITEMS.iter().enumerate() {
        let mut pool_count = 0_usize;
        for &item in &inputs.ordinary_pool {
            if item == upgrade {
                pool_count += 1;
            }
        }
        let has_prereq = match upgrade {
            Item::Boomerang => equipment.boomerang != StartingBoomerang::None,
            Item::Mail => equipment.mail != StartingMail::Green,
            Item::Shield => equipment.shield != StartingShield::None,
            Item::Sword => equipment.sword != StartingSword::None,
            Item::Bow => equipment.bow != StartingBow::None,
            Item::Glove => equipment.glove != StartingGlove::None,
            Item::BombCapacityUpgrade => resources.bomb_capacity > 0,
            Item::ArrowCapacityUpgrade => resources.arrow_capacity > 0,
            _ => false,
        };
        remaining[index] = if has_prereq && !inputs.first_step_items.contains(&upgrade) {
            pool_count
        } else {
            pool_count.saturating_sub(1)
        };
    }
    let mut nothing_count = 0_usize;
    for &item in &inputs.ordinary_pool {
        if item == Item::Nothing {
            nothing_count += 1;
        }
    }

    let mut locations = inputs.fairy_locations.clone();
    locations.shuffle(rng);
    let mut selected = Vec::with_capacity(locations.len());
    for location_idx in locations {
        let mut eligible = Vec::new();
        for (index, &count) in remaining.iter().enumerate() {
            if count > 0 {
                eligible.push(index);
            }
        }
        let item = if !eligible.is_empty() {
            let class_index = eligible[rng.random_range(0..eligible.len())];
            remaining[class_index] -= 1;
            FAIRY_UPGRADE_ITEMS[class_index]
        } else if nothing_count > 0 {
            nothing_count -= 1;
            Item::Nothing
        } else {
            return Err(InvalidSettings(
                "item pool has no eligible Great Fairy upgrades or empty slots".to_owned(),
            )
            .into());
        };
        selected.push((location_idx, item));
    }
    Ok(selected)
}

/// Return whether the setting allows a Map or Compass at an ordinary location.
pub fn check_map_item_allowed(
    catalog: &LogicCatalog,
    inputs: &GenerationInputs,
    item: Item,
    location_idx: ItemLocationIndex,
) -> bool {
    // The item's dungeon, or none for an overworld one, and its world.
    let (dungeon_idx, world) = match item {
        Item::DungeonMap(room_id) | Item::DungeonCompass(room_id) => {
            let dungeon_idx = inputs.dungeon_indices[&room_id];
            let room = catalog.dungeons[dungeon_idx.0 as usize];
            (Some(dungeon_idx), inputs.interior_worlds[room.0 as usize])
        }
        Item::OverworldMap(world) | Item::OverworldCompass(world) => (None, Some(world)),
        _ => unreachable!("not a Map or Compass: {item:?}"),
    };
    let location_world = Some(inputs.get_location_world(catalog, location_idx));
    let map_setting = match item {
        Item::DungeonMap(_) | Item::OverworldMap(_) => inputs.dungeon_items.maps,
        _ => inputs.dungeon_items.compasses,
    };
    match map_setting {
        DungeonItemPlacement::Dungeon | DungeonItemPlacement::Overworld => {
            let vertex_idx = catalog.item_location(location_idx).vertex_idx;
            let room = catalog.room(catalog.vertex(vertex_idx).room_idx);
            if room.dungeon_idx.is_some() {
                room.dungeon_idx == dungeon_idx
            } else {
                location_world == world
                    && (dungeon_idx.is_none() || map_setting == DungeonItemPlacement::Overworld)
            }
        }
        DungeonItemPlacement::World => location_world == world,
        DungeonItemPlacement::Anywhere => true,
    }
}

/// An accepted candidate updates the state; rejection leaves it unchanged.
pub enum PlacementStep {
    Accepted,
    Failed(&'static str),
}

#[derive(Clone, Debug)]
pub struct PlacementState {
    /// Already-placed items indexed by ItemLocationIndex; None is an unfilled slot.
    pub placements: Vec<Option<Item>>,
    /// Remaining unplaced ordinary items; starts as the full pool for each attempt.
    pub ordinary_pool: Vec<Item>,
    /// Locations of the first-step items, chosen in the first wave.
    pub first_step_locations: Vec<ItemLocationIndex>,
    pub global: GlobalState,
    /// Retained routes indexed by VertexIndex, cloned and committed with inventory.
    pub local_states: Vec<LocalStateReducer>,
}

impl PlacementState {
    /// Start a fresh attempt with the supplied keys, Great Fairy upgrades, and prizes, then place
    /// each Map and Compass uniformly among the empty ordinary locations of its scope (see
    /// [`check_map_item_allowed`]). Return `None` if one has no location left, or if the first
    /// wave has too few locations for the first-step items.
    /// Assigned items enter inventory only through normal collection closure.
    #[allow(clippy::too_many_arguments)]
    pub fn initialize(
        catalog: &LogicCatalog,
        graph: &TraversalGraph,
        inputs: &GenerationInputs,
        keys: &[(ItemLocationIndex, Item)],
        fairy_items: &[(ItemLocationIndex, Item)],
        prizes: &[(ItemLocationIndex, Item)],
        rng: &mut impl Rng,
    ) -> Result<Option<Self>> {
        let mut placements = vec![None; catalog.item_locations.len()];
        let mut ordinary_pool = inputs.ordinary_pool.clone();
        for &(location_idx, item) in fairy_items {
            placements[location_idx.0 as usize] = Some(item);
            let pool_index = ordinary_pool
                .iter()
                .position(|&pool_item| pool_item == item)
                .unwrap();
            ordinary_pool.swap_remove(pool_index);
        }
        for &(location_idx, item) in keys {
            placements[location_idx.0 as usize] = Some(item);
        }
        for &(location_idx, item) in prizes {
            placements[location_idx.0 as usize] = Some(item);
        }
        for &item in &inputs.map_items {
            let mut locations = Vec::new();
            for &location in &inputs.ordinary_locations {
                if placements[location.0 as usize].is_none()
                    && check_map_item_allowed(catalog, inputs, item, location)
                {
                    locations.push(location);
                }
            }
            let Some(&location) = locations.choose(rng) else {
                return Ok(None);
            };
            placements[location.0 as usize] = Some(item);
        }
        let mut global = GlobalState::initialize(catalog, inputs);
        let mut local_states = vec![LocalStateReducer::default(); graph.outgoing.len()];
        local_states[graph.start_vertex_idx.0 as usize].insert(LocalState::initialize());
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
            &mut (),
        )?;
        let state = Self {
            placements,
            ordinary_pool,
            first_step_locations: Vec::new(),
            global,
            local_states,
        };
        if state.list_open_locations(inputs).len() < inputs.first_step_items.len() {
            log::info!("Rejected placement: too few first-wave locations for the first-step items");
            return Ok(None);
        }
        Ok(Some(state))
    }

    /// Sample and evaluate one candidate from committed closure state.
    /// The caller owns candidate retries, wave sequencing, and attempts with fresh keys.
    pub fn place_items(
        &mut self,
        catalog: &LogicCatalog,
        graph: &TraversalGraph,
        inputs: &GenerationInputs,
        rng: &mut impl Rng,
    ) -> Result<PlacementStep> {
        let mut candidate = self.clone();
        if candidate.place_ordinary_items(inputs, rng) == 0 {
            return Ok(PlacementStep::Failed(
                "no collectible unfilled ordinary locations remain",
            ));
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
            &mut (),
        )?;
        if check_candidate_progression(self, &candidate) {
            *self = candidate;
            Ok(PlacementStep::Accepted)
        } else {
            Ok(PlacementStep::Failed(
                "candidate did not expose another collectible item location",
            ))
        }
    }

    /// List the collectible unfilled ordinary locations in catalog order.
    fn list_open_locations(&self, inputs: &GenerationInputs) -> Vec<ItemLocationIndex> {
        let mut locations = Vec::new();
        for &location_idx in &inputs.ordinary_locations {
            let index = location_idx.0 as usize;
            if self.global.reachable_item_locations[index] && self.placements[index].is_none() {
                locations.push(location_idx);
            }
        }
        locations
    }

    /// Fill remaining collectible ordinary slots; return the number filled. The first wave places
    /// the first-step items at random slots. The other slots are filled in catalog order.
    fn place_ordinary_items(&mut self, inputs: &GenerationInputs, rng: &mut impl Rng) -> usize {
        let mut locations = self.list_open_locations(inputs);
        let count = locations.len();
        if self.first_step_locations.is_empty() {
            for &item in &inputs.first_step_items {
                let location_idx = locations.remove(rng.random_range(0..locations.len()));
                let pool_index = self
                    .ordinary_pool
                    .iter()
                    .position(|&pool_item| pool_item == item)
                    .unwrap();
                self.ordinary_pool.swap_remove(pool_index);
                self.placements[location_idx.0 as usize] = Some(item);
                self.first_step_locations.push(location_idx);
            }
        }
        let items = sample_weighted_items(&mut self.ordinary_pool, locations.len(), inputs, rng);
        for (location_idx, item) in locations.into_iter().zip(items) {
            self.placements[location_idx.0 as usize] = Some(item);
        }
        count
    }
}

/// Sample `count` items without replacement, each draw choosing a remaining item with probability
/// proportional to its kind's weight, and remove them from the pool.
/// Requires `count <= pool.len()`; the remaining items may be reordered.
fn sample_weighted_items(
    pool: &mut Vec<Item>,
    count: usize,
    inputs: &GenerationInputs,
    rng: &mut impl Rng,
) -> Vec<Item> {
    let mut weights = Vec::with_capacity(pool.len());
    for item in pool.iter() {
        weights.push(inputs.item_weights[&item.get_kind()]);
    }
    let mut items = Vec::with_capacity(count);
    for _ in 0..count {
        let mut total = 0.0;
        for &weight in &weights {
            total += weight;
        }
        let mut target = rng.random_range(0.0..total);
        // Rounding can leave `target` past the last weight; the last item then takes the draw.
        let mut index = pool.len() - 1;
        for (i, &weight) in weights.iter().enumerate() {
            if target < weight {
                index = i;
                break;
            }
            target -= weight;
        }
        weights.swap_remove(index);
        items.push(pool.swap_remove(index));
    }
    items
}

/// Reachability only grows; accept new collection actions or a fully collectible world.
fn check_candidate_progression(committed: &PlacementState, candidate: &PlacementState) -> bool {
    !candidate.global.reachable_item_locations.contains(&false)
        || candidate.global.reachable_item_locations != committed.global.reachable_item_locations
}
