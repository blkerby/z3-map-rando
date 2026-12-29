//! The JSON files of an ALTTPRetiling project, as the editor writes them and the compiler reads
//! them.

use retiling_catalog::{
    Background, BackgroundLayering, Color, CutsceneAction, CutsceneEvent, DynamicTileType,
    Entrance, PaletteId, Secret, Sprite, TileId,
};
use serde::{Deserialize, Serialize};
use serde_repr::{Deserialize_repr, Serialize_repr};

/// Color indexes of an 8x8 tile, by row.
pub type Pixels = [[u8; 8]; 8];

/// A palette file, `Palettes/<name>.json`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Palette {
    pub id: PaletteId,
    pub colors: [Color; 16],
    pub tiles: Vec<Tile>,
    #[serde(default)]
    pub animated_tile_groups: Vec<AnimatedTileGroup>,
}

#[derive(Copy, Clone, Serialize, Deserialize, Default, Debug, PartialEq, Eq, Hash)]
#[serde(deny_unknown_fields)]
pub struct Tile {
    pub id: Option<TileId>,
    pub priority: bool,
    pub collision: u8,
    pub h_flippable: bool,
    pub v_flippable: bool,
    pub pixels: Pixels,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AnimatedTileGroup {
    pub base_tile: TileId,
    pub frames: Vec<[Pixels; 16]>,
    pub frame_hold: u16,
    pub phase_offset: u16,
}

#[derive(Clone, Copy, Serialize_repr, Deserialize_repr, Default, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Flip {
    #[default]
    None = 0,
    Horizontal = 1,
    Vertical = 2,
    Both = 3,
}

impl Flip {
    pub fn flip_horizontally(self) -> Self {
        match self {
            Flip::None => Flip::Horizontal,
            Flip::Horizontal => Flip::None,
            Flip::Vertical => Flip::Both,
            Flip::Both => Flip::Vertical,
        }
    }

    pub fn flip_vertically(self) -> Self {
        match self {
            Flip::None => Flip::Vertical,
            Flip::Horizontal => Flip::Both,
            Flip::Vertical => Flip::None,
            Flip::Both => Flip::Horizontal,
        }
    }

    pub fn apply_to_pixels(self, mut pixels: Pixels) -> Pixels {
        match self {
            Flip::None => {}
            Flip::Horizontal => {
                for row in pixels.iter_mut() {
                    row.reverse();
                }
            }
            Flip::Vertical => {
                pixels.reverse();
            }
            Flip::Both => {
                for row in pixels.iter_mut() {
                    row.reverse();
                }
                pixels.reverse();
            }
        }
        pixels
    }

    pub fn apply_to_tile(self, mut tile: Tile) -> Tile {
        if (0x10..0x1c).contains(&tile.collision) {
            tile.collision ^= self as u8;
        }
        tile.pixels = self.apply_to_pixels(tile.pixels);
        tile
    }

    pub fn apply_to_flip(self, mut flip: Flip) -> Flip {
        match self {
            Flip::None => {}
            Flip::Horizontal => {
                flip = flip.flip_horizontally();
            }
            Flip::Vertical => {
                flip = flip.flip_vertically();
            }
            Flip::Both => {
                flip = flip.flip_horizontally();
                flip = flip.flip_vertically();
            }
        }
        flip
    }
}

/// An area theme file, `Areas/<area>/<theme>.json`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub world: World,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other_world_area: Option<String>,
    pub vanilla_map_id: Option<u8>,
    pub bg_color: Color,
    #[serde(default)]
    pub bg_layering: BackgroundLayering,
    #[serde(default = "get_default_camera_follow")]
    pub bg_camera_follow_x: f32,
    #[serde(default)]
    pub bg_camera_drift_x: f32,
    #[serde(default = "get_default_camera_follow")]
    pub bg_camera_follow_y: f32,
    #[serde(default)]
    pub bg_camera_drift_y: f32,
    /// Width and height in screens.
    pub size: [u8; 2],
    pub layers: Vec<Layer>,
}

fn get_default_camera_follow() -> f32 {
    1.0
}

#[derive(Copy, Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum World {
    Light,
    Dark,
    Special,
}

impl World {
    pub const ALL: [Self; 3] = [Self::Light, Self::Dark, Self::Special];
}

impl std::fmt::Display for World {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
            Self::Special => "Special",
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub name: String,
    #[serde(default)]
    pub condition: Option<String>,
    pub background: Background,
    pub screens: Vec<Screen>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<Map>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entrances: Vec<Entrance>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub secrets: Vec<Secret>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sprites: Vec<Sprite>,
    /// Absent if `sprites` also applies after Agahnim is defeated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sprites_after_agahnim: Option<Vec<Sprite>>,
}

/// A rectangle of a layer's 8x8 tiles; cells outside every screen are transparent.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Screen {
    pub position: [u16; 2],
    pub size: [u16; 2],
    pub palettes: Vec<Vec<Option<PaletteId>>>,
    pub tiles: Vec<Vec<Option<TileId>>>,
    pub flips: Vec<Vec<Option<Flip>>>,
}

/// A layer's tiles on the overworld map, two per screen in each direction.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Map {
    pub palettes: Vec<Vec<Option<PaletteId>>>,
    pub tiles: Vec<Vec<Option<TileId>>>,
    pub flips: Vec<Vec<Option<Flip>>>,
}

/// The cutscenes of an area theme, `Areas/<area>/<theme>/cutscenes.json`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cutscenes {
    pub cutscenes: Vec<Cutscene>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cutscene {
    pub actions: Vec<CutsceneAction>,
    pub event: CutsceneEvent,
}

/// The dynamic tile file, `DynamicTiles/replacements.json`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DynamicTiles {
    pub groups: Vec<DynamicTileGroup>,
}

#[derive(Clone, Serialize, Deserialize, Default, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DynamicTileGrid {
    pub tiles: Vec<Vec<Option<TilePlacement>>>,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DynamicTileVariant {
    pub before: DynamicTileGrid,
    pub after_frames: Vec<DynamicTileGrid>,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DynamicTileGroup {
    #[serde(rename = "type")]
    pub kind: DynamicTileType,
    pub variants: Vec<DynamicTileVariant>,
}

#[derive(Copy, Clone, Serialize, Deserialize, Default, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TilePlacement {
    pub palette: PaletteId,
    pub tile: TileId,
    pub flip: Flip,
}
