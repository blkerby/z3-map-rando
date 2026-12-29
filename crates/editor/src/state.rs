use anyhow::{Context, Result, bail};
use hashbrown::{HashMap, HashSet};
use log::info;
use notify::Watcher;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use serde::{Deserialize, Serialize};

use crate::{
    message::{Message, SelectionSource},
    persist::{self, load_area, save_area},
};

pub type ColorValue = u8; // Color value (0-31)
pub type ColorIdx = u8; // Index into 4bpp palette (0-15)
pub type PaletteId = u16; // external ID of the palette
pub type PaletteIdx = usize; // internal ID of the palette (index into State.palettes)
pub type TileIdx = u16; // Index into palette's tile list
pub type PixelCoord = u8; // Index into 8x8 row or column (0-7)
pub type TileCoord = u16; // Index into area: number of 8x8 tiles from top-left corner
pub type AreaName = String;
pub type ThemeName = String;
pub type CollisionType = u8;
pub type ColorRGB = [ColorValue; 3];
pub type TilePixels = [[ColorIdx; 8]; 8];

pub use retiling_catalog::{
    Background, BackgroundLayering, DynamicTileType, Entrance, EntranceKind, Secret, SecretKind,
    Sprite, SpriteKind, merge_entrances,
};
pub use retiling_compiler::source::{
    AnimatedTileGroup, DynamicTileGrid, DynamicTileGroup, DynamicTileVariant, Flip, Tile,
    TilePlacement, World,
};

pub fn get_cloud_world(area_name: &str) -> Option<World> {
    match area_name {
        "Light World Clouds" => Some(World::Light),
        "Dark World Clouds" => Some(World::Dark),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapUsage {
    pub palettes: usize,
    pub general_tiles: usize,
    pub room_specific_tiles: usize,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DynamicTileTarget {
    Before,
    After(usize),
}

#[derive(Default, Debug)]
pub struct DynamicTiles {
    pub modified: bool,
    pub groups: Vec<DynamicTileGroup>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AreaId {
    pub area: AreaName,
    pub theme: ThemeName,
}

#[derive(Clone, Default, Debug)]
pub struct Palette {
    pub modified: bool,
    pub name: String,
    pub id: PaletteId,
    pub colors: [ColorRGB; 16],
    pub tiles: Vec<Tile>,
    pub animated_tile_groups: Vec<AnimatedTileGroup>,
}

impl Palette {
    pub fn validate_animated_tile_groups(&self) -> Result<()> {
        let mut base_tiles = HashSet::new();
        for group in &self.animated_tile_groups {
            if group.base_tile % 16 != 0
                || group.base_tile as usize + 16 > self.tiles.len()
                || group.frames.is_empty()
                || group.frame_hold == 0
                || !base_tiles.insert(group.base_tile)
            {
                bail!("invalid animated tile group at tile {}", group.base_tile);
            }
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PixelTarget {
    Regular(TileIdx),
    Animated { tile_idx: TileIdx, frame: usize },
}

#[derive(Serialize, Deserialize, Clone)]
pub struct GlobalConfig {
    #[serde(skip_serializing, skip_deserializing)]
    pub modified: bool,
    pub project_dir: Option<PathBuf>,
    #[serde(default = "default_pixel_size")]
    pub pixel_size: f32,
    #[serde(default = "default_grid_alpha")]
    pub grid_alpha: f32,
    /// Vanilla ROM, for importing and launching.
    #[serde(default)]
    pub rom_path: Option<PathBuf>,
    /// Emulator executable, started with a launched ROM's path as its only argument.
    #[serde(default)]
    pub emulator_path: Option<PathBuf>,
}

pub const MIN_PIXEL_SIZE: f32 = 1.0;
pub const MAX_PIXEL_SIZE: f32 = 8.0;

fn default_pixel_size() -> f32 {
    3.0
}

fn default_grid_alpha() -> f32 {
    0.1
}

impl Default for GlobalConfig {
    fn default() -> Self {
        Self {
            modified: true,
            project_dir: None,
            pixel_size: default_pixel_size(),
            grid_alpha: default_grid_alpha(),
            rom_path: None,
            emulator_path: None,
        }
    }
}

pub fn is_valid_layer_name(name: &str) -> bool {
    !name.is_empty() && Path::new(name).file_name().and_then(|name| name.to_str()) == Some(name)
}

#[derive(Clone, Debug)]
pub struct Layer {
    pub modified: bool,
    pub condition: String,
    pub name: String,
    pub background: Background,
    pub tiles: Vec<Vec<Option<TilePlacement>>>,
    pub map: Option<Vec<Vec<Option<TilePlacement>>>>,
    pub entrances: Vec<Entrance>,
    pub secrets: Vec<Secret>,
    pub sprites: Vec<Sprite>,
    /// Replaces the layer's `sprites` once Agahnim is defeated.
    pub sprites_after_agahnim: Option<Vec<Sprite>>,
}

impl Layer {
    pub fn get_sprites(&self, after_agahnim: bool) -> &[Sprite] {
        match &self.sprites_after_agahnim {
            Some(sprites) if after_agahnim => sprites,
            _ => &self.sprites,
        }
    }
}

/// Whether the editor keeps a sprite in place, because other data or scripts may depend on its
/// position.
pub fn is_sprite_locked(kind: SpriteKind) -> bool {
    matches!(
        kind,
        // The spoiler map and hint markers show these item locations at fixed positions
        // (`patcher::map_points`). The flute kid is also Stumpy.
        SpriteKind::HeartPiece
            | SpriteKind::Mushroom
            | SpriteKind::MedallionTablet
            | SpriteKind::BottleMerchant
            | SpriteKind::Catfish
            | SpriteKind::PurpleChest
            | SpriteKind::DiggingGameGuy
            | SpriteKind::FluteKid
            // Map markers and arrival points have fixed positions (`patcher::topology`).
            | SpriteKind::Whirlpool
            // The snitches run to the position markers.
            | SpriteKind::YoungSnitch
            | SpriteKind::OldSnitch
            | SpriteKind::PositionMarker
            // Parts of scripted scenes, or tied to scenery.
            | SpriteKind::GroveOstrich
            | SpriteKind::GroveRabbit
            | SpriteKind::GroveBird
            | SpriteKind::RaceGameLady
            | SpriteKind::RaceGameGuy
            | SpriteKind::Smithy
            | SpriteKind::Kiki
            | SpriteKind::KingZora
            | SpriteKind::FluteQuest
            | SpriteKind::MasterSword
            | SpriteKind::FakeMasterSword
            | SpriteKind::PedestalPlaque
            | SpriteKind::BonkItem
            | SpriteKind::LightningGate
            | SpriteKind::ThievesTownGrate
            | SpriteKind::Waterfall
    )
}

pub struct Area {
    pub modified: bool,
    pub name: AreaName,
    pub theme: ThemeName,
    pub vanilla_map_id: Option<u8>,
    pub world: World,
    pub other_world_area: Option<AreaName>,
    pub bg_color: ColorRGB,
    pub bg_layering: BackgroundLayering,
    pub bg_camera_follow_x: f32,
    pub bg_camera_drift_x: f32,
    pub bg_camera_follow_y: f32,
    pub bg_camera_drift_y: f32,
    // X and Y dimensions, measured in number of screens:
    pub size: (u8, u8),
    pub layers: Vec<Layer>,
}

impl Area {
    pub fn id(&self) -> AreaId {
        AreaId {
            area: self.name.clone(),
            theme: self.theme.clone(),
        }
    }

    pub fn get_grid_size(&self, room_map: bool) -> (TileCoord, TileCoord) {
        let scale = if room_map { 2 } else { 32 };
        (
            self.size.0 as TileCoord * scale,
            self.size.1 as TileCoord * scale,
        )
    }

    pub fn get_layer_coords(
        &self,
        room_map: bool,
        x: TileCoord,
        y: TileCoord,
    ) -> Result<(usize, usize)> {
        let (width, height) = self.get_grid_size(room_map);
        if x >= width || y >= height {
            bail!("out of range");
        }
        Ok((x as usize, y as usize))
    }

    pub fn get_layer_placement(
        &self,
        room_map: bool,
        layer_idx: usize,
        x: TileCoord,
        y: TileCoord,
    ) -> Result<Option<TilePlacement>> {
        let (x, y) = self.get_layer_coords(room_map, x, y)?;
        let layer = self.layers.get(layer_idx).context("layer not found")?;
        if room_map {
            Ok(layer.map.as_ref().and_then(|map| map[y][x]))
        } else {
            Ok(layer.tiles[y][x])
        }
    }

    pub fn set_layer_placement(
        &mut self,
        room_map: bool,
        layer_idx: usize,
        x: TileCoord,
        y: TileCoord,
        placement: Option<TilePlacement>,
    ) -> Result<()> {
        let (x, y) = self.get_layer_coords(room_map, x, y)?;
        let (width, height) = self.get_grid_size(room_map);
        let layer = self.layers.get_mut(layer_idx).context("layer not found")?;
        if room_map {
            if placement.is_some() {
                let map = layer
                    .map
                    .get_or_insert_with(|| vec![vec![None; width as usize]; height as usize]);
                map[y][x] = placement;
            } else if let Some(map) = &mut layer.map {
                map[y][x] = None;
                if map.iter().flatten().all(Option::is_none) {
                    layer.map = None;
                }
            }
        } else {
            layer.tiles[y][x] = placement;
            layer.modified = true;
        }
        self.modified = true;
        Ok(())
    }

    pub fn get_unique_palettes(&self) -> Vec<PaletteId> {
        let mut palettes: HashSet<PaletteId> = HashSet::new();
        for layer in &self.layers {
            for row in &layer.tiles {
                for placement in row.iter().flatten() {
                    palettes.insert(placement.palette);
                }
            }
        }
        let mut palettes: Vec<PaletteId> = palettes.into_iter().collect();
        palettes.sort();
        palettes
    }
}

pub enum Dialogue {
    Settings,
    ImportROMConfirm,
    ImportROMProgress,
    AddPalette {
        name: String,
        id: PaletteId,
    },
    RenamePalette {
        name: String,
    },
    DeletePalette,
    AnimatedTiles {
        base_tile: Option<TileIdx>,
        frame: usize,
        tile: usize,
    },
    AddArea {
        name: AreaName,
        size: (u8, u8),
        world: World,
    },
    EditArea {
        name: AreaName,
    },
    DeleteArea,
    AddTheme {
        name: ThemeName,
    },
    RenameTheme {
        name: ThemeName,
    },
    DeleteTheme,
    Help,
    LaunchProgress,
    Error(String),
    RebuildProject,
    ModifiedReload,
    MovingTilesProgress,
    MoveTiles {
        src_selection: TileBlock,
        dst_selection: TileBlock,
    },
}

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct TileBlock {
    pub size: (TileCoord, TileCoord),
    pub placements: Vec<Vec<Option<TilePlacement>>>,
}

// At the moment, Iced's support for tracking widget focus is fairly incomplete,
// so we handle it manually. This is used to determine the behavior of
// keyboard inputs (e.g. arrow keys to move through pick-lists or navigate grids).
#[derive(Copy, Clone, Default, Debug)]
pub enum Focus {
    #[default]
    None,
    PickArea(AreaPosition),
    PickTheme(AreaPosition),
    Area(AreaPosition),
    PickPalette,
    PickDynamicTileType,
    PaletteColor,
    GraphicsPixel,
    TilesetTile,
}

#[derive(Copy, Clone, Default, Debug)]
pub enum SidePanelView {
    #[default]
    Tileset,
    Area,
}

/// The kind of map object shown over the main area, along with its panel.
#[derive(Copy, Clone, Default, Debug, PartialEq, Eq)]
pub enum ObjectView {
    #[default]
    None,
    Entrances,
    Secrets,
    Sprites,
}

impl ObjectView {
    pub const ALL: [Self; 4] = [Self::None, Self::Entrances, Self::Secrets, Self::Sprites];
}

impl std::fmt::Display for ObjectView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::None => "None",
            Self::Entrances => "Entrances",
            Self::Secrets => "Secrets",
            Self::Sprites => "Sprites",
        })
    }
}

#[derive(Copy, Clone, Default, Debug, PartialEq, Eq)]
pub enum AreaPosition {
    #[default]
    Main,
    Side,
}

#[derive(Copy, Clone, Default, Debug, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Select,
    Brush,
    Erase,
    Move,
}

pub struct EditorState {
    pub global_config_path: PathBuf,
    pub global_config: GlobalConfig,

    // Project data: Areas are loaded/unloaded dynamically
    // to limit memory usage and start-up time. Everything else is fully loaded.
    pub palettes: Vec<Palette>,
    pub dynamic_tiles: DynamicTiles,
    pub edge_variants: Vec<String>,
    pub edge_variant_aliases: BTreeMap<String, Vec<String>>,
    pub slot_aliases: BTreeMap<String, String>,
    pub areas: HashMap<AreaId, Area>,
    pub area_names: Vec<AreaName>,
    pub theme_names: Vec<ThemeName>,

    // Undo functionality:
    pub undo_stack: Vec<(Message, Message)>,
    pub redo_stack: Vec<(Message, Message)>,

    // General editing state:
    pub focus: Focus,
    pub tool: Tool,
    pub shift_brush: bool,
    pub side_panel_view: SidePanelView,
    pub dynamic_tiles_open: bool,
    pub dynamic_tile_type: DynamicTileType,
    pub dynamic_tile_frames: Vec<usize>,

    // Palette editing state:
    pub map_usage: Option<[MapUsage; 2]>,
    pub palette_idx: PaletteIdx,
    pub color_idx: Option<ColorIdx>,
    pub selected_color: ColorRGB,
    pub identify_color: bool,

    // Tile editing state:
    pub tile_idx: Option<TileIdx>,
    pub identify_tile: bool,

    // Graphics editing state:
    pub pixel_coords: Option<(PixelCoord, PixelCoord)>,
    pub pixel_target: Option<PixelTarget>,

    // Area editing state:
    pub main_area_id: AreaId,
    pub side_area_id: AreaId,
    pub selection_source: SelectionSource,
    pub start_coords: Option<(TileCoord, TileCoord)>,
    pub end_coords: Option<(TileCoord, TileCoord)>,
    pub hover_coords: Option<(TileCoord, TileCoord)>,
    pub hover_source: Option<SelectionSource>,
    pub selected_tile_block: TileBlock,
    pub selected_gfx: Vec<Vec<Option<Tile>>>,
    pub show_grid_16: bool,
    pub snap_grid_16: bool,
    pub main_layer_idx: usize,
    pub side_layer_idx: usize,
    pub visible_layers: Vec<bool>,
    pub layer_drawer_open: bool,
    pub edge_preview_open: bool,
    pub object_view: ObjectView,
    pub selected_entrance: Option<u16>,
    /// The 16x16 tile of the main area selected in the Secrets view.
    pub selected_secret: Option<[u8; 2]>,
    /// The 16x16 tile of the main area selected in the Sprites view.
    pub selected_sprite: Option<[u8; 2]>,
    /// Whether the Sprites view shows the sprites present once Agahnim is defeated.
    pub sprites_after_agahnim: bool,
    pub preview_conditions: bool,
    pub preview_edges: Vec<(String, String)>,
    pub preview_visible_layers: Vec<bool>,

    // Filesystem watch (to detect externa modifications)
    pub watcher: Option<notify::RecommendedWatcher>,
    pub watch_paths: Vec<PathBuf>,
    pub watch_enabled: bool,
    pub files_modified_notification: Arc<Mutex<bool>>,

    // Other editor state:
    pub dialogue: Option<Dialogue>,

    // Cached data:
    pub palettes_id_idx_map: HashMap<PaletteId, usize>,
}

impl EditorState {
    pub fn main_area(&self) -> &Area {
        &self.areas[&self.main_area_id]
    }

    pub fn main_area_mut(&mut self) -> &mut Area {
        self.areas.get_mut(&self.main_area_id.clone()).unwrap()
    }

    pub fn side_area(&self) -> &Area {
        &self.areas[&self.side_area_id]
    }

    pub fn area_id(&self, position: AreaPosition) -> &AreaId {
        match position {
            AreaPosition::Main => &self.main_area_id,
            AreaPosition::Side => &self.side_area_id,
        }
    }

    pub fn area_id_mut(&mut self, position: AreaPosition) -> &mut AreaId {
        match position {
            AreaPosition::Main => &mut self.main_area_id,
            AreaPosition::Side => &mut self.side_area_id,
        }
    }

    pub fn area(&self, position: AreaPosition) -> &Area {
        &self.areas[self.area_id(position)]
    }

    pub fn area_mut(&mut self, position: AreaPosition) -> &mut Area {
        self.areas.get_mut(&self.area_id(position).clone()).unwrap()
    }

    pub fn selected_layer_idx(&self, position: AreaPosition) -> usize {
        match position {
            AreaPosition::Main => self.main_layer_idx,
            AreaPosition::Side => self.side_layer_idx,
        }
    }

    /// Visibility of the main area's layers, as previewed or as chosen by hand.
    pub fn get_visible_layers(&self) -> &[bool] {
        if self.preview_conditions {
            &self.preview_visible_layers
        } else {
            &self.visible_layers
        }
    }

    /// The main area's entrances as its visible layers define them.
    pub fn resolve_visible_entrances(&self) -> Vec<Entrance> {
        let visible = self.get_visible_layers();
        let mut merged = BTreeMap::new();
        for (layer_idx, layer) in self.main_area().layers.iter().enumerate() {
            if visible.get(layer_idx) == Some(&true) {
                merge_entrances(&mut merged, &layer.entrances);
            }
        }
        let mut entrances = Vec::new();
        for entrance in merged.into_values() {
            if !entrance.removed && entrance.tiles.is_some() {
                entrances.push(entrance);
            }
        }
        entrances
    }

    /// The main area's secrets as its visible layers before `end` define them: for each tile with
    /// an entry, the last layer to have one and the kind it gives.
    pub fn resolve_visible_secrets(&self, end: usize) -> BTreeMap<[u8; 2], (usize, SecretKind)> {
        let visible = self.get_visible_layers();
        let mut secrets = BTreeMap::new();
        for (layer_idx, layer) in self.main_area().layers.iter().enumerate().take(end) {
            if visible.get(layer_idx) == Some(&true) {
                for secret in &layer.secrets {
                    secrets.insert(secret.tile, (layer_idx, secret.kind));
                }
            }
        }
        secrets
    }

    /// The selected layer's secrets after setting the kinds of some tiles, leaving out entries
    /// that would repeat what the visible layers below define.
    pub fn build_changed_secrets(&self, changes: &[([u8; 2], SecretKind)]) -> Vec<Secret> {
        let below = self.resolve_visible_secrets(self.main_layer_idx);
        let mut secrets = self.main_area().layers[self.main_layer_idx].secrets.clone();
        for &(tile, kind) in changes {
            secrets.retain(|secret| secret.tile != tile);
            let kind_below = below.get(&tile).map_or(SecretKind::None, |&(_, kind)| kind);
            if kind != kind_below {
                secrets.push(Secret { tile, kind });
            }
        }
        secrets.sort_by_key(|secret| secret.tile);
        secrets
    }

    /// The main area's sprites as its visible layers before `end` define them, at the time that the
    /// Sprites view shows: for each tile with an entry, the last layer to have one and the kind it
    /// gives.
    pub fn resolve_visible_sprites(&self, end: usize) -> BTreeMap<[u8; 2], (usize, SpriteKind)> {
        let visible = self.get_visible_layers();
        let mut sprites = BTreeMap::new();
        for (layer_idx, layer) in self.main_area().layers.iter().enumerate().take(end) {
            if visible.get(layer_idx) == Some(&true) {
                for sprite in layer.get_sprites(self.sprites_after_agahnim) {
                    sprites.insert(sprite.tile, (layer_idx, sprite.kind));
                }
            }
        }
        sprites
    }

    /// The selected layer's shown sprite list after setting the kinds of some tiles, leaving out
    /// entries that would repeat what the visible layers below define.
    pub fn build_changed_sprites(&self, changes: &[([u8; 2], SpriteKind)]) -> Vec<Sprite> {
        let below = self.resolve_visible_sprites(self.main_layer_idx);
        let layer = &self.main_area().layers[self.main_layer_idx];
        let mut sprites = layer.get_sprites(self.sprites_after_agahnim).to_vec();
        for &(tile, kind) in changes {
            sprites.retain(|sprite| sprite.tile != tile);
            let kind_below = below.get(&tile).map_or(SpriteKind::None, |&(_, kind)| kind);
            if kind != kind_below {
                sprites.push(Sprite { tile, kind });
            }
        }
        sprites.sort_by_key(|sprite| sprite.tile);
        sprites
    }

    pub fn reset_layer_state(&mut self, position: AreaPosition) {
        let area = self.area(position);
        let bg1 = area
            .layers
            .iter()
            .position(|layer| layer.background == Background::Bg1);
        let bg2 = area
            .layers
            .iter()
            .position(|layer| layer.background == Background::Bg2)
            .unwrap_or(0);
        let layer_count = area.layers.len();
        let size = area.size;
        match position {
            AreaPosition::Main => {
                self.selected_secret = None;
                self.selected_sprite = None;
                self.main_layer_idx = bg2;
                self.visible_layers = vec![false; layer_count];
                if let Some(bg1) = bg1 {
                    self.visible_layers[bg1] = true;
                }
                self.visible_layers[bg2] = true;
                self.preview_visible_layers = self.visible_layers.clone();
                self.preview_edges.clear();
                for (direction, length) in [
                    ("north", size.0),
                    ("south", size.0),
                    ("east", size.1),
                    ("west", size.1),
                ] {
                    let segments = length.div_ceil(2);
                    for segment in 1..=segments {
                        let slot = if segments == 1 {
                            direction.to_string()
                        } else {
                            format!("{direction}-{segment}")
                        };
                        self.preview_edges.push((slot, "closed".to_string()));
                    }
                }
                self.apply_condition_preview();
            }
            AreaPosition::Side => self.side_layer_idx = bg2,
        }
    }

    pub fn apply_condition_preview(&mut self) {
        if !self.preview_conditions {
            return;
        }
        let area = &self.areas[&self.main_area_id];
        for (layer, visible) in area.layers.iter().zip(&mut self.preview_visible_layers) {
            if let Ok(value) = retiling_catalog::condition::evaluate_condition(
                &layer.condition,
                &self.preview_edges,
                &self.edge_variants,
                &self.edge_variant_aliases,
                &self.slot_aliases,
            ) {
                *visible = value;
            }
        }
    }

    pub fn set_area(&mut self, position: AreaPosition, area: Area) -> Result<()> {
        let id = area.id();
        self.areas.insert(id.clone(), area);
        match position {
            AreaPosition::Main => {
                self.main_area_id = id;
            }
            AreaPosition::Side => {
                self.side_area_id = id;
            }
        }
        self.reset_layer_state(position);
        self.cleanup_areas()?;
        Ok(())
    }

    pub fn load_area(&mut self, area_id: &AreaId) -> Result<()> {
        let area = load_area(self, area_id)?;
        self.areas.insert(area_id.clone(), area);
        Ok(())
    }

    pub fn get_area_themes(&self, area_name: &str) -> Vec<ThemeName> {
        if get_cloud_world(area_name).is_some() {
            vec!["Base".to_owned()]
        } else {
            self.theme_names.clone()
        }
    }

    pub fn switch_area(&mut self, position: AreaPosition, area_id: &AreaId) -> Result<()> {
        let mut area_id = area_id.clone();
        if get_cloud_world(&area_id.area).is_some() {
            area_id.theme = "Base".to_owned();
        }
        let changed = self.area_id(position) != &area_id;
        if !self.areas.contains_key(&area_id) {
            self.load_area(&area_id)?;
        }
        *self.area_id_mut(position) = area_id;
        if changed {
            self.reset_layer_state(position);
        }
        self.cleanup_areas()?;
        Ok(())
    }

    pub fn cleanup_areas(&mut self) -> Result<()> {
        // Unload areas that aren't currently in use.
        let mut delete_keys: HashSet<AreaId> = self.areas.keys().cloned().collect();
        delete_keys.remove(&self.main_area_id);
        delete_keys.remove(&self.side_area_id);
        for key in delete_keys {
            save_area(self, &key)?;
            self.areas.remove(&key);
        }
        Ok(())
    }

    pub fn enable_watch_file_changes(&mut self) -> Result<()> {
        if self.watcher.is_none() && !self.watch_paths.is_empty() {
            self.watcher = Some(persist::create_file_watcher(
                self.files_modified_notification.clone(),
            )?);
        }
        if let Some(watcher) = &mut self.watcher {
            if !self.watch_enabled {
                for p in &self.watch_paths {
                    if let Err(e) = watcher.watch(p, notify::RecursiveMode::Recursive) {
                        info!("Unable to watch path {}: {}", p.display(), e);
                    }
                }
            }
            self.watch_enabled = true;
        }
        Ok(())
    }

    pub fn disable_watch_file_changes(&mut self) -> Result<()> {
        if !self.watch_enabled {
            return Ok(());
        }
        self.watch_enabled = false;
        let mut reset_watcher = false;
        if let Some(watcher) = &mut self.watcher {
            for p in &self.watch_paths {
                if let Err(e) = watcher.unwatch(p) {
                    info!(
                        "Unable to unwatch path {}: {}; resetting watcher",
                        p.display(),
                        e
                    );
                    reset_watcher = true;
                    break;
                }
            }
        }
        if reset_watcher {
            // Discard partially removed watches; enable will create a fresh watcher.
            self.watcher = None;
        }
        Ok(())
    }
}

fn get_global_config_path() -> Result<PathBuf> {
    let project_dirs = directories::ProjectDirs::from("", "", "Z3OverworldEditor")
        .context("Unable to open global config directory.")?;
    let config_dir = project_dirs.config_dir();
    let config_path = config_dir.join("config.json");
    Ok(config_path)
}

pub fn ensure_themes_non_empty(state: &mut EditorState) {
    if state.theme_names.is_empty() {
        state.theme_names.push("Base".to_string());
    }
}

pub fn ensure_areas_non_empty(state: &mut EditorState) -> Result<()> {
    if state.area_names.is_empty() {
        state.area_names.push("Example".to_string());
        let area = Area {
            modified: true,
            name: "Example".to_string(),
            theme: "Base".to_string(),
            vanilla_map_id: None,
            world: World::Light,
            other_world_area: None,
            bg_color: [0; 3],
            bg_layering: BackgroundLayering::None,
            bg_camera_follow_x: 1.0,
            bg_camera_drift_x: 0.0,
            bg_camera_follow_y: 1.0,
            bg_camera_drift_y: 0.0,
            size: (2, 2),
            layers: vec![Layer {
                entrances: Vec::new(),
                secrets: Vec::new(),
                sprites: Vec::new(),
                sprites_after_agahnim: None,
                modified: true,
                condition: "true".to_string(),
                name: "Main".to_string(),
                background: Background::Bg2,
                tiles: vec![vec![Some(TilePlacement::default()); 64]; 64],
                map: None,
            }],
        };
        state.set_area(AreaPosition::Main, area)?;
    }
    Ok(())
}

pub fn ensure_palettes_non_empty(state: &mut EditorState) {
    if state.palettes.is_empty() {
        let pal = Palette {
            modified: true,
            name: "Default".to_string(),
            tiles: vec![
                Tile {
                    id: None,
                    priority: false,
                    collision: 0,
                    h_flippable: true,
                    v_flippable: true,
                    pixels: [[0; 8]; 8]
                };
                16
            ],
            ..Palette::default()
        };
        state.palettes.push(pal);
    }
}

pub fn get_initial_state() -> Result<EditorState> {
    let mut state = EditorState {
        global_config_path: get_global_config_path()?,
        global_config: GlobalConfig::default(),
        palettes: vec![],
        dynamic_tiles: DynamicTiles::default(),
        edge_variants: vec![],
        edge_variant_aliases: BTreeMap::new(),
        slot_aliases: BTreeMap::new(),
        areas: HashMap::new(),
        main_area_id: AreaId {
            area: "Example".to_string(),
            theme: "Base".to_string(),
        },
        side_area_id: AreaId {
            area: "Example".to_string(),
            theme: "Base".to_string(),
        },
        area_names: vec![],
        theme_names: vec![],
        undo_stack: vec![],
        redo_stack: vec![],
        tool: Tool::default(),
        shift_brush: false,
        side_panel_view: SidePanelView::default(),
        dynamic_tiles_open: false,
        dynamic_tile_type: DynamicTileType::CutGrass,
        dynamic_tile_frames: vec![],
        focus: Focus::None,
        map_usage: None,
        palette_idx: 0,
        color_idx: None,
        selected_color: [0, 0, 0],
        identify_color: false,
        tile_idx: None,
        identify_tile: false,
        selection_source: SelectionSource::Area(AreaPosition::Main),
        start_coords: None,
        end_coords: None,
        hover_coords: None,
        hover_source: None,
        selected_tile_block: TileBlock::default(),
        selected_gfx: vec![],
        show_grid_16: false,
        snap_grid_16: false,
        main_layer_idx: 0,
        side_layer_idx: 0,
        visible_layers: vec![],
        layer_drawer_open: false,
        edge_preview_open: false,
        object_view: ObjectView::None,
        selected_entrance: None,
        selected_secret: None,
        selected_sprite: None,
        sprites_after_agahnim: false,
        preview_conditions: false,
        preview_edges: vec![],
        preview_visible_layers: vec![],
        pixel_coords: None,
        pixel_target: None,
        watcher: None,
        watch_enabled: false,
        watch_paths: vec![],
        files_modified_notification: Arc::new(Mutex::new(false)),
        dialogue: None,
        palettes_id_idx_map: HashMap::new(),
    };
    if let Err(err) = persist::load_global_config(&mut state) {
        info!("Unable to load global config, using default: {}", err);
    }
    if let Err(err) = persist::load_project(&mut state) {
        info!("Unable to load project: {}", err);
        state.global_config.project_dir = None;
    }
    ensure_themes_non_empty(&mut state);
    ensure_areas_non_empty(&mut state)?;
    ensure_palettes_non_empty(&mut state);
    state.reset_layer_state(AreaPosition::Main);
    state.reset_layer_state(AreaPosition::Side);
    Ok(state)
}
