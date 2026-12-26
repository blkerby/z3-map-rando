use anyhow::{Context, Result};
use common_types::PcAddr;
use logic_catalog::{
    Direction, NodeType, OverheadClass, PickupType, RoomKind, SourceRoomId, World,
};
use serde::{Deserialize, de::DeserializeOwned};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn read_source<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let bytes = fs::read(path).with_context(|| format!("failed to read {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("failed to parse {}", path.display()))
}

pub fn collect_source_files(directory: &Path, paths: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            collect_source_files(&path, paths)?;
        } else if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            paths.push(path);
        }
    }
    Ok(())
}

/// A connection file; each file fills one of the lists.
#[derive(Deserialize)]
pub struct Connections {
    #[serde(default)]
    pub entrances: Vec<EntranceConnection>,
    #[serde(default)]
    pub teleports: Vec<TeleportConnection>,
    #[serde(default)]
    pub whirlpools: Vec<WhirlpoolConnection>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntranceType {
    Door,
    Drop,
}

#[derive(Deserialize)]
pub struct EntranceConnection {
    #[serde(rename = "type")]
    pub kind: EntranceType,
    pub world: SourceWorld,
    pub overworld: EntranceEndpoint,
    pub underworld: InteriorEndpoint,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeleportConnection {
    pub from_world: SourceWorld,
    pub to_world: SourceWorld,
    pub underworld: InteriorEndpoint,
    pub overworld: TeleportEndpoint,
}

#[derive(Deserialize)]
pub struct WhirlpoolConnection {
    pub world: SourceWorld,
    pub overworld: WhirlpoolEndpoint,
    pub overworld2: WhirlpoolEndpoint,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InteriorEndpoint {
    pub room_id: SourceRoomId,
    pub node_id: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntranceEndpoint {
    pub room_id: SourceRoomId,
    pub entrance_id: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeleportEndpoint {
    pub room_id: SourceRoomId,
    pub teleport_id: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhirlpoolEndpoint {
    pub room_id: SourceRoomId,
    pub whirlpool_id: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    pub id: SourceRoomId,
    pub name: String,
    pub dark_world_name: Option<String>,
    pub room_type: RoomKind,
    pub dungeon_id: Option<u32>,
    pub position: Option<[u8; 2]>,
    pub size: Option<[u16; 2]>,
    pub edge_variants: Option<SourceEdgeVariants>,
    #[serde(default)]
    pub sub_areas: Vec<SubArea>,
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub items: Vec<ItemLocation>,
    #[serde(default)]
    pub locked_doors: Vec<Door>,
    #[serde(default)]
    pub obstacles: Vec<Obstacle>,
    #[serde(default)]
    pub notables: Vec<Notable>,
    pub strats: Vec<Strat>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubArea {
    pub name: String,
    pub entrance_node_id: u32,
}

#[derive(Deserialize)]
pub struct SourceEdgeVariants {
    pub north: Vec<SourceEdgeSegment>,
    pub south: Vec<SourceEdgeSegment>,
    pub east: Vec<SourceEdgeSegment>,
    pub west: Vec<SourceEdgeSegment>,
}

#[derive(Deserialize)]
pub struct SourceEdgeSegment {
    pub supported: std::collections::BTreeMap<String, Vec<Option<SourceEdgeReference>>>,
    #[serde(default)]
    pub priority: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum SourceEdgeReference {
    Node(u32),
    Return(String),
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeWorld {
    Light,
    Dark,
    Both,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceWorld {
    Light,
    Dark,
}

impl SourceWorld {
    pub fn get_world(self) -> World {
        match self {
            Self::Light => World::Light,
            Self::Dark => World::Dark,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub id: u32,
    pub name: String,
    pub node_type: Option<SourceNodeType>,
    pub world: Option<NodeWorld>,
    pub mirror_point: Option<bool>,
    pub spawn_point: Option<String>,
    #[serde(default)]
    pub entrances: Vec<Entrance>,
    #[serde(default)]
    pub transitions: Vec<Transition>,
    #[serde(default)]
    pub teleports: Vec<Endpoint>,
    #[serde(default)]
    pub whirlpools: Vec<Endpoint>,
    pub flute_location: Option<u8>,
    #[serde(default)]
    pub recoil_superbunny: bool,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SourceNodeType {
    Door,
    Drop,
    Junction,
    PreBoss,
    Boss,
    Event,
    Fortune,
    Minigame,
    Shop,
}

impl SourceNodeType {
    pub fn get_node_type(self) -> NodeType {
        match self {
            Self::Door => NodeType::Door,
            Self::Drop => NodeType::Drop,
            Self::Junction => NodeType::Junction,
            Self::PreBoss => NodeType::PreBoss,
            Self::Boss => NodeType::Boss,
            Self::Event => NodeType::Event,
            Self::Fortune => NodeType::Fortune,
            Self::Minigame => NodeType::Minigame,
            Self::Shop => NodeType::Shop,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entrance {
    pub id: u32,
    pub name: String,
    pub world: SourceWorld,
    pub rom_entrance_id: Option<u8>,
}

#[derive(Deserialize)]
pub struct Endpoint {
    pub id: u32,
    pub name: String,
    pub world: SourceWorld,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceDirection {
    North,
    South,
    East,
    West,
}

impl SourceDirection {
    pub fn get_direction(self) -> Direction {
        match self {
            Self::North => Direction::North,
            Self::South => Direction::South,
            Self::East => Direction::East,
            Self::West => Direction::West,
        }
    }
}

#[derive(Deserialize)]
pub struct Transition {
    pub edge: SourceDirection,
    pub span: [f32; 2],
    pub terrain: Option<String>,
    pub world: Option<SourceWorld>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemLocation {
    pub id: u32,
    pub location_name: String,
    pub sub_area: Option<String>,
    pub pickup_type: PickupType,
    pub item_location: u32,
    pub item: String,
    pub item_address: Option<String>,
    pub supertile: Option<String>,
    pub world: Option<SourceWorld>,
}

impl ItemLocation {
    pub fn is_loose_key(&self) -> bool {
        matches!(self.item.as_str(), "SmallKey" | "BigKey") && !self.pickup_type.is_chest()
    }

    pub fn parse_item_address(&self) -> Result<Option<PcAddr>> {
        let Some(address) = &self.item_address else {
            return Ok(None);
        };
        let offset = u32::from_str_radix(address.trim_start_matches("0x"), 16)?;
        Ok(Some(PcAddr(offset)))
    }
}

#[derive(Clone, Copy, Deserialize)]
pub enum KeyType {
    #[serde(rename = "small")]
    Small,
    #[serde(rename = "big")]
    Big,
    #[serde(rename = "bomb")]
    Bomb,
    #[serde(rename = "bomb, boots")]
    BombOrBoots,
    #[serde(rename = "boots")]
    Boots,
    #[serde(rename = "glove")]
    Glove,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Door {
    pub id: u32,
    pub location_name: String,
    pub short_name: Option<String>,
    pub sub_area: Option<String>,
    pub key_type: KeyType,
    pub faces: Option<Vec<DoorFace>>,
    pub world: Option<SourceWorld>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DoorFace {
    pub supertile: String,
    pub door_index: u8,
}

#[derive(Deserialize)]
pub struct Obstacle {
    pub id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Notable {
    pub id: u32,
    pub name: String,
    pub note: Vec<String>,
    #[serde(default)]
    pub detail_note: Vec<String>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StratWorld {
    Light,
    Dark,
    Any,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bunny {
    Yes,
    No,
    Any,
}

#[derive(Clone, Copy, Deserialize)]
pub enum Follower {
    None,
    Zelda,
    #[serde(rename = "Old Man")]
    OldMan,
    Blind,
    Dwarf,
    #[serde(rename = "Purple Chest")]
    PurpleChest,
    #[serde(rename = "Super Bomb")]
    SuperBomb,
}

impl Follower {
    pub fn get_follower(self) -> Option<logic_catalog::Follower> {
        use logic_catalog::Follower as F;
        match self {
            Self::None => None,
            Self::Zelda => Some(F::Zelda),
            Self::OldMan => Some(F::OldMan),
            Self::Blind => Some(F::Blind),
            Self::Dwarf => Some(F::Dwarf),
            Self::PurpleChest => Some(F::PurpleChest),
            Self::SuperBomb => Some(F::SuperBomb),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Strat {
    pub id: Option<u32>,
    pub link: [u32; 2],
    pub name: String,
    pub requires: Vec<Requirement>,
    #[serde(default)]
    pub collects_items: Vec<u32>,
    #[serde(default)]
    pub sets_flags: Vec<String>,
    #[serde(default)]
    pub clears_obstacles: Vec<String>,
    #[serde(default)]
    pub resets_obstacles: Vec<String>,
    #[serde(default)]
    pub unlocks_door: Vec<u32>,
    pub world: Option<StratWorld>,
    pub from_world: Option<SourceWorld>,
    pub to_world: Option<SourceWorld>,
    pub is_bunny: Option<Bunny>,
    pub sets_follower: Option<Follower>,
    pub follower_complete: Option<Follower>,
    pub entrance_state: Option<TransitionState>,
    pub exit_state: Option<TransitionState>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TransitionState {
    Event {
        #[serde(rename = "type")]
        name: String,
        #[serde(rename = "entranceID")]
        entrance_id: Option<u32>,
    },
    Recoil {
        #[serde(rename = "entranceID")]
        entrance_id: u32,
    },
    Overhead {
        #[serde(rename = "type")]
        class: OverheadClass,
    },
    LeaveNormally {},
    ComeInNormally {},
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Items {
    pub inventory: ItemCategory<Item>,
    pub refills: ItemCategory<Item>,
    pub bottle_contents: ItemCategory<Item>,
    pub currency: ItemCategory<Item>,
    pub dungeon_items: ItemCategory<Item>,
    pub dungeon_prizes: ItemCategory<Item>,
    pub health_upgrades: ItemCategory<Item>,
    pub non_vanilla: ItemCategory<Item>,
    pub flags: ItemCategory<String>,
}

#[derive(Deserialize)]
pub struct ItemCategory<T> {
    pub items: Vec<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub name: String,
    pub item_receipt_id: String,
    #[serde(default)]
    pub requires: Vec<Requirement>,
}

#[derive(Deserialize)]
pub struct Helpers {
    pub helpers: Vec<Helper>,
}

#[derive(Deserialize)]
pub struct Helper {
    pub name: String,
    pub requires: Vec<Requirement>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Techs {
    pub tech_categories: Vec<TechCategory>,
}

#[derive(Deserialize)]
pub struct TechCategory {
    pub techs: Vec<Tech>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tech {
    pub id: u32,
    pub name: String,
    /// Absent on proficiencies, whose tiers have their own notes.
    #[serde(default)]
    pub note: Vec<String>,
    #[serde(default)]
    pub tiers: Vec<SourceProficiencyTier>,
    #[serde(default)]
    pub tech_requires: Vec<Requirement>,
    #[serde(default)]
    pub other_requires: Vec<Requirement>,
    #[serde(default)]
    pub extension_techs: Vec<Tech>,
}

#[derive(Deserialize)]
pub struct SourceProficiencyTier {
    pub value: u32,
    pub note: Vec<String>,
}

#[derive(Deserialize)]
pub struct Enemies {
    pub enemies: Vec<Enemy>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Enemy {
    pub names: Vec<String>,
    pub dmg_to_link: DamageByMail,
}

#[derive(Deserialize)]
pub struct DamageByMail {
    pub green: u32,
    pub blue: u32,
    pub red: u32,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Requirement {
    Named(String),
    Operation(Operation),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Operation {
    Notable(String),
    And(Vec<Requirement>),
    Or(Vec<Requirement>),
    Sword(u8),
    SwordExact(u8),
    Shield(u8),
    ShieldExact(u8),
    Lift(u8),
    Carry(u8),
    Arrows(u32),
    SilverArrows(u32),
    Bombs(u32),
    UpgradeCapacity(serde::de::IgnoredAny),
    MagicPowder(u32),
    FireRod(u32),
    IceRod(u32),
    Rod(u32),
    Bombos(u32),
    Ether(u32),
    Quake(u32),
    Lamp(u32),
    RedCane(u32),
    BlueCane(u32),
    Cape(u32),
    Damage(Damage),
    Refill(Refill),
    CombatProficiency(u32),
    BossProficiency(u32),
    DarkProficiency(u32),
    Pendants(u8),
    Crystals(u8),
    UnlockDoor(u32),
    Pay(u32),
    Flag(String),
    NotFlag(String),
    Follower(Follower),
    FollowerLost(Vec<Follower>),
    ObstaclesCleared(Vec<String>),
    ObstaclesNotCleared(Vec<String>),
    ResourceAtMost(Vec<ResourceCount>),
    ResourceMissingAtMost(Vec<ResourceCount>),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Damage {
    pub allow_fairy_revival: Option<bool>,
    pub enemy: String,
    pub attack: Option<String>,
    pub count: u32,
}

#[derive(Clone, Copy, Deserialize)]
pub enum Resource {
    Health,
    Magic,
    Arrows,
    Bombs,
    Rupee,
    Fairy,
    Bee,
    GoldBee,
    RedPotion,
    GreenPotion,
    BluePotion,
}

impl Resource {
    pub fn get_resource(self) -> logic_catalog::Resource {
        use logic_catalog::{BottleContent as B, Resource as R};
        match self {
            Self::Health => R::Health,
            Self::Magic => R::Magic,
            Self::Arrows => R::Arrows,
            Self::Bombs => R::Bombs,
            Self::Rupee => R::Rupees,
            Self::Fairy => R::BottleContent(B::Fairy),
            Self::Bee => R::BottleContent(B::Bee),
            Self::GoldBee => R::BottleContent(B::GoldBee),
            Self::RedPotion => R::BottleContent(B::RedPotion),
            Self::GreenPotion => R::BottleContent(B::GreenPotion),
            Self::BluePotion => R::BottleContent(B::BluePotion),
        }
    }
}

#[derive(Deserialize)]
pub struct Refill {
    #[serde(rename = "type")]
    pub resource: Resource,
    pub limit: u32,
}

#[derive(Deserialize)]
pub struct ResourceCount {
    #[serde(rename = "type")]
    pub resource: Resource,
    pub count: u32,
}
