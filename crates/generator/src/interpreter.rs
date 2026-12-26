//! Strat evaluation over a fixed global state and evolving local states.

use crate::{
    graph::{BUNNY_WORLD, TraversalEdge, TraversalEdgeIndex},
    inputs::SkillInputs,
    local_state_reducer::LocalStateReducer,
    state::{GlobalDependency, GlobalState, HealthState, LocalState, get_prize_items},
    traversal::TraversalRecorder,
};
use hashbrown::{HashMap, HashSet};
use logic_catalog::{
    Ammo, BottleContent, Effect, Equipment, Follower, FollowerMask, Form, LockKind, LogicCatalog,
    OcarinaState, PrizeKind, Requirement, Resource, UniqueItem,
};

/// Include implicit reads in consumables, ammunition, and source discovery.
pub(crate) fn collect_requirement_dependencies(
    catalog: &LogicCatalog,
    requirement: &Requirement,
    dependencies: &mut HashSet<GlobalDependency>,
) {
    use GlobalDependency as D;
    match requirement {
        Requirement::And(children) | Requirement::Or(children) => {
            for child in children {
                collect_requirement_dependencies(catalog, child, dependencies);
            }
        }
        Requirement::Item(item) => {
            dependencies.insert(D::Item(*item as usize));
        }
        Requirement::Equipment { equipment, .. } => {
            dependencies.insert(match equipment {
                Equipment::Sword => D::Sword,
                Equipment::Shield => D::Shield,
                Equipment::Glove => D::Glove,
                Equipment::Mail => D::Mail,
                Equipment::Boomerang => D::Boomerang,
            });
        }
        Requirement::Ocarina(_) => {
            dependencies.insert(D::Ocarina);
        }
        Requirement::Bottles(_) => {
            dependencies.insert(D::Bottles);
        }
        Requirement::BigKey(idx) => {
            dependencies.insert(D::BigKey(*idx));
        }
        Requirement::Flag(idx) => {
            dependencies.insert(D::Flag(*idx));
        }
        Requirement::Door(idx) => {
            dependencies.insert(D::Door(*idx));
            let door = catalog.door(*idx);
            if door.lock == LockKind::BigKey {
                dependencies.insert(D::BigKey(catalog.room(door.room_idx).dungeon_idx.unwrap()));
            }
        }
        Requirement::PrizeCount { kind, .. } => {
            for &item in get_prize_items(*kind) {
                dependencies.insert(D::Item(item as usize));
            }
        }
        Requirement::CrystalGoal(_) => {
            for &item in get_prize_items(PrizeKind::Crystal) {
                dependencies.insert(D::Item(item as usize));
            }
        }
        Requirement::UseAmmo { kind, .. } | Requirement::AmmoCapacity { kind, .. } => {
            dependencies.insert(match kind {
                Ammo::Bomb => D::Bombs,
                Ammo::Arrow | Ammo::SilverArrow => D::Arrows,
            });
        }
        Requirement::ResetForm {
            world,
            only_with_pearl,
        } if *world == BUNNY_WORLD || *only_with_pearl => {
            dependencies.insert(D::Item(UniqueItem::MoonPearl as usize));
        }
        Requirement::DungeonDeath(_) => {
            dependencies.extend([D::Health, D::Item(UniqueItem::MoonPearl as usize)]);
        }
        Requirement::UseMagic { .. } => {
            dependencies.extend([
                D::Magic,
                D::Item(UniqueItem::HalfMagic as usize),
                D::Bottles,
                D::BluePotion,
                D::GreenPotion,
            ]);
        }
        Requirement::Damage {
            allow_fairy_revival,
            ..
        } => {
            if *allow_fairy_revival {
                dependencies.insert(D::Fairy);
            }
            dependencies.extend([
                D::Health,
                D::Mail,
                D::Bottles,
                D::BluePotion,
                D::RedPotion,
                D::Item(UniqueItem::MoonPearl as usize),
            ]);
        }
        Requirement::Refill { resource, limit } => {
            // Known-source flags only suppress duplicate discoveries.
            if *limit > 0 && *resource == Resource::BottleContent(BottleContent::Fairy) {
                dependencies.insert(D::Item(UniqueItem::BugCatchingNet as usize));
            }
        }
        Requirement::UseBluePotion => {
            dependencies.extend([D::Bottles, D::BluePotion]);
        }
        Requirement::ResourceMissingAtMost { resource, .. } => match resource {
            Resource::Health => {
                dependencies.extend([D::Health, D::Bottles, D::BluePotion, D::RedPotion]);
            }
            Resource::Magic => {
                dependencies.extend([D::Magic, D::Bottles, D::BluePotion, D::GreenPotion]);
            }
            Resource::Bombs => {
                dependencies.insert(D::Bombs);
            }
            Resource::Arrows => {
                dependencies.insert(D::Arrows);
            }
            Resource::BottleContent(BottleContent::Fairy) => {
                dependencies.extend([D::Bottles, D::Fairy]);
            }
            Resource::BottleContent(BottleContent::RedPotion) => {
                dependencies.extend([D::Bottles, D::RedPotion]);
            }
            Resource::BottleContent(BottleContent::GreenPotion) => {
                dependencies.extend([D::Bottles, D::GreenPotion]);
            }
            Resource::BottleContent(BottleContent::BluePotion) => {
                dependencies.extend([D::Bottles, D::BluePotion]);
            }
            Resource::Rupees
            | Resource::BottleContent(BottleContent::Bee | BottleContent::GoldBee) => {}
        },
        Requirement::Free
        | Requirement::Never
        | Requirement::IsLink
        | Requirement::CanUseABItems
        | Requirement::ChangeForm { .. }
        | Requirement::ResetForm { .. }
        | Requirement::SetLink
        | Requirement::CanUseYItems
        | Requirement::LimitMagic(_)
        | Requirement::Pay(_)
        | Requirement::Tech(_)
        | Requirement::Notable(_)
        | Requirement::Proficiency { .. }
        | Requirement::ExchangeBottleForFairy
        | Requirement::Follower(_)
        | Requirement::LoseFollowers(_)
        | Requirement::ResetObstacles(_)
        | Requirement::ResetHealthToFull
        | Requirement::FakeWorld(_)
        | Requirement::SetFakeWorld(_)
        | Requirement::ObstacleCleared(_)
        | Requirement::ObstacleNotCleared(_) => {}
    }
}

/// Return whether a requirement reads any skill setting that differs between `first` and `second`.
pub fn check_skill_difference(
    requirement: &Requirement,
    first: &SkillInputs,
    second: &SkillInputs,
) -> bool {
    match requirement {
        Requirement::And(children) | Requirement::Or(children) => children
            .iter()
            .any(|child| check_skill_difference(child, first, second)),
        Requirement::Tech(idx)
        | Requirement::ChangeForm {
            tech: Some(idx), ..
        }
        | Requirement::DungeonDeath(idx) => {
            first.tech_enabled[idx.0 as usize] != second.tech_enabled[idx.0 as usize]
        }
        Requirement::Notable(idx) => {
            first.notable_enabled[idx.0 as usize] != second.notable_enabled[idx.0 as usize]
        }
        Requirement::Proficiency { tech_idx, minimum } => {
            (first.proficiency_levels[tech_idx.0 as usize] >= *minimum)
                != (second.proficiency_levels[tech_idx.0 as usize] >= *minimum)
        }
        Requirement::Damage { .. } => {
            first.can_convert_to_pearlless_link != second.can_convert_to_pearlless_link
        }
        _ => false,
    }
}

/// The first source of a discovery in a wave: the trail of the state that made it, and the edge.
#[derive(Clone, Copy, Debug)]
pub struct DiscoverySource {
    pub trail: u32,
    pub edge_idx: TraversalEdgeIndex,
}

/// Newly reachable item locations and permanent progress relative to the input snapshot, keyed
/// by the dependency each changes: an item location, flag, door, Ocarina activation, or refill
/// source. The normal traversal's closure loop applies them between waves; the global state is
/// not updated within a wave itself. Reached requirement discoveries are retained even when a
/// later requirement fails.
pub type GlobalDiscoveries = HashMap<GlobalDependency, DiscoverySource>;

/// The edge being evaluated, and the discoveries attributed to it.
pub struct EvaluationContext<'a> {
    pub edge_idx: TraversalEdgeIndex,
    pub discoveries: &'a mut GlobalDiscoveries,
}

impl EvaluationContext<'_> {
    /// Record a discovery made by the state with the given trail, keeping the wave's first
    /// source.
    fn discover(&mut self, target: GlobalDependency, trail: u32) {
        let edge_idx = self.edge_idx;
        self.discoveries
            .entry(target)
            .or_insert(DiscoverySource { trail, edge_idx });
    }
}

pub struct Interpreter<'a> {
    pub catalog: &'a LogicCatalog,
    pub skill: &'a SkillInputs,
    pub global: &'a GlobalState,
}

impl Interpreter<'_> {
    /// Evaluate an edge for a batch of local states at its source vertex.
    /// Report global discoveries as a requirement prefix succeeds, even if a later part fails.
    /// Insert successful states directly into to_states; return whether its metrics improved.
    /// Strat effects require the whole requirement to succeed. Each retained state is given the
    /// recorder's next trail ID and recorded.
    pub fn evaluate_edge<R: TraversalRecorder>(
        &self,
        edge_idx: TraversalEdgeIndex,
        edge: &TraversalEdge,
        states: LocalStateReducer,
        discoveries: &mut GlobalDiscoveries,
        to_states: &mut LocalStateReducer,
        recorder: &mut R,
    ) -> bool {
        let mut context = EvaluationContext {
            edge_idx,
            discoveries,
        };
        let states = self.evaluate_requirement(&edge.edge.requirement, states, &mut context);
        let mut improved = false;
        for mut state in states.into_states() {
            for effect in &edge.edge.effects {
                match *effect {
                    Effect::CollectItem(idx) => {
                        if !self.global.reachable_item_locations[idx.0 as usize] {
                            context.discover(GlobalDependency::ItemLocation(idx), state.trail);
                        }
                    }
                    Effect::ActivateOcarina => {
                        if self.global.ocarina != OcarinaState::Active {
                            context.discover(GlobalDependency::Ocarina, state.trail);
                        }
                    }
                    Effect::SetFlag(idx) => {
                        if !self.global.flags[idx.0 as usize] {
                            context.discover(GlobalDependency::Flag(idx), state.trail);
                        }
                    }
                    Effect::OpenDoor(idx) => {
                        if !self.global.unlocked_doors[idx.0 as usize] {
                            context.discover(GlobalDependency::Door(idx), state.trail);
                        }
                    }
                    Effect::ClearObstacle(idx) => state.cleared_obstacles |= 1 << idx.0,
                    Effect::ResetObstacle(idx) => state.cleared_obstacles &= !(1 << idx.0),
                    Effect::SetFollower(follower) => {
                        state.possible_followers.0 = match follower {
                            Some(follower) => 1 << follower as u8,
                            None => 0,
                        };
                    }
                }
            }
            let source_trail = state.trail;
            state.trail = recorder.get_next_trail();
            let recorded = if R::RECORDS_TRAILS {
                Some(state.clone())
            } else {
                None
            };
            let retained = to_states.insert(state);
            if retained && let Some(state) = recorded {
                recorder.record_trail(source_trail, edge_idx, state);
            }
            improved |= retained;
        }
        improved
    }

    /// Evaluate a requirement for a batch of local states, returning the successful outputs.
    /// Report global discoveries as a requirement prefix succeeds, even if a later part fails.
    pub fn evaluate_requirement(
        &self,
        requirement: &Requirement,
        mut states: LocalStateReducer,
        context: &mut EvaluationContext,
    ) -> LocalStateReducer {
        if states.get_states().is_empty() {
            return states;
        }
        let succeeds = match requirement {
            Requirement::Free | Requirement::Pay(_) => true,
            Requirement::ExchangeBottleForFairy => {
                // Every state of the batch reaches the exchange, so any can be its source.
                if !self.global.refills.fairy {
                    context.discover(GlobalDependency::Fairy, states.get_states()[0].trail);
                }
                true
            }
            Requirement::Never => false,
            Requirement::And(children) => {
                for child in children {
                    states = self.evaluate_requirement(child, states, context);
                    if states.get_states().is_empty() {
                        break;
                    }
                }
                return states;
            }
            Requirement::Or(children) => {
                let mut result = LocalStateReducer::default();
                for child in children {
                    for output in self
                        .evaluate_requirement(child, states.clone(), context)
                        .into_states()
                    {
                        result.insert(output);
                    }
                }
                return result;
            }
            Requirement::Item(item) => self.global.unique_items[*item as usize],
            Requirement::Ocarina(minimum) => self.global.ocarina >= *minimum,
            Requirement::Bottles(minimum) => self.global.bottles_owned >= *minimum,
            Requirement::BigKey(idx) => self.global.big_keys[idx.0 as usize],
            Requirement::Equipment {
                equipment,
                minimum_level,
            } => {
                let level = match equipment {
                    Equipment::Sword => self.global.sword_level,
                    Equipment::Shield => self.global.shield_level,
                    Equipment::Glove => self.global.glove_level,
                    Equipment::Mail => self.global.mail_level,
                    Equipment::Boomerang => self.global.boomerang_level,
                };
                level >= *minimum_level
            }
            Requirement::AmmoCapacity { kind, minimum } => {
                let capacity = match kind {
                    Ammo::Bomb => self.global.bomb_capacity,
                    Ammo::Arrow | Ammo::SilverArrow => self.global.arrow_capacity,
                };
                capacity >= *minimum
            }
            Requirement::Tech(idx) => self.skill.tech_enabled[idx.0 as usize],
            Requirement::Notable(idx) => self.skill.notable_enabled[idx.0 as usize],
            Requirement::Proficiency { tech_idx, minimum } => {
                self.skill.proficiency_levels[tech_idx.0 as usize] >= *minimum
            }
            Requirement::Flag(idx) => self.global.flags[idx.0 as usize],
            Requirement::PrizeCount { kind, minimum } => {
                self.global.count_prizes(*kind) >= *minimum
            }
            Requirement::CrystalGoal(_) => self.global.count_prizes(PrizeKind::Crystal) >= 7,
            Requirement::Door(idx) => {
                if self.global.unlocked_doors[idx.0 as usize] {
                    true
                } else {
                    let door = self.catalog.door(*idx);
                    if door.lock == LockKind::BigKey
                        && self.global.big_keys
                            [self.catalog.room(door.room_idx).dungeon_idx.unwrap().0 as usize]
                    {
                        // Every state of the batch can open the door, so any can be its source.
                        context
                            .discover(GlobalDependency::Door(*idx), states.get_states()[0].trail);
                        true
                    } else {
                        false
                    }
                }
            }
            // Almost every state has the common value, so avoid rebuilding the reducer.
            Requirement::FakeWorld(value) | Requirement::SetFakeWorld(value)
                if states
                    .get_states()
                    .iter()
                    .all(|state| state.fake_world == *value) =>
            {
                true
            }
            Requirement::IsLink
            | Requirement::CanUseABItems
            | Requirement::CanUseYItems
            | Requirement::ChangeForm { .. }
            | Requirement::ResetForm { .. }
            | Requirement::SetLink
            | Requirement::UseAmmo { .. }
            | Requirement::UseMagic { .. }
            | Requirement::Damage { .. }
            | Requirement::Refill { .. }
            | Requirement::UseBluePotion
            | Requirement::LimitMagic(_)
            | Requirement::ResourceMissingAtMost { .. }
            | Requirement::Follower(_)
            | Requirement::LoseFollowers(_)
            | Requirement::ResetObstacles(_)
            | Requirement::DungeonDeath(_)
            | Requirement::ResetHealthToFull
            | Requirement::FakeWorld(_)
            | Requirement::SetFakeWorld(_)
            | Requirement::ObstacleCleared(_)
            | Requirement::ObstacleNotCleared(_) => {
                let mut result = LocalStateReducer::default();
                for state in states.into_states() {
                    self.evaluate_local_requirement(requirement, state, context, &mut result);
                }
                return result;
            }
        };
        if succeeds {
            states
        } else {
            LocalStateReducer::default()
        }
    }

    /// Evaluate a local requirement for one input, inserting successes into the shared output.
    fn evaluate_local_requirement(
        &self,
        requirement: &Requirement,
        mut state: LocalState,
        context: &mut EvaluationContext,
        result: &mut LocalStateReducer,
    ) {
        let succeeds = match requirement {
            Requirement::IsLink => state.form == Form::Link,
            Requirement::CanUseABItems => state.form.can_use_ab_items(),
            Requirement::CanUseYItems => state.form.can_use_y_items(),
            Requirement::ChangeForm { from, to, tech } => {
                if tech.is_none_or(|idx| self.skill.tech_enabled[idx.0 as usize]) {
                    if state.form == *from {
                        state.form = *to;
                    } else if *from == Form::Bunny
                        && matches!(state.form, Form::Lonk | Form::Superbunny)
                    {
                        // Lonk and Superbunny can revert to Bunny at will, so a conversion from
                        // Bunny is open to them too, as an alternative to keeping their form.
                        let mut converted = state.clone();
                        converted.form = *to;
                        result.insert(converted);
                    }
                }
                true
            }
            Requirement::ResetForm {
                world,
                only_with_pearl,
            } => {
                let pearl = self.global.unique_items[UniqueItem::MoonPearl as usize];
                if !only_with_pearl || pearl {
                    state.form = if *world == BUNNY_WORLD && !pearl {
                        Form::Bunny
                    } else {
                        Form::Link
                    };
                }
                true
            }
            Requirement::SetLink => {
                state.form = Form::Link;
                true
            }
            Requirement::UseAmmo { kind, count } => {
                let (usage, capacity) = match kind {
                    Ammo::Arrow | Ammo::SilverArrow => {
                        (&mut state.arrows_used, self.global.arrow_usable_capacity)
                    }
                    Ammo::Bomb => (&mut state.bombs_used, self.global.bomb_usable_capacity),
                };
                // The progression analysis can evaluate states recorded with a higher capacity.
                if *count > u32::from(capacity.saturating_sub(*usage)) {
                    false
                } else {
                    *usage += *count as u8;
                    true
                }
            }
            Requirement::UseMagic {
                cost_per_use,
                num_uses,
            } => {
                let half_magic = self.global.unique_items[UniqueItem::HalfMagic as usize];
                let divisor = if half_magic { 2 } else { 1 };
                let cost_per_use = u64::from(*cost_per_use);
                let total_cost = (cost_per_use * u64::from(*num_uses)).div_ceil(divisor);
                if total_cost > 0 && self.global.magic_usable_capacity == 0 {
                    return;
                }
                let mut states = LocalStateReducer::default();
                states.insert(state);
                let mut completed_cost = 0;
                while !states.get_states().is_empty() {
                    // Batch all affordable uses up to the next required potion.
                    let usage = states.get_states()[0].magic_used;
                    let available =
                        u64::from(self.global.magic_usable_capacity.saturating_sub(usage));
                    let remaining_cost = total_cost - completed_cost;
                    if remaining_cost <= available {
                        for mut state in states.into_states() {
                            if remaining_cost > 0 {
                                state.magic_used += remaining_cost as u8;
                            }
                            result.insert(state);
                        }
                        return;
                    }

                    // Invert the rounded cumulative cost to find the last affordable use.
                    let completed_uses = (completed_cost + available) * divisor / cost_per_use;
                    let affordable_cost = (cost_per_use * completed_uses).div_ceil(divisor);
                    let next_cost = (cost_per_use * (completed_uses + 1)).div_ceil(divisor);
                    let cost = next_cost - affordable_cost;
                    if cost > u64::from(self.global.magic_usable_capacity) {
                        return;
                    }
                    completed_cost = next_cost;
                    let mut next = LocalStateReducer::default();
                    for state in states.into_states() {
                        for content in [BottleContent::BluePotion, BottleContent::GreenPotion] {
                            if let Some(mut refilled) = self.use_potion(&state, content) {
                                refilled.magic_used = cost as u8;
                                next.insert(refilled);
                                break;
                            }
                        }
                    }
                    states = next;
                }
                return;
            }
            Requirement::Damage {
                per_mail,
                hits,
                allow_fairy_revival,
                recovery,
            } => {
                let damage = per_mail[self.global.mail_level as usize];
                let pearl = self.global.unique_items[UniqueItem::MoonPearl as usize];
                let pearlless_link = self.skill.can_convert_to_pearlless_link;
                let mut states = LocalStateReducer::default();
                states.insert(state);
                for _ in 0..*hits {
                    let mut next = LocalStateReducer::default();
                    for mut state in states.into_states() {
                        let remaining = match state.health {
                            HealthState::Consumed(used) => {
                                self.global.health_capacity.saturating_sub(used)
                            }
                            HealthState::Remaining(remaining) => remaining,
                        };
                        if damage < u32::from(remaining) {
                            match &mut state.health {
                                HealthState::Consumed(used) => *used += damage as u8,
                                HealthState::Remaining(remaining) => *remaining -= damage as u8,
                            }
                            state.recover_from_damage(*recovery, pearl, pearlless_link);
                            next.insert(state);
                        } else {
                            if damage < u32::from(self.global.health_capacity) {
                                for content in [BottleContent::BluePotion, BottleContent::RedPotion]
                                {
                                    if let Some(mut healed) = self.use_potion(&state, content) {
                                        healed.health = HealthState::Consumed(damage as u8);
                                        healed.recover_from_damage(
                                            *recovery,
                                            pearl,
                                            pearlless_link,
                                        );
                                        next.insert(healed);
                                        break;
                                    }
                                }
                            }
                            if *allow_fairy_revival
                                && self.have_bottle_content(&state, BottleContent::Fairy)
                                && state.bottles_used < self.global.bottles_owned
                            {
                                state.bottles_used += 1;
                                state.health =
                                    HealthState::Remaining(self.global.health_capacity.min(56));
                                // Without the Pearl, revival restores Bunny if the backup Bunny
                                // flag is set, which routes do not track; only a Link that cannot
                                // have converted from Bunny is sure to have it clear.
                                state.form =
                                    if pearl || (state.form == Form::Link && !pearlless_link) {
                                        Form::Link
                                    } else {
                                        Form::Bunny
                                    };
                                next.insert(state);
                            }
                        }
                    }
                    states = next;
                    if states.get_states().is_empty() {
                        break;
                    }
                }
                for output in states.into_states() {
                    result.insert(output);
                }
                return;
            }
            Requirement::Refill { resource, limit } => {
                if *limit == 0 {
                    result.insert(state);
                    return;
                }
                match resource {
                    Resource::Health => {
                        // Sources that fill all 20 hearts, such as Great Fairies, are permanent.
                        if *limit >= 160 {
                            state.health = HealthState::Consumed(0);
                        }
                    }
                    // TODO: other sources only enable preparation; model their route refills once repeatability is identified.
                    Resource::Rupees => {}
                    Resource::Magic => {
                        if !self.global.refills.magic {
                            context.discover(GlobalDependency::Magic, state.trail);
                        }
                        // Pots refill only when Link enters the dungeon again, but returning to
                        // one in the same visit gains a route nothing except a change of pegs.
                        if *limit >= 128 {
                            state.magic_used = 0;
                        }
                    }
                    Resource::Bombs => {
                        if !self.global.refills.bombs {
                            context.discover(GlobalDependency::Bombs, state.trail);
                        }
                    }
                    Resource::Arrows => {
                        if !self.global.refills.arrows {
                            context.discover(GlobalDependency::Arrows, state.trail);
                        }
                    }
                    Resource::BottleContent(BottleContent::Bee | BottleContent::GoldBee) => {}
                    Resource::BottleContent(BottleContent::Fairy) => {
                        if state.form.can_use_y_items()
                            && self.global.unique_items[UniqueItem::BugCatchingNet as usize]
                            && !self.global.refills.fairy
                        {
                            context.discover(GlobalDependency::Fairy, state.trail);
                        }
                    }
                    Resource::BottleContent(content) => match content {
                        BottleContent::RedPotion => {
                            if !self.global.refills.red_potion {
                                context.discover(GlobalDependency::RedPotion, state.trail);
                            }
                        }
                        BottleContent::GreenPotion => {
                            if !self.global.refills.green_potion {
                                context.discover(GlobalDependency::GreenPotion, state.trail);
                            }
                        }
                        BottleContent::BluePotion => {
                            if !self.global.refills.blue_potion {
                                context.discover(GlobalDependency::BluePotion, state.trail);
                            }
                        }
                        _ => unreachable!(),
                    },
                }
                true
            }
            Requirement::UseBluePotion => {
                if state.bottles_used < self.global.bottles_owned
                    && self.have_bottle_content(&state, BottleContent::BluePotion)
                {
                    state.bottles_used += 1;
                    true
                } else {
                    false
                }
            }
            Requirement::LimitMagic(limit) => {
                let capacity = u32::from(self.global.magic_capacity);
                state.magic_used = state.magic_used.max(capacity.saturating_sub(*limit) as u8);
                true
            }
            Requirement::ResourceMissingAtMost { resource, count } => {
                let satisfied = match resource {
                    Resource::Health => match state.health {
                        HealthState::Consumed(used) => u32::from(used) <= *count,
                        HealthState::Remaining(_) => false,
                    },
                    Resource::Magic => {
                        self.global.refills.magic && u32::from(state.magic_used) <= *count
                    }
                    Resource::Bombs => {
                        self.global.refills.bombs && u32::from(state.bombs_used) <= *count
                    }
                    Resource::Arrows => {
                        self.global.refills.arrows && u32::from(state.arrows_used) <= *count
                    }
                    Resource::Rupees => true,
                    Resource::BottleContent(BottleContent::Bee | BottleContent::GoldBee) => true,
                    Resource::BottleContent(content) => {
                        let missing = if self.have_bottle_content(&state, *content) {
                            u32::from(state.bottles_used)
                        } else {
                            u32::from(self.global.bottles_owned)
                        };
                        missing <= *count
                    }
                };
                if satisfied {
                    result.insert(state);
                    return;
                }
                if *resource == Resource::Magic && self.global.magic_usable_capacity == 0 {
                    return;
                }
                let contents: &[BottleContent] = match resource {
                    Resource::Health => &[BottleContent::BluePotion, BottleContent::RedPotion],
                    Resource::Magic => &[BottleContent::BluePotion, BottleContent::GreenPotion],
                    _ => return,
                };
                for &content in contents {
                    if let Some(refilled) = self.use_potion(&state, content) {
                        result.insert(refilled);
                    }
                }
                return;
            }
            Requirement::Follower(follower) => {
                let bit = 1 << *follower as u8;
                if state.possible_followers.0 & bit == 0 {
                    false
                } else {
                    state.possible_followers.0 = bit;
                    true
                }
            }
            Requirement::LoseFollowers(mask) => {
                state.possible_followers.0 &= !mask.0;
                true
            }
            Requirement::ResetObstacles(_) => {
                state.cleared_obstacles = 0;
                true
            }
            Requirement::DungeonDeath(tech) => {
                // MaxHealthBasedSpawnHP ($09F4AC), indexed by heart capacity.
                const SPAWN_HEARTS: [u8; 21] = [
                    3, 3, 3, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 7, 8, 8, 8, 9, 9, 9, 10,
                ];
                state.health = HealthState::Remaining(
                    SPAWN_HEARTS[usize::from(self.global.health_capacity / 8)] * 8,
                );
                state.fairies_unavailable = true;
                state.cleared_obstacles = 0;
                // Blind and the Super Bomb are lost. Zelda and the Old Man change the spawn.
                state.possible_followers.0 &=
                    FollowerMask::make([Follower::Dwarf, Follower::PurpleChest]).0;
                if self.global.unique_items[UniqueItem::MoonPearl as usize]
                    || self.skill.tech_enabled[tech.0 as usize]
                {
                    state.form = Form::Link;
                }
                true
            }
            Requirement::ResetHealthToFull => {
                state.health = HealthState::Consumed(0);
                true
            }
            Requirement::FakeWorld(value) => state.fake_world == *value,
            Requirement::SetFakeWorld(value) => {
                state.fake_world = *value;
                true
            }
            Requirement::ObstacleCleared(idx) => state.cleared_obstacles & (1 << idx.0) != 0,
            Requirement::ObstacleNotCleared(idx) => state.cleared_obstacles & (1 << idx.0) == 0,
            _ => unreachable!(
                "state-independent and composite requirements are evaluated as a batch"
            ),
        };
        if succeeds {
            result.insert(state);
        }
    }

    /// Called only when a health or magic requirement cannot succeed without a refill.
    pub(crate) fn use_potion(
        &self,
        state: &LocalState,
        content: BottleContent,
    ) -> Option<LocalState> {
        if state.bottles_used >= self.global.bottles_owned
            || !self.have_bottle_content(state, content)
        {
            return None;
        }
        let mut refilled = state.clone();
        match content {
            BottleContent::BluePotion => {
                refilled.health = HealthState::Consumed(0);
                refilled.magic_used = 0;
            }
            BottleContent::RedPotion => refilled.health = HealthState::Consumed(0),
            BottleContent::GreenPotion => refilled.magic_used = 0,
            _ => return None,
        }
        refilled.bottles_used += 1;
        Some(refilled)
    }

    pub(crate) fn have_bottle_content(&self, state: &LocalState, content: BottleContent) -> bool {
        match content {
            BottleContent::RedPotion => self.global.refills.red_potion,
            BottleContent::GreenPotion => self.global.refills.green_potion,
            BottleContent::BluePotion => self.global.refills.blue_potion,
            BottleContent::Fairy => self.global.refills.fairy && !state.fairies_unavailable,
            BottleContent::Bee | BottleContent::GoldBee => false,
        }
    }
}
