//! A compact catalog of the ALTTPRetiling data, sanitized to reference
//! vanilla tile graphics rather than contain a copy of them.

pub mod condition;
pub mod graphics;
pub mod palette;
pub mod resolved;

use anyhow::{Result, ensure};
use bincode_next::{Decode, Encode};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{BufReader, BufWriter, Read, Write},
};

const CATALOG_MAGIC: [u8; 8] = *b"Z3RETIL2";
const CATALOG_CONFIG: bincode_next::config::Configuration = bincode_next::config::standard();

/// Write the uncompressed envelope followed by a Zstd-compressed bincode payload.
pub fn encode_catalog(
    catalog: &RetilingCatalog,
    mut writer: impl Write,
    compression_level: i32,
) -> Result<()> {
    writer.write_all(&CATALOG_MAGIC)?;
    let mut encoder = zstd::stream::write::Encoder::new(writer, compression_level)?;
    {
        let mut buffered = BufWriter::new(&mut encoder);
        bincode_next::encode_into_std_write(catalog, &mut buffered, CATALOG_CONFIG)?;
        buffered.flush()?;
    }
    encoder.finish()?;
    Ok(())
}

/// Check the envelope, then stream the compressed payload into the catalog.
pub fn decode_catalog(mut reader: impl Read) -> Result<RetilingCatalog> {
    let mut magic = [0; 8];
    reader.read_exact(&mut magic)?;
    ensure!(
        magic == CATALOG_MAGIC,
        "invalid retiling catalog magic bytes"
    );
    let decoder = zstd::stream::read::Decoder::new(reader)?;
    let mut buffered = BufReader::new(decoder);
    let catalog = bincode_next::decode_from_std_read(&mut buffered, CATALOG_CONFIG)?;
    Ok(catalog)
}

/// External palette ID assigned by the editor (not a SNES palette slot).
pub type PaletteId = u16;
/// Index into a palette's tile list.
pub type TileId = u16;
/// Red, green, and blue components, each in the range 0..=31.
pub type Color = [u8; 3];

#[derive(Clone, Debug, Encode, Decode)]
pub struct RetilingCatalog {
    pub palettes: BTreeMap<PaletteId, Palette>,
    /// Keys are source area names, including non-map templates such as Tree Edges.
    pub areas: BTreeMap<String, Area>,
    pub dynamic_tile_groups: Vec<DynamicTileGroup>,
    pub conditions: EdgeConditions,
    pub palette_profiles: palette::PaletteProfiles,
    pub resolved: Option<resolved::ResolvedRetiling>,
}

#[derive(Clone, Debug, Default, Deserialize, Encode, Decode)]
pub struct EdgeConditions {
    pub edge_variants: Vec<String>,
    pub edge_variant_aliases: BTreeMap<String, Vec<String>>,
    pub slot_aliases: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Encode, Decode)]
pub struct Palette {
    /// Source palette filename without its extension.
    pub name: String,
    /// Authored color indexes are preserved, including duplicate RGB colors.
    pub colors: [Color; 16],
    /// Array position is the tile ID used by placements and animation groups.
    pub tiles: Vec<Tile>,
    pub animated_tile_groups: Vec<AnimatedTileGroup>,
}

#[derive(Clone, Debug, Encode, Decode)]
pub struct Tile {
    pub graphic: TileGraphic,
    pub priority: bool,
    /// Authored 8x8 collision/property byte, before applying placement flips.
    pub collision: u8,
    pub h_flippable: bool,
    pub v_flippable: bool,
    pub flip_map: [u8; 4],
}

#[derive(Clone, Debug, Encode, Decode)]
#[repr(u8)]
pub enum TileGraphic {
    /// Row-major authored palette indexes 0..=15; index zero is transparent.
    Custom {
        pixels: [[u8; 8]; 8],
    } = 0,
    Vanilla(VanillaTileReference) = 1,
}

#[derive(Clone, Debug, Encode, Decode)]
pub struct VanillaTileReference {
    /// Numbered vanilla background graphics sheet, in $00..=$60.
    pub sheet: u8,
    /// Tile offset within the sheet, in 0..64.
    pub tile: u8,
    /// Map from canonical color indexes to exact authored palette indexes.
    /// Canonical index zero is the first encountered color, not transparency.
    pub color_indexes: Vec<u8>,
    /// Applied after canonicalizing the ROM tile and mapping its color indexes.
    /// This reconstructs the authored graphic; placement flips apply separately.
    pub flip: Flip,
}

#[derive(Clone, Debug, Encode, Decode)]
pub struct AnimatedTileGroup {
    /// First of the 16 consecutive palette-local tiles replaced by each frame.
    /// Priority and collision come from those tile definitions.
    pub base_tile: TileId,
    /// Additional frames after the initial frame stored in the palette's tiles.
    pub frames: Vec<[TileGraphic; 16]>,
    /// Number of game frames to hold each animation frame.
    pub frame_hold: u16,
    /// Initial offset measured in game frames.
    pub phase_offset: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Encode, Decode)]
pub struct TilePlacement {
    /// Horizontal position in 8x8 tiles from the grid's top-left corner.
    pub x: u8,
    /// Vertical position in 8x8 tiles from the grid's top-left corner.
    pub y: u8,
    pub palette: PaletteId,
    pub tile: TileId,
    pub flip: Flip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Encode, Decode)]
#[repr(u8)]
pub enum Flip {
    None = 0,
    Horizontal = 1,
    Vertical = 2,
    Both = 3,
}

#[derive(Clone, Debug, Encode, Decode)]
pub struct Area {
    /// Top-left vanilla map ID; absent for editor templates without a ROM map.
    pub vanilla_map_id: Option<u8>,
    /// Keys are theme IDs: lowercase source theme names, such as base and desert.
    pub themes: BTreeMap<String, AreaTheme>,
}

#[derive(Clone, Debug, Encode, Decode)]
pub struct AreaTheme {
    pub background: BackgroundSettings,
    /// Source layer order is retained for compositing by the asset compiler.
    /// Every layer grid retains the full area dimensions with sparse placements.
    pub layers: Vec<Layer>,
    pub cutscenes: Vec<Cutscene>,
}

#[derive(Clone, Debug, Encode, Decode)]
pub struct BackgroundSettings {
    pub color: Color,
    pub layering: BackgroundLayering,
    /// X and Y camera-follow factors.
    pub camera_follow: [f32; 2],
    /// X and Y background drift, in pixels per game frame.
    pub camera_drift: [f32; 2],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Encode, Decode)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum BackgroundLayering {
    #[default]
    None = 0,
    HalfAdd = 1,
    Backdrop = 2,
}

impl BackgroundLayering {
    pub const ALL: [Self; 3] = [Self::None, Self::HalfAdd, Self::Backdrop];
}

impl std::fmt::Display for BackgroundLayering {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => write!(f, "None"),
            Self::HalfAdd => write!(f, "Half add"),
            Self::Backdrop => write!(f, "Backdrop"),
        }
    }
}

#[derive(Clone, Debug, Encode, Decode)]
pub struct Layer {
    /// Used by cutscene draw actions and by the compiler's event interpretation.
    pub name: String,
    pub condition: Option<String>,
    pub background: Background,
    pub grid: TileGrid,
    /// Authored overworld map tiles, at two tiles per editor screen.
    pub map: Option<TileGrid>,
    pub entrances: Vec<Entrance>,
    pub secrets: Vec<Secret>,
    pub sprites: Vec<Sprite>,
    /// Replaces the layer's `sprites` once Agahnim is defeated.
    pub sprites_after_agahnim: Option<Vec<Sprite>>,
}

/// An overworld entrance as a layer defines or overrides it. Within an area, an entrance is
/// identified by its destination; it takes each field from the last selected layer that sets it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Encode, Decode)]
#[serde(deny_unknown_fields)]
pub struct Entrance {
    /// For a door or pit, the ROM entrance ID, selecting the vanilla `EntranceData` record. For a
    /// special or return trigger, the special-area ID (`$0180`-`$0182`) entered or left.
    pub destination: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<EntranceKind>,
    /// Trigger tiles, in 16x16 tiles from the area's top-left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tiles: Option<Vec<[u8; 2]>>,
    /// Link's position on exit, in pixels from the top-left corner of the trigger tiles' bounding
    /// box. Absent for rooms that return to where Link entered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_offset: Option<[i16; 2]>,
    /// The door drawn opened when Link exits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub door: Option<DoorKind>,
    /// The direction Link walks during a special or return transition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<Direction>,
    /// The layer removes the entrance.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub removed: bool,
}

/// Apply a layer's entrances over those of the layers below, field by field.
pub fn merge_entrances(entrances: &mut BTreeMap<u16, Entrance>, layer_entrances: &[Entrance]) {
    for source in layer_entrances {
        let Some(entrance) = entrances.get_mut(&source.destination) else {
            entrances.insert(source.destination, source.clone());
            continue;
        };
        if source.kind.is_some() {
            entrance.kind = source.kind;
        }
        if source.tiles.is_some() {
            entrance.tiles.clone_from(&source.tiles);
        }
        if source.exit_offset.is_some() {
            entrance.exit_offset = source.exit_offset;
        }
        if source.door.is_some() {
            entrance.door = source.door;
        }
        if source.direction.is_some() {
            entrance.direction = source.direction;
        }
        entrance.removed = source.removed;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Encode, Decode)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum EntranceKind {
    Door = 0,
    Pit = 1,
    /// A trigger leading into a special overworld area.
    Special = 2,
    /// A trigger in a special overworld area leading back to the overworld.
    Return = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Encode, Decode)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Direction {
    Up = 0,
    Down = 1,
    Left = 2,
    Right = 3,
}

/// A door drawn opened when Link exits through it. Big doors also play their opening animation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Encode, Decode)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum DoorKind {
    Wooden = 0,
    Bombable = 1,
    Sanctuary = 2,
    Castle = 3,
}

/// A secret as a layer defines or overrides it. Within an area, a secret is identified by its
/// tile; the last selected layer with an entry for the tile gives its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Encode, Decode)]
#[serde(deny_unknown_fields)]
pub struct Secret {
    /// In 16x16 tiles from the area's top-left. For a secret under a larger object, the object's
    /// top-left tile.
    pub tile: [u8; 2],
    pub kind: SecretKind,
}

impl Secret {
    /// The tile's byte offset in the game's Map16 buffer.
    pub fn get_map16_offset(&self) -> u16 {
        u16::from(self.tile[1]) * 0x80 + u16::from(self.tile[0]) * 2
    }
}

/// What interacting with a secret's tile reveals. The values are vanilla's secret IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Encode, Decode)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum SecretKind {
    /// Removes the secret of a layer below.
    None = 0x00,
    GreenRupee = 0x01,
    Hoarder = 0x02,
    Bee = 0x03,
    /// A green rupee, fairy, heart, or nothing, chosen at random.
    RandomPack = 0x04,
    Bomb = 0x05,
    Heart = 0x06,
    Hole = 0x80,
    Portal = 0x82,
    Stairs = 0x84,
    BombableEntrance = 0x86,
}

impl SecretKind {
    pub const ALL: [Self; 11] = [
        Self::None,
        Self::GreenRupee,
        Self::Hoarder,
        Self::Bee,
        Self::RandomPack,
        Self::Bomb,
        Self::Heart,
        Self::Hole,
        Self::Portal,
        Self::Stairs,
        Self::BombableEntrance,
    ];
}

impl std::fmt::Display for SecretKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::None => "None",
            Self::GreenRupee => "Green rupee",
            Self::Hoarder => "Hoarder",
            Self::Bee => "Bee",
            Self::RandomPack => "Random pack",
            Self::Bomb => "Bomb",
            Self::Heart => "Heart",
            Self::Hole => "Hole",
            Self::Portal => "Portal",
            Self::Stairs => "Stairs",
            Self::BombableEntrance => "Bombable entrance",
        })
    }
}

/// A sprite as a layer defines or overrides it. Within an area, a sprite is identified by its
/// tile; the last selected layer with an entry for the tile gives its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Encode, Decode)]
#[serde(deny_unknown_fields)]
pub struct Sprite {
    /// In 16x16 tiles from the area's top-left.
    pub tile: [u8; 2],
    pub kind: SpriteKind,
}

impl Sprite {
    /// The tile's index in the game's overworld sprite map, which is divided into blocks of 16x16
    /// tiles, with four blocks per row.
    pub fn get_map_index(&self) -> u16 {
        let [x, y] = self.tile.map(u16::from);
        (y / 16 * 4 + x / 16) * 0x100 + y % 16 * 0x10 + x % 16
    }
}

/// The sprites that vanilla places on the overworld. The values are sprite IDs, except as noted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Encode, Decode)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum SpriteKind {
    Raven = 0x00,
    Vulture = 0x01,
    Octorok = 0x08,
    FourWayOctorok = 0x0a,
    Cucco = 0x0b,
    Buzzblob = 0x0d,
    Snapdragon = 0x0e,
    Octoballoon = 0x0f,
    Hinox = 0x11,
    Moblin = 0x12,
    ThievesTownGrate = 0x14,
    BushHoarder = 0x17,
    Poe = 0x19,
    Smithy = 0x1a,
    FluteQuest = 0x1d,
    Ropa = 0x22,
    TalkingTree = 0x25,
    Deadrock = 0x27,
    SweepingLady = 0x2a,
    Hobo = 0x2b,
    Lumberjacks = 0x2c,
    FluteKid = 0x2e,
    RaceGameLady = 0x2f,
    RaceGameGuy = 0x30,
    /// An invisible trigger that Link pulls for rupees.
    RupeePull = 0x33,
    YoungSnitch = 0x34,
    Witch = 0x36,
    Waterfall = 0x37,
    Locksmith = 0x39,
    /// The item in the Lumberjack tree.
    BonkItem = 0x3b,
    KakarikoKid = 0x3c,
    OldSnitch = 0x3d,
    RockHoarder = 0x3e,
    TutorialGuard = 0x3f,
    LightningGate = 0x40,
    BlueGuard = 0x41,
    GreenGuard = 0x42,
    RedSpearGuard = 0x43,
    ChargingGuard = 0x45,
    BlueArcher = 0x46,
    GreenBushGuard = 0x47,
    RedJavelinGuard = 0x48,
    RedBushGuard = 0x49,
    BombGuard = 0x4a,
    GreenKnifeGuard = 0x4b,
    Geldman = 0x4c,
    Toppo = 0x4d,
    ArmosStatue = 0x51,
    KingZora = 0x52,
    Zora = 0x55,
    WalkingZora = 0x56,
    DesertStatue = 0x57,
    Crab = 0x58,
    LostWoodsBird = 0x59,
    LostWoodsSquirrel = 0x5a,
    MasterSword = 0x62,
    RunningBoy = 0x74,
    BottleMerchant = 0x75,
    Bee = 0x79,
    GroveOstrich = 0x9e,
    GroveRabbit = 0x9f,
    GroveBird = 0xa0,
    GreenZirro = 0xa8,
    BlueZirro = 0xa9,
    Pikit = 0xaa,
    Apple = 0xac,
    PedestalPlaque = 0xb3,
    PurpleChest = 0xb4,
    Kiki = 0xb6,
    Bully = 0xb9,
    Whirlpool = 0xba,
    Catfish = 0xc0,
    Thief = 0xc4,
    Medusa = 0xc5,
    Tektite = 0xc9,
    Swamola = 0xcf,
    Lynel = 0xd0,
    ChimneySmoke = 0xd1,
    FloppingFish = 0xd2,
    Stal = 0xd3,
    Landmine = 0xd4,
    DiggingGameGuy = 0xd5,
    Heart = 0xd8,
    BlueRupee = 0xda,
    RedRupee = 0xdb,
    OneBomb = 0xdc,
    FourBombs = 0xdd,
    EightBombs = 0xde,
    LargeMagic = 0xe0,
    Fairy = 0xe3,
    Mushroom = 0xe7,
    FakeMasterSword = 0xe8,
    HeartPiece = 0xeb,
    MedallionTablet = 0xf2,
    /// Marks a position for the sprites of its area.
    PositionMarker = 0xf3,
    /// Drops boulders throughout its area, whatever its tile.
    BoulderSpawner = 0xf4,
    /// Removes the sprite of a layer below. Not a sprite ID.
    None = 0xff,
}

impl SpriteKind {
    pub const ALL: [Self; 97] = [
        Self::Raven,
        Self::Vulture,
        Self::Octorok,
        Self::FourWayOctorok,
        Self::Cucco,
        Self::Buzzblob,
        Self::Snapdragon,
        Self::Octoballoon,
        Self::Hinox,
        Self::Moblin,
        Self::ThievesTownGrate,
        Self::BushHoarder,
        Self::Poe,
        Self::Smithy,
        Self::FluteQuest,
        Self::Ropa,
        Self::TalkingTree,
        Self::Deadrock,
        Self::SweepingLady,
        Self::Hobo,
        Self::Lumberjacks,
        Self::FluteKid,
        Self::RaceGameLady,
        Self::RaceGameGuy,
        Self::RupeePull,
        Self::YoungSnitch,
        Self::Witch,
        Self::Waterfall,
        Self::Locksmith,
        Self::BonkItem,
        Self::KakarikoKid,
        Self::OldSnitch,
        Self::RockHoarder,
        Self::TutorialGuard,
        Self::LightningGate,
        Self::BlueGuard,
        Self::GreenGuard,
        Self::RedSpearGuard,
        Self::ChargingGuard,
        Self::BlueArcher,
        Self::GreenBushGuard,
        Self::RedJavelinGuard,
        Self::RedBushGuard,
        Self::BombGuard,
        Self::GreenKnifeGuard,
        Self::Geldman,
        Self::Toppo,
        Self::ArmosStatue,
        Self::KingZora,
        Self::Zora,
        Self::WalkingZora,
        Self::DesertStatue,
        Self::Crab,
        Self::LostWoodsBird,
        Self::LostWoodsSquirrel,
        Self::MasterSword,
        Self::RunningBoy,
        Self::BottleMerchant,
        Self::Bee,
        Self::GroveOstrich,
        Self::GroveRabbit,
        Self::GroveBird,
        Self::GreenZirro,
        Self::BlueZirro,
        Self::Pikit,
        Self::Apple,
        Self::PedestalPlaque,
        Self::PurpleChest,
        Self::Kiki,
        Self::Bully,
        Self::Whirlpool,
        Self::Catfish,
        Self::Thief,
        Self::Medusa,
        Self::Tektite,
        Self::Swamola,
        Self::Lynel,
        Self::ChimneySmoke,
        Self::FloppingFish,
        Self::Stal,
        Self::Landmine,
        Self::DiggingGameGuy,
        Self::Heart,
        Self::BlueRupee,
        Self::RedRupee,
        Self::OneBomb,
        Self::FourBombs,
        Self::EightBombs,
        Self::LargeMagic,
        Self::Fairy,
        Self::Mushroom,
        Self::FakeMasterSword,
        Self::HeartPiece,
        Self::MedallionTablet,
        Self::PositionMarker,
        Self::BoulderSpawner,
        Self::None,
    ];
}
impl std::fmt::Display for SpriteKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Raven => "Raven",
            Self::Vulture => "Vulture",
            Self::Octorok => "Octorok",
            Self::FourWayOctorok => "Four-way octorok",
            Self::Cucco => "Cucco",
            Self::Buzzblob => "Buzzblob",
            Self::Snapdragon => "Snapdragon",
            Self::Octoballoon => "Octoballoon",
            Self::Hinox => "Hinox",
            Self::Moblin => "Moblin",
            Self::ThievesTownGrate => "Thieves' Town grate",
            Self::BushHoarder => "Bush hoarder",
            Self::Poe => "Poe",
            Self::Smithy => "Smithy",
            Self::FluteQuest => "Flute quest",
            Self::Ropa => "Ropa",
            Self::TalkingTree => "Talking tree",
            Self::Deadrock => "Deadrock",
            Self::SweepingLady => "Sweeping lady",
            Self::Hobo => "Hobo",
            Self::Lumberjacks => "Lumberjacks",
            Self::FluteKid => "Flute kid",
            Self::RaceGameLady => "Race game lady",
            Self::RaceGameGuy => "Race game guy",
            Self::RupeePull => "Rupee pull",
            Self::YoungSnitch => "Young snitch",
            Self::Witch => "Witch",
            Self::Waterfall => "Waterfall",
            Self::Locksmith => "Locksmith",
            Self::BonkItem => "Bonk item",
            Self::KakarikoKid => "Kakariko kid",
            Self::OldSnitch => "Old snitch",
            Self::RockHoarder => "Rock hoarder",
            Self::TutorialGuard => "Tutorial guard",
            Self::LightningGate => "Lightning gate",
            Self::BlueGuard => "Blue guard",
            Self::GreenGuard => "Green guard",
            Self::RedSpearGuard => "Red spear guard",
            Self::ChargingGuard => "Charging guard",
            Self::BlueArcher => "Blue archer",
            Self::GreenBushGuard => "Green bush guard",
            Self::RedJavelinGuard => "Red javelin guard",
            Self::RedBushGuard => "Red bush guard",
            Self::BombGuard => "Bomb guard",
            Self::GreenKnifeGuard => "Green knife guard",
            Self::Geldman => "Geldman",
            Self::Toppo => "Toppo",
            Self::ArmosStatue => "Armos statue",
            Self::KingZora => "King Zora",
            Self::Zora => "Zora",
            Self::WalkingZora => "Walking Zora",
            Self::DesertStatue => "Desert statue",
            Self::Crab => "Crab",
            Self::LostWoodsBird => "Lost Woods bird",
            Self::LostWoodsSquirrel => "Lost Woods squirrel",
            Self::MasterSword => "Master Sword",
            Self::RunningBoy => "Running boy",
            Self::BottleMerchant => "Bottle merchant",
            Self::Bee => "Bee",
            Self::GroveOstrich => "Grove ostrich",
            Self::GroveRabbit => "Grove rabbit",
            Self::GroveBird => "Grove bird",
            Self::GreenZirro => "Green zirro",
            Self::BlueZirro => "Blue zirro",
            Self::Pikit => "Pikit",
            Self::Apple => "Apple",
            Self::PedestalPlaque => "Pedestal plaque",
            Self::PurpleChest => "Purple chest",
            Self::Kiki => "Kiki",
            Self::Bully => "Bully",
            Self::Whirlpool => "Whirlpool",
            Self::Catfish => "Catfish",
            Self::Thief => "Thief",
            Self::Medusa => "Medusa",
            Self::Tektite => "Tektite",
            Self::Swamola => "Swamola",
            Self::Lynel => "Lynel",
            Self::ChimneySmoke => "Chimney smoke",
            Self::FloppingFish => "Flopping fish",
            Self::Stal => "Stal",
            Self::Landmine => "Landmine",
            Self::DiggingGameGuy => "Digging game guy",
            Self::Heart => "Heart",
            Self::BlueRupee => "Blue rupee",
            Self::RedRupee => "Red rupee",
            Self::OneBomb => "One bomb",
            Self::FourBombs => "Four bombs",
            Self::EightBombs => "Eight bombs",
            Self::LargeMagic => "Large magic",
            Self::Fairy => "Fairy",
            Self::Mushroom => "Mushroom",
            Self::FakeMasterSword => "Fake Master Sword",
            Self::HeartPiece => "Piece of Heart",
            Self::MedallionTablet => "Medallion tablet",
            Self::PositionMarker => "Position marker",
            Self::BoulderSpawner => "Boulder spawner",
            Self::None => "None",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Encode, Decode)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Background {
    Bg1 = 0,
    Bg2 = 1,
}

impl std::fmt::Display for Background {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bg1 => write!(f, "BG1"),
            Self::Bg2 => write!(f, "BG2"),
        }
    }
}

#[derive(Clone, Debug, Encode, Decode)]
pub struct TileGrid {
    /// Width and height in 8x8 tiles, rather than editor screens or pixels.
    pub width: u8,
    pub height: u8,
    /// Sparse placements. Omitted positions are empty; layer compositing skips them.
    pub tiles: Vec<TilePlacement>,
}

#[derive(Clone, Debug, Encode, Decode)]
pub struct DynamicTileGroup {
    pub kind: DynamicTileType,
    pub variants: Vec<DynamicTileVariant>,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Encode, Decode,
)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum DynamicTileType {
    CutGrass = 0,
    DigTerrain = 1,
    GreenBush = 2,
    HeavyBush = 3,
    HammerPeg = 4,
    LiftSign = 5,
    SmallGrayRock = 6,
    SmallBlackRock = 7,
    LargeGrayRock = 8,
    LargeBlackRock = 9,
    RockPile = 10,
    SecretHole = 11,
    SecretPortal = 12,
    SecretBombableEntrance = 13,
    SecretStairs = 14,
    WoodenDoor = 15,
    SanctuaryDoor = 16,
    HyruleCastleDoor = 17,
    GraveCorpse = 18,
    GraveStairs = 19,
    GravePit = 20,
    HyruleCastleGate = 21,
}

impl DynamicTileType {
    pub const ALL: [Self; 22] = [
        Self::CutGrass,
        Self::DigTerrain,
        Self::GreenBush,
        Self::HeavyBush,
        Self::HammerPeg,
        Self::LiftSign,
        Self::SmallGrayRock,
        Self::SmallBlackRock,
        Self::LargeGrayRock,
        Self::LargeBlackRock,
        Self::RockPile,
        Self::SecretHole,
        Self::SecretPortal,
        Self::SecretBombableEntrance,
        Self::SecretStairs,
        Self::WoodenDoor,
        Self::SanctuaryDoor,
        Self::HyruleCastleDoor,
        Self::GraveCorpse,
        Self::GraveStairs,
        Self::GravePit,
        Self::HyruleCastleGate,
    ];

    pub fn size(self) -> (usize, usize) {
        match self {
            Self::LargeGrayRock
            | Self::LargeBlackRock
            | Self::RockPile
            | Self::SecretStairs
            | Self::SanctuaryDoor
            | Self::HyruleCastleDoor => (4, 4),
            Self::GraveCorpse | Self::GraveStairs | Self::GravePit => (4, 6),
            Self::HyruleCastleGate => (8, 4),
            Self::SecretBombableEntrance | Self::WoodenDoor => (4, 2),
            _ => (2, 2),
        }
    }

    pub fn after_frame_count(self) -> usize {
        match self {
            Self::SanctuaryDoor => 3,
            Self::HyruleCastleDoor => 2,
            _ => 1,
        }
    }

    pub fn expected_property(self) -> Option<u8> {
        match self {
            Self::CutGrass => Some(0x40),
            Self::DigTerrain => Some(0x48),
            Self::GreenBush => Some(0x50),
            Self::HeavyBush => Some(0x51),
            Self::HammerPeg => Some(0x27),
            Self::LiftSign => Some(0x54),
            Self::SmallGrayRock => Some(0x52),
            Self::SmallBlackRock => Some(0x53),
            Self::LargeGrayRock => Some(0x55),
            Self::LargeBlackRock => Some(0x56),
            Self::RockPile => Some(0x57),
            Self::GraveCorpse | Self::GraveStairs | Self::GravePit => Some(0x42),
            _ => None,
        }
    }

    pub fn expects_property_at(self, x: usize, y: usize, width: usize, height: usize) -> bool {
        match self {
            Self::GraveCorpse | Self::GraveStairs | Self::GravePit => {
                y + 2 == height && (x == width / 2 - 1 || x == width / 2)
            }
            _ => true,
        }
    }
}

impl std::fmt::Display for DynamicTileType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::CutGrass => "Cut grass",
            Self::DigTerrain => "Dig terrain",
            Self::GreenBush => "Cut/lift green bush",
            Self::HeavyBush => "Cut/lift heavy bush",
            Self::HammerPeg => "Hammer peg",
            Self::LiftSign => "Lift sign",
            Self::SmallGrayRock => "Lift small gray rock",
            Self::SmallBlackRock => "Lift small black rock",
            Self::LargeGrayRock => "Lift large gray rock",
            Self::LargeBlackRock => "Lift large black rock",
            Self::RockPile => "Dash through rock pile",
            Self::SecretHole => "Reveal hole",
            Self::SecretPortal => "Reveal portal",
            Self::SecretBombableEntrance => "Reveal bombable entrance",
            Self::SecretStairs => "Reveal stairs",
            Self::WoodenDoor => "Open wooden door",
            Self::SanctuaryDoor => "Open Sanctuary door",
            Self::HyruleCastleDoor => "Open Hyrule Castle door",
            Self::GraveCorpse => "Open grave with corpse",
            Self::GraveStairs => "Open grave with stairs",
            Self::GravePit => "Open grave with pit",
            Self::HyruleCastleGate => "Open Hyrule Castle gate",
        })
    }
}

#[derive(Clone, Debug, Encode, Decode)]
pub struct DynamicTileVariant {
    pub before: TileGrid,
    pub after_frames: Vec<TileGrid>,
    /// Areas using this variant, resolved from the seed’s composited BG2 grids.
    pub areas: Option<Vec<usize>>,
}

#[derive(Clone, Debug, Encode, Decode)]
pub struct Cutscene {
    pub event: CutsceneEvent,
    pub actions: Vec<CutsceneAction>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Encode, Decode)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum CutsceneEvent {
    PalaceOfDarknessEntranceOpened = 1,
    SkullWoodsEntranceOpened = 2,
    MiseryMireEntranceOpened = 3,
    TurtleRockEntranceOpened = 4,
    GanonsTowerEntranceOpened = 5,
}

#[derive(Clone, Debug, Serialize, Deserialize, Encode, Decode)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
#[repr(u8)]
pub enum CutsceneAction {
    Wait {
        frames: u8,
        #[serde(skip_serializing_if = "Option::is_none")]
        fast_frames: Option<u8>,
    } = 0,
    PlaySound {
        channel: u8,
        sound: u8,
    } = 1,
    PlayMusic {
        song: u8,
    } = 2,
    /// Name of a layer in the enclosing area theme.
    Draw {
        layer: String,
    } = 3,
    SetComplete = 4,
    StartShake = 5,
    StopShake = 6,
    End = 7,
}
