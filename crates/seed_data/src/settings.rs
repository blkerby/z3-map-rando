use common_types::{Item, ItemKind, MAP_DUNGEONS, SourceRoomId, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Generation settings: complete concrete values, in the shape of a settings document
/// (see `docs/reference/data-formats/settings.md`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GenerationSettings {
    pub map_layout: MapLayoutSetting,
    pub map_connectedness: MapConnectednessSetting,
    pub dungeon_items: DungeonItemSettings,
    pub cross_room_dash: bool,
    pub skill: SkillSettings,
    pub item_pool: ItemPoolSettings,
    pub starting_state: StartingState,
    pub fortune_teller: FortuneTellerSettings,
    pub endgame: EndgameSettings,
    pub item_progression: ItemProgressionSettings,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct DungeonItemSettings {
    pub small_keys: DungeonItemPlacement,
    pub key_drops: KeyDropSetting,
    pub key_restriction: KeyRestriction,
    pub big_keys: DungeonItemPlacement,
    pub maps: DungeonItemPlacement,
    pub compasses: DungeonItemPlacement,
}

/// How placement favors items when sampling the ordinary pool, and how the complete placement is
/// then adjusted using the progression analysis (see `docs/reference/generation/placement.md`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemProgressionSettings {
    /// Item kinds of which one copy each is placed in the first placement wave. Those absent from
    /// the pool are skipped.
    pub first_step_items: Vec<ItemKind>,
    /// Relative probability weight of each item kind in the ordinary pool, including Nothing.
    pub weights: BTreeMap<ItemKind, f64>,
    /// Move each item to the latest location from which it can still do its job.
    pub delay_progression: bool,
    /// Replace every item not needed to reach the goal with Nothing, except prizes.
    pub drop_unneeded_items: bool,
}

/// Crystals required to open Ganon's Tower, to face Ganon, and to buy the Super Bomb, and
/// whether the Pyramid hole starts open (see `docs/reference/gameplay.md`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EndgameSettings {
    pub ganons_tower_crystals: u8,
    pub ganon_crystals: u8,
    pub super_bomb_crystals: u8,
    pub fast_ganon: bool,
}

/// Fortune-teller hints, applied by the patcher (see `docs/reference/gameplay.md`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FortuneTellerSettings {
    /// Whether a hint names the item.
    pub hint_item_name: bool,
    /// How precisely a hint names the item's location.
    pub hint_location: HintLocation,
    /// Whether the world map marks the places of the hints given and not yet collected.
    pub mark_map: bool,
    /// The cheapest of the four prices from which each visit draws; zero makes readings free.
    pub base_price: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HintLocation {
    None,
    Region,
    Location,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemPoolSettings {
    pub deduct_starting_items: bool,
    /// Adjust the counts of consumables so that the pool exactly fills its locations.
    pub scale_consumables: bool,
    pub bomb_upgrade_size: u8,
    pub arrow_upgrade_size: u8,
    /// Pickup counts before deducting starting equipment. Dungeon items and prizes are separate.
    pub items: BTreeMap<ItemKind, u32>,
}

/// Concrete inventory, resources, and progress when a new game begins.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StartingState {
    pub equipment: StartingEquipment,
    pub maps: StartingMaps,
    pub resources: StartingResources,
}

/// The Maps and Compasses Link starts with, each covering every dungeon or both worlds. Those he
/// starts with are not placed.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct StartingMaps {
    pub dungeon_maps: bool,
    pub dungeon_compasses: bool,
    pub overworld_maps: bool,
    pub overworld_compasses: bool,
}

impl StartingMaps {
    /// The Maps and Compasses to place, those of dungeons first.
    pub fn list_placed_items(&self) -> Vec<Item> {
        let mut items = Vec::new();
        for room_id in MAP_DUNGEONS {
            if !self.dungeon_maps {
                items.push(Item::DungeonMap(room_id));
            }
            if !self.dungeon_compasses {
                items.push(Item::DungeonCompass(room_id));
            }
        }
        for world in [World::Light, World::Dark] {
            if !self.overworld_maps {
                items.push(Item::OverworldMap(world));
            }
            if !self.overworld_compasses {
                items.push(Item::OverworldCompass(world));
            }
        }
        items
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StartingEquipment {
    pub fire_rod: bool,
    pub ice_rod: bool,
    pub hammer: bool,
    pub hookshot: bool,
    pub magic_powder: bool,
    pub bombos: bool,
    pub ether: bool,
    pub quake: bool,
    pub lamp: bool,
    pub shovel: bool,
    pub cane_of_somaria: bool,
    pub cane_of_byrna: bool,
    pub cape: bool,
    pub magic_mirror: bool,
    pub book_of_mudora: bool,
    pub flippers: bool,
    pub moon_pearl: bool,
    pub bug_catching_net: bool,
    pub mushroom: bool,
    pub pegasus_boots: bool,
    pub half_magic: bool,
    pub sword: StartingSword,
    pub shield: StartingShield,
    pub glove: StartingGlove,
    pub mail: StartingMail,
    pub bow: StartingBow,
    pub boomerang: StartingBoomerang,
    pub ocarina: StartingOcarina,
}

impl StartingEquipment {
    /// Pickup equivalents for pool deduction and logical initialization.
    pub fn count_items(&self) -> BTreeMap<ItemKind, u32> {
        let mut counts = BTreeMap::new();
        for (item, owned) in [
            (ItemKind::FireRod, self.fire_rod),
            (ItemKind::IceRod, self.ice_rod),
            (ItemKind::Hammer, self.hammer),
            (ItemKind::Hookshot, self.hookshot),
            (ItemKind::MagicPowder, self.magic_powder),
            (ItemKind::Bombos, self.bombos),
            (ItemKind::Ether, self.ether),
            (ItemKind::Quake, self.quake),
            (ItemKind::Lamp, self.lamp),
            (ItemKind::Shovel, self.shovel),
            (ItemKind::CaneOfSomaria, self.cane_of_somaria),
            (ItemKind::CaneOfByrna, self.cane_of_byrna),
            (ItemKind::Cape, self.cape),
            (ItemKind::MagicMirror, self.magic_mirror),
            (ItemKind::BookOfMudora, self.book_of_mudora),
            (ItemKind::Flippers, self.flippers),
            (ItemKind::MoonPearl, self.moon_pearl),
            (ItemKind::BugCatchingNet, self.bug_catching_net),
            (ItemKind::Mushroom, self.mushroom),
            (ItemKind::PegasusBoots, self.pegasus_boots),
            (ItemKind::HalfMagic, self.half_magic),
        ] {
            counts.insert(item, if owned { 1 } else { 0 });
        }
        counts.insert(
            ItemKind::Sword,
            match self.sword {
                StartingSword::None => 0,
                StartingSword::Fighter => 1,
                StartingSword::Master => 2,
                StartingSword::Tempered => 3,
                StartingSword::Golden => 4,
            },
        );
        counts.insert(
            ItemKind::Shield,
            match self.shield {
                StartingShield::None => 0,
                StartingShield::Fighter => 1,
                StartingShield::Fire => 2,
                StartingShield::Mirror => 3,
            },
        );
        counts.insert(
            ItemKind::Glove,
            match self.glove {
                StartingGlove::None => 0,
                StartingGlove::Power => 1,
                StartingGlove::Titans => 2,
            },
        );
        counts.insert(
            ItemKind::Mail,
            match self.mail {
                StartingMail::Green => 0,
                StartingMail::Blue => 1,
                StartingMail::Red => 2,
            },
        );
        counts.insert(
            ItemKind::Bow,
            match self.bow {
                StartingBow::None => 0,
                StartingBow::Bow => 1,
                StartingBow::Silver => 2,
            },
        );
        counts.insert(
            ItemKind::Boomerang,
            match self.boomerang {
                StartingBoomerang::None => 0,
                StartingBoomerang::Blue => 1,
                StartingBoomerang::Red => 2,
            },
        );
        counts.insert(
            ItemKind::Ocarina,
            match self.ocarina {
                StartingOcarina::None => 0,
                StartingOcarina::Inactive => 1,
                StartingOcarina::Active => 1,
            },
        );
        counts
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartingSword {
    None,
    Fighter,
    Master,
    Tempered,
    Golden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartingShield {
    None,
    Fighter,
    Fire,
    Mirror,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartingGlove {
    None,
    Power,
    Titans,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartingMail {
    Green,
    Blue,
    Red,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartingBow {
    None,
    Bow,
    Silver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartingBoomerang {
    None,
    Blue,
    Red,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartingOcarina {
    None,
    Inactive,
    Active,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StartingResources {
    /// Capacity in whole hearts; the new game begins at full health.
    pub heart_capacity: u8,
    pub bomb_capacity: u8,
    pub arrow_capacity: u8,
    pub bombs: u8,
    pub arrows: u8,
    pub rupees: u16,
    pub bottle_1: StartingBottle,
    pub bottle_2: StartingBottle,
    pub bottle_3: StartingBottle,
    pub bottle_4: StartingBottle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartingBottle {
    None,
    Empty,
    RedPotion,
    GreenPotion,
    BluePotion,
    Fairy,
    Bee,
    GoldBee,
}

#[derive(Debug)]
pub struct InsufficientPoolItems {
    pub item: ItemKind,
    pub available: u32,
    pub starting: u32,
}

impl std::fmt::Display for InsufficientPoolItems {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "item pool contains {} {:?}, but starting equipment requires {}",
            self.available, self.item, self.starting
        )
    }
}

impl std::error::Error for InsufficientPoolItems {}

/// The items whose counts can scale to fit the pool to its locations, matching the `consumables`
/// category in `data/items.json`.
const CONSUMABLES: [ItemKind; 10] = [
    ItemKind::ThreeHundredRupees,
    ItemKind::OneHundredRupees,
    ItemKind::FiftyRupees,
    ItemKind::TwentyRupees,
    ItemKind::FiveRupees,
    ItemKind::OneRupee,
    ItemKind::TenArrows,
    ItemKind::Arrow,
    ItemKind::ThreeBombs,
    ItemKind::Nothing,
];

/// Add or remove consumables one at a time until the pool has `slot_count` items or no consumable
/// can change. Each step changes the item whose new count is closest to its configured count in
/// proportion, preferring the larger configured count, so that the least numerous items change
/// last. Items with a count of zero stay absent.
fn scale_consumables(items: &mut BTreeMap<ItemKind, u32>, slot_count: u32) {
    let configured = items.clone();
    let mut total: u32 = items.values().sum();
    while total != slot_count {
        let grow = total < slot_count;
        // The item to change, its new count, and its configured count.
        let mut best: Option<(ItemKind, u32, u32)> = None;
        for kind in CONSUMABLES {
            let count = items.get(&kind).copied().unwrap_or_default();
            if count == 0 {
                continue;
            }
            let base = configured[&kind];
            let next = if grow { count + 1 } else { count - 1 };
            if let Some((_, best_next, best_base)) = best {
                // Compare next / base with best_next / best_base.
                let mut order = (next * best_base).cmp(&(best_next * base));
                if grow {
                    order = order.reverse();
                }
                if order.then(base.cmp(&best_base)).is_le() {
                    continue;
                }
            }
            best = Some((kind, next, base));
        }
        let Some((kind, next, _)) = best else {
            return;
        };
        items.insert(kind, next);
        total = if grow { total + 1 } else { total - 1 };
    }
}

impl GenerationSettings {
    /// The number of locations left for the item pool, out of the `location_count` that it shares
    /// with the Maps and Compasses.
    pub fn count_pool_slots(&self, location_count: u32) -> u32 {
        location_count - self.starting_state.maps.list_placed_items().len() as u32
    }

    /// Items remaining for placement in `slot_count` locations; starting resources and flags do
    /// not deduct pickups. The pool must have `slot_count` items to be placed, which scaling
    /// consumables ensures if they suffice to fit it.
    pub fn resolve_item_pool(
        &self,
        slot_count: u32,
    ) -> Result<BTreeMap<ItemKind, u32>, InsufficientPoolItems> {
        let mut items = self.item_pool.items.clone();
        if self.item_pool.deduct_starting_items {
            for (item, starting) in self.starting_state.equipment.count_items() {
                let available = items.entry(item).or_default();
                if starting > *available {
                    return Err(InsufficientPoolItems {
                        item,
                        available: *available,
                        starting,
                    });
                }
                *available -= starting;
            }
        }
        if self.item_pool.scale_consumables {
            scale_consumables(&mut items, slot_count);
        }
        Ok(items)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MapLayoutSetting {
    Vanilla,
    Random,
}

/// How many borders between areas a random layout leaves open; the vanilla layout ignores it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MapConnectednessSetting {
    Open,
    Balanced,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DungeonItemPlacement {
    Dungeon,
    Overworld,
    World,
    Anywhere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyDropSetting {
    Fixed,
    Shuffled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyRestriction {
    Friendly,
    Moderate,
    Unconstrained,
}

/// Skill assumptions, keyed by stable z3-json-data identities.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SkillSettings {
    /// Proficiency level by tech ID.
    pub proficiencies: BTreeMap<u32, u32>,
    /// Enabled flag by tech ID.
    pub tech: BTreeMap<u32, bool>,
    /// Enabled flags of notables, keyed by room ID and then by room-scoped notable ID.
    pub notables: BTreeMap<SourceRoomId, BTreeMap<u32, bool>>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quickswap {
    Off,
    Classic,
    Grid,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeartBeep {
    Normal,
    Half,
    Quarter,
    Off,
}

/// The player's cosmetic choices, as described by `schema/settings/customization.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomizationSettings {
    /// `default` for the vanilla sprite, the ID of a curated sprite, or `custom` for the player's
    /// own file.
    pub link_sprite: String,
    /// HUD heart color as hexadecimal `rrggbb`.
    pub heart_color: String,
    pub heart_beep: HeartBeep,
    pub reduced_flashing: bool,
    pub reduced_rain_noise: bool,
    pub music: bool,
    /// Exploring a world, or holding its overworld Map, uncovers the other world's map too.
    pub shared_exploration: bool,
    pub menu_speed: MenuSpeedSettings,
    pub item_selection: ItemSelectionSettings,
    pub message_boxes: MessageBoxSettings,
    pub button_bindings: ButtonBindings,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MenuSpeedSettings {
    pub instant_pause_menu: bool,
    pub instant_bottle_submenu: bool,
    /// Shorten the fades of the maps and progress screens, and gameplay's fades to and from them.
    pub fast_map_screen: bool,
    /// Draw text a whole row at a time and accept input without a cooldown.
    pub fast_text: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemSelectionSettings {
    pub navigate_empty_slots: bool,
    pub straight_horizontal_wrap: bool,
    pub allow_diagonal_movement: bool,
    pub cycle_through_bottles: bool,
    pub quickswap: Quickswap,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageBoxSettings {
    /// Show the door a Small Key opens when it is picked up.
    pub key_pickup_message: bool,
    pub other_item_messages: bool,
    pub crystal_cutscenes: bool,
    pub fast_cutscenes: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaceButton {
    A,
    B,
    X,
    Y,
}

/// Shoulder buttons that show the Grid quickswap item grid while held.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridActivation {
    L,
    R,
    LOrR,
}

/// Grid quickswap controls: the shoulder that shows the grid, and the face buttons that move
/// its cursor, each direction on a different button.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ButtonBindings {
    pub grid_quickswap_activate: GridActivation,
    pub grid_quickswap_up: FaceButton,
    pub grid_quickswap_down: FaceButton,
    pub grid_quickswap_left: FaceButton,
    pub grid_quickswap_right: FaceButton,
}
