//! Inventory and route-local state for normal logical traversal.

use crate::inputs::GenerationInputs;
use anyhow::{Result, bail};
use common_types::{Item, ItemKind};
use logic_catalog::{
    DamageRecovery, DoorIndex, DungeonIndex, FlagIndex, FollowerMask, Form, ItemLocationIndex,
    LogicCatalog, OcarinaState, PrizeKind, UniqueItem,
};
use seed_data::{StartingBottle, StartingOcarina};

/// Mutable global reads that can change an edge's results or discoveries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GlobalDependency {
    Item(usize),
    Sword,
    Shield,
    Glove,
    Mail,
    Boomerang,
    Ocarina,
    BigKey(DungeonIndex),
    Door(DoorIndex),
    Flag(FlagIndex),
    ItemLocation(ItemLocationIndex),
    Health,
    Magic,
    Bombs,
    Arrows,
    Bottles,
    RedPotion,
    GreenPotion,
    BluePotion,
    Fairy,
}

/// Permanent inventory and progress, held fixed during a traversal wave.
#[derive(Clone, Debug)]
pub struct GlobalState {
    pub unique_items: [bool; UniqueItem::COUNT],
    /// Acquired levels: Sword 0..=4, Shield 0..=3, Glove 0..=2,
    /// Mail 0..=2 (zero is Green Mail), and Boomerang 0..=2.
    pub sword_level: u8,
    pub shield_level: u8,
    pub glove_level: u8,
    pub mail_level: u8,
    pub boomerang_level: u8,
    pub ocarina: OcarinaState,

    /// Health in eighths of a heart.
    pub health_capacity: u8,
    /// Magic in normalized catalog units.
    pub magic_capacity: u8,
    pub bomb_capacity: u8,
    pub arrow_capacity: u8,
    pub bomb_upgrade_size: u8,
    pub arrow_upgrade_size: u8,
    /// Derived from physical capacity and the independently obtained refill flags.
    pub magic_usable_capacity: u8,
    pub bomb_usable_capacity: u8,
    pub arrow_usable_capacity: u8,
    /// Pieces toward the next heart container, 0..=3.
    pub heart_pieces: u8,
    pub bottles_owned: u8,
    pub refills: RefillFlags,

    /// Owned Big Keys, indexed by catalog DungeonIndex.
    pub big_keys: Vec<bool>,
    /// Permanent door access, indexed by catalog DoorIndex, regardless of mechanism.
    /// Collecting a Small Key resolves its stable DoorId and sets the same bit as OpenDoor.
    pub unlocked_doors: Vec<bool>,
    /// Permanent progress flags, indexed by catalog FlagIndex.
    pub flags: Vec<bool>,
    /// Locations with an executable collection action, indexed by ItemLocationIndex.
    /// The normal traversal's closure loop records discoveries between waves,
    /// including unfilled locations.
    pub reachable_item_locations: Vec<bool>,
    /// Locations whose placed items have been applied, indexed by ItemLocationIndex.
    /// Reachable unfilled locations remain uncollected.
    pub collected_item_locations: Vec<bool>,
}

/// Return the items a prize count counts.
pub(crate) fn get_prize_items(kind: PrizeKind) -> &'static [UniqueItem] {
    match kind {
        PrizeKind::Pendant => &[
            UniqueItem::PendantOfCourage,
            UniqueItem::PendantOfWisdom,
            UniqueItem::PendantOfPower,
        ],
        PrizeKind::Crystal => &[
            UniqueItem::Crystal1,
            UniqueItem::Crystal2,
            UniqueItem::Crystal3,
            UniqueItem::Crystal4,
            UniqueItem::Crystal5,
            UniqueItem::Crystal6,
            UniqueItem::Crystal7,
        ],
    }
}

impl GlobalState {
    pub fn count_prizes(&self, kind: PrizeKind) -> u8 {
        let mut count = 0;
        for &item in get_prize_items(kind) {
            if self.unique_items[item as usize] {
                count += 1;
            }
        }
        count
    }

    /// Begin with the configured inventory and resources, with Zelda already rescued, and with
    /// the Pyramid hole open for Fast Ganon.
    pub fn initialize(catalog: &LogicCatalog, inputs: &GenerationInputs) -> Self {
        let starting = &inputs.starting_state;
        let mut flags = Vec::with_capacity(catalog.flags.len());
        for flag in &catalog.flags {
            flags.push(
                flag == "GameStateZelda" || inputs.endgame.fast_ganon && flag == "OpenedPyramid",
            );
        }
        let mut state = Self {
            unique_items: [false; UniqueItem::COUNT],
            sword_level: 0,
            shield_level: 0,
            glove_level: 0,
            mail_level: 0,
            boomerang_level: 0,
            ocarina: OcarinaState::Missing,
            health_capacity: starting.resources.heart_capacity * 8,
            magic_capacity: 128,
            bomb_capacity: starting.resources.bomb_capacity,
            arrow_capacity: starting.resources.arrow_capacity,
            bomb_upgrade_size: inputs.bomb_upgrade_size,
            arrow_upgrade_size: inputs.arrow_upgrade_size,
            magic_usable_capacity: 0,
            bomb_usable_capacity: 0,
            arrow_usable_capacity: 0,
            heart_pieces: 0,
            bottles_owned: 0,
            refills: RefillFlags::default(),
            big_keys: vec![false; catalog.dungeons.len()],
            unlocked_doors: vec![false; catalog.doors.len()],
            flags,
            reachable_item_locations: vec![false; catalog.item_locations.len()],
            collected_item_locations: vec![false; catalog.item_locations.len()],
        };
        for (item, count) in starting.equipment.count_items() {
            for _ in 0..count {
                state.grant_non_key_item(item);
            }
        }
        let r = &starting.resources;
        for bottle in [r.bottle_1, r.bottle_2, r.bottle_3, r.bottle_4] {
            if bottle != StartingBottle::None {
                state.grant_non_key_item(ItemKind::Bottle);
            }
        }
        if starting.equipment.ocarina == StartingOcarina::Active {
            state.ocarina = OcarinaState::Active;
        }
        state
    }

    /// Own every item at its highest level, with the largest capacities, all four bottles,
    /// every refill source, Big Key, unlocked door, and flag.
    pub fn initialize_full(catalog: &LogicCatalog) -> Self {
        let mut state = Self {
            unique_items: [true; UniqueItem::COUNT],
            sword_level: 4,
            shield_level: 3,
            glove_level: 2,
            mail_level: 2,
            boomerang_level: 2,
            ocarina: OcarinaState::Active,
            health_capacity: 160,
            magic_capacity: 128,
            bomb_capacity: 99,
            arrow_capacity: 99,
            bomb_upgrade_size: 0,
            arrow_upgrade_size: 0,
            magic_usable_capacity: 0,
            bomb_usable_capacity: 0,
            arrow_usable_capacity: 0,
            heart_pieces: 0,
            bottles_owned: 4,
            refills: RefillFlags {
                magic: true,
                bombs: true,
                arrows: true,
                red_potion: true,
                green_potion: true,
                blue_potion: true,
                fairy: true,
            },
            big_keys: vec![true; catalog.dungeons.len()],
            unlocked_doors: vec![true; catalog.doors.len()],
            flags: vec![true; catalog.flags.len()],
            reachable_item_locations: vec![false; catalog.item_locations.len()],
            collected_item_locations: vec![false; catalog.item_locations.len()],
        };
        state.update_usable_capacities();
        state
    }

    /// Collect a placed item into inventory, returning an error for already-collected locations.
    /// The pickup location determines Big Key scope; Small Keys carry their door identity.
    /// Return the changed scheduling key, excluding duplicate or capped capabilities.
    /// One-time resource refills and initial bottle contents have no logical effect.
    pub(crate) fn collect_item(
        &mut self,
        inputs: &GenerationInputs,
        item: Item,
        location_idx: ItemLocationIndex,
    ) -> Result<Option<GlobalDependency>> {
        use GlobalDependency as D;
        let collected = &mut self.collected_item_locations[location_idx.0 as usize];
        if *collected {
            bail!("item location {location_idx:?} has already been collected");
        }
        *collected = true;
        Ok(match item {
            Item::SmallKey(door_id) => {
                let door_idx = inputs.door_indices[&door_id];
                let unlocked = &mut self.unlocked_doors[door_idx.0 as usize];
                if !*unlocked {
                    *unlocked = true;
                    Some(D::Door(door_idx))
                } else {
                    None
                }
            }
            Item::BigKey(room_id) => {
                let dungeon_idx = inputs.dungeon_indices[&room_id];
                let owned = &mut self.big_keys[dungeon_idx.0 as usize];
                if !*owned {
                    *owned = true;
                    Some(D::BigKey(dungeon_idx))
                } else {
                    None
                }
            }
            _ => self.grant_non_key_item(item.get_kind()),
        })
    }

    /// Grant an assumed non-key inventory item without collecting a location.
    pub(crate) fn grant_non_key_item(&mut self, kind: ItemKind) -> Option<GlobalDependency> {
        use GlobalDependency as D;
        let previous_bomb_capacity = self.bomb_capacity;
        let previous_arrow_capacity = self.arrow_capacity;
        let previous_bomb_usable_capacity = self.bomb_usable_capacity;
        let previous_arrow_usable_capacity = self.arrow_usable_capacity;
        let dependency = match kind {
            ItemKind::Sword if self.sword_level < 4 => {
                self.sword_level += 1;
                Some(D::Sword)
            }
            ItemKind::Shield if self.shield_level < 3 => {
                self.shield_level += 1;
                Some(D::Shield)
            }
            ItemKind::Glove if self.glove_level < 2 => {
                self.glove_level += 1;
                Some(D::Glove)
            }
            ItemKind::Mail if self.mail_level < 2 => {
                self.mail_level += 1;
                Some(D::Mail)
            }
            ItemKind::Boomerang if self.boomerang_level < 2 => {
                self.boomerang_level += 1;
                Some(D::Boomerang)
            }
            ItemKind::Ocarina if self.ocarina == OcarinaState::Missing => {
                self.ocarina = OcarinaState::Inactive;
                Some(D::Ocarina)
            }
            ItemKind::HeartContainer if self.health_capacity < 160 => {
                self.health_capacity = (self.health_capacity + 8).min(160);
                Some(D::Health)
            }
            ItemKind::PieceOfHeart => {
                self.heart_pieces += 1;
                if self.heart_pieces == 4 {
                    self.heart_pieces = 0;
                    if self.health_capacity < 160 {
                        self.health_capacity = (self.health_capacity + 8).min(160);
                        Some(D::Health)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            ItemKind::BombCapacityUpgrade => {
                self.bomb_capacity = (self.bomb_capacity + self.bomb_upgrade_size).min(99);
                Some(D::Bombs)
            }
            ItemKind::ArrowCapacityUpgrade => {
                self.arrow_capacity = (self.arrow_capacity + self.arrow_upgrade_size).min(99);
                Some(D::Arrows)
            }
            // These receipts all create a bottle, including the filled-bottle items.
            ItemKind::Bottle
            | ItemKind::Bee
            | ItemKind::Fairy
            | ItemKind::GoldBee
            | ItemKind::RedPotion
            | ItemKind::GreenPotion
            | ItemKind::BluePotion => {
                if self.bottles_owned < 4 {
                    self.bottles_owned += 1;
                    Some(D::Bottles)
                } else {
                    None
                }
            }
            ItemKind::FireRod => Some(D::Item(UniqueItem::FireRod as usize)),
            ItemKind::IceRod => Some(D::Item(UniqueItem::IceRod as usize)),
            ItemKind::Hammer => Some(D::Item(UniqueItem::Hammer as usize)),
            ItemKind::Hookshot => Some(D::Item(UniqueItem::Hookshot as usize)),
            ItemKind::Bow if !self.unique_items[UniqueItem::Bow as usize] => {
                Some(D::Item(UniqueItem::Bow as usize))
            }
            ItemKind::Bow => Some(D::Item(UniqueItem::SilverArrows as usize)),
            ItemKind::MagicPowder => Some(D::Item(UniqueItem::MagicPowder as usize)),
            ItemKind::Bombos => Some(D::Item(UniqueItem::Bombos as usize)),
            ItemKind::Ether => Some(D::Item(UniqueItem::Ether as usize)),
            ItemKind::Quake => Some(D::Item(UniqueItem::Quake as usize)),
            ItemKind::Lamp => Some(D::Item(UniqueItem::Lamp as usize)),
            ItemKind::Shovel => Some(D::Item(UniqueItem::Shovel as usize)),
            ItemKind::CaneOfSomaria => Some(D::Item(UniqueItem::CaneOfSomaria as usize)),
            ItemKind::CaneOfByrna => Some(D::Item(UniqueItem::CaneOfByrna as usize)),
            ItemKind::Cape => Some(D::Item(UniqueItem::Cape as usize)),
            ItemKind::MagicMirror => Some(D::Item(UniqueItem::MagicMirror as usize)),
            ItemKind::BookOfMudora => Some(D::Item(UniqueItem::BookOfMudora as usize)),
            ItemKind::Flippers => Some(D::Item(UniqueItem::Flippers as usize)),
            ItemKind::MoonPearl => Some(D::Item(UniqueItem::MoonPearl as usize)),
            ItemKind::BugCatchingNet => Some(D::Item(UniqueItem::BugCatchingNet as usize)),
            ItemKind::Mushroom => Some(D::Item(UniqueItem::Mushroom as usize)),
            ItemKind::PegasusBoots => Some(D::Item(UniqueItem::PegasusBoots as usize)),
            ItemKind::HalfMagic => Some(D::Item(UniqueItem::HalfMagic as usize)),
            ItemKind::PendantOfCourage => Some(D::Item(UniqueItem::PendantOfCourage as usize)),
            ItemKind::PendantOfWisdom => Some(D::Item(UniqueItem::PendantOfWisdom as usize)),
            ItemKind::PendantOfPower => Some(D::Item(UniqueItem::PendantOfPower as usize)),
            ItemKind::Crystal1 => Some(D::Item(UniqueItem::Crystal1 as usize)),
            ItemKind::Crystal2 => Some(D::Item(UniqueItem::Crystal2 as usize)),
            ItemKind::Crystal3 => Some(D::Item(UniqueItem::Crystal3 as usize)),
            ItemKind::Crystal4 => Some(D::Item(UniqueItem::Crystal4 as usize)),
            ItemKind::Crystal5 => Some(D::Item(UniqueItem::Crystal5 as usize)),
            ItemKind::Crystal6 => Some(D::Item(UniqueItem::Crystal6 as usize)),
            ItemKind::Crystal7 => Some(D::Item(UniqueItem::Crystal7 as usize)),
            ItemKind::Triforce => Some(D::Item(UniqueItem::Triforce as usize)),
            ItemKind::SmallKey
            | ItemKind::BigKey
            | ItemKind::Sword
            | ItemKind::Shield
            | ItemKind::Glove
            | ItemKind::Mail
            | ItemKind::Boomerang
            | ItemKind::Ocarina
            | ItemKind::HeartContainer
            | ItemKind::Arrow
            | ItemKind::TenArrows
            | ItemKind::Bomb
            | ItemKind::ThreeBombs
            | ItemKind::TenBombs
            | ItemKind::Heart
            | ItemKind::SmallMagic
            | ItemKind::OneRupee
            | ItemKind::FiveRupees
            | ItemKind::TwentyRupees
            | ItemKind::FiftyRupees
            | ItemKind::OneHundredRupees
            | ItemKind::ThreeHundredRupees
            | ItemKind::DungeonMap
            | ItemKind::DungeonCompass
            | ItemKind::OverworldMap
            | ItemKind::OverworldCompass
            | ItemKind::Nothing => None,
        };
        self.update_usable_capacities();
        match dependency {
            Some(D::Item(idx)) => {
                if !self.unique_items[idx] {
                    self.unique_items[idx] = true;
                    dependency
                } else {
                    None
                }
            }
            Some(D::Bombs)
                if self.bomb_usable_capacity == previous_bomb_usable_capacity
                    && self.bomb_capacity == previous_bomb_capacity =>
            {
                None
            }
            Some(D::Arrows)
                if self.arrow_usable_capacity == previous_arrow_usable_capacity
                    && self.arrow_capacity == previous_arrow_capacity =>
            {
                None
            }
            _ => dependency,
        }
    }

    /// Apply a discovery: an item location, flag, door, Ocarina activation, or refill source.
    /// Usable capacities are not updated.
    pub fn apply_discovery(&mut self, discovery: GlobalDependency) {
        use GlobalDependency as D;
        match discovery {
            D::ItemLocation(idx) => self.reachable_item_locations[idx.0 as usize] = true,
            D::Flag(idx) => self.flags[idx.0 as usize] = true,
            D::Door(idx) => self.unlocked_doors[idx.0 as usize] = true,
            D::Ocarina => self.ocarina = OcarinaState::Active,
            D::Magic => self.refills.magic = true,
            D::Bombs => self.refills.bombs = true,
            D::Arrows => self.refills.arrows = true,
            D::RedPotion => self.refills.red_potion = true,
            D::GreenPotion => self.refills.green_potion = true,
            D::BluePotion => self.refills.blue_potion = true,
            D::Fairy => self.refills.fairy = true,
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

    /// Obtaining a source remains meaningful even when the physical capacity is zero.
    pub fn update_usable_capacities(&mut self) {
        self.magic_usable_capacity = if self.refills.magic {
            self.magic_capacity
        } else {
            0
        };
        self.bomb_usable_capacity = if self.refills.bombs {
            self.bomb_capacity
        } else {
            0
        };
        self.arrow_usable_capacity = if self.refills.arrows {
            self.arrow_capacity
        } else {
            0
        };
    }
}

/// Obtained preparation sources, independent of current resource capacities.
/// Bottle sources never replenish the current route's bottle-use budget.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RefillFlags {
    pub magic: bool,
    pub bombs: bool,
    pub arrows: bool,
    pub red_potion: bool,
    pub green_potion: bool,
    pub blue_potion: bool,
    pub fairy: bool,
}

/// The trail ID of a state with no trail record, such as the initial state.
pub const NO_TRAIL: u32 = u32::MAX;

/// Route-local resource usage and temporary state, including alternative followers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalState {
    pub form: Form,
    pub health: HealthState,
    pub magic_used: u8,
    pub bombs_used: u8,
    pub arrows_used: u8,
    /// Each use may choose a known content still available on this route. Never reduced along a route.
    pub bottles_used: u8,
    /// No unused bottle could have held a Fairy through a dungeon death.
    pub fairies_unavailable: bool,
    /// Bit (follower as u8) represents a possible catalog Follower.
    /// No follower is always available by freely discarding any follower; zero is valid.
    /// A follower requirement needs its bit present, then narrows the mask to that bit.
    pub possible_followers: FollowerMask,
    /// Bit n represents ObstacleIndex(n) in the containing vertex's room.
    /// Room resets set this mask to zero.
    pub cleared_obstacles: u8,
    /// Whether the game's world flag mismatches the world of the current overworld area, as after
    /// a Fake Flute from the Dark World. Crossing to another area then leads to the other world.
    /// Logic never carries this into interiors.
    pub fake_world: bool,
    /// The trail record of this state when retained by a reducer; during edge evaluation, that of
    /// the source state it derives from. NO_TRAIL when trails are not recorded. It is not part of
    /// the state's value: two states differing only in their trails are interchangeable, though
    /// derived equality distinguishes them.
    pub trail: u32,
}

impl LocalState {
    /// Begin a route with full health, no consumption, followers, or cleared obstacles.
    pub fn initialize() -> Self {
        Self {
            form: Form::Link,
            health: HealthState::Consumed(0),
            magic_used: 0,
            bombs_used: 0,
            arrows_used: 0,
            bottles_used: 0,
            fairies_unavailable: false,
            possible_followers: FollowerMask(0),
            cleared_obstacles: 0,
            fake_world: false,
            trail: NO_TRAIL,
        }
    }

    /// Return whether this state can do whatever `other` can: the same cleared obstacles and fake
    /// world status, at least the same possible followers, no more of any resource used, at least
    /// as much health left under `health_capacity`, and a form at least as high in the order of
    /// Link above Lonk and Superbunny, which are above Bunny. Every form test, conversion, and
    /// recovery gives a higher form a result at least as high as a lower one's.
    pub fn dominates(&self, other: &Self, health_capacity: u8) -> bool {
        let remaining = |health: HealthState| match health {
            HealthState::Consumed(used) => health_capacity.saturating_sub(used),
            HealthState::Remaining(remaining) => remaining,
        };
        let form_dominates =
            self.form == other.form || self.form == Form::Link || other.form == Form::Bunny;
        form_dominates
            && self.cleared_obstacles == other.cleared_obstacles
            && self.fake_world == other.fake_world
            && self.possible_followers.0 & other.possible_followers.0 == other.possible_followers.0
            && self.magic_used <= other.magic_used
            && self.bombs_used <= other.bombs_used
            && self.arrows_used <= other.arrows_used
            && self.bottles_used <= other.bottles_used
            && (!self.fairies_unavailable || other.fairies_unavailable)
            && remaining(self.health) >= remaining(other.health)
    }

    /// Apply the form change of recovering from damage. Without the Pearl, pit recovery depends
    /// on the backup Bunny flag, which routes do not track, so it gives the lowest possible
    /// form: Bunny for Superbunny, and Lonk for Link if `pearlless_link` allows a Link converted
    /// from Bunny.
    pub(crate) fn recover_from_damage(
        &mut self,
        recovery: DamageRecovery,
        pearl: bool,
        pearlless_link: bool,
    ) {
        if pearl {
            if !matches!(recovery, DamageRecovery::GroundSpikes) || self.form == Form::Superbunny {
                self.form = Form::Link;
            }
            return;
        }
        self.form = match (recovery, self.form) {
            (DamageRecovery::Knockback | DamageRecovery::Pit, Form::Superbunny) => Form::Bunny,
            (DamageRecovery::Knockback | DamageRecovery::Zap, Form::Lonk) => Form::Link,
            (DamageRecovery::Pit, Form::Link) if pearlless_link => Form::Lonk,
            _ => self.form,
        };
    }
}

/// Health in eighths of a heart, preserving fixed amounts after Fairy revival or dungeon death.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HealthState {
    Consumed(u8),
    Remaining(u8),
}
