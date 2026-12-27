use anyhow::{Context, Result};
use serde::Deserialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
pub struct BuildConfig {
    pub logic_source: PathBuf,
    pub retiling_source: PathBuf,
    pub link_sprite_source: PathBuf,
    pub asm: PathBuf,
    pub asar_source: PathBuf,
    pub asar_executable: Option<PathBuf>,
    pub output_directory: PathBuf,
    pub tile_fingerprints: PathBuf,
    pub map_pool: PathBuf,
    /// Directory of built-in preset files.
    pub presets: PathBuf,
    /// Difficulty classifications that skill presets are derived from.
    pub tech_data: PathBuf,
    pub notable_data: PathBuf,
    /// Items that settings can put in the item pool.
    pub items: PathBuf,
    pub paired_keys: PathBuf,
    /// Dungeons and item locations of the dungeon progress screen, in display order.
    pub dungeon_progress: PathBuf,
    /// Positions of the dungeon progress screen's item locations on the dungeon maps.
    pub dungeon_maps: PathBuf,
    /// Areas and item locations of the overworld progress screen.
    pub overworld_progress: PathBuf,
    pub compression_level: i32,
}

impl BuildConfig {
    pub fn read_config(root: &Path) -> Result<Self> {
        let path = root.join("catalog-build.toml");
        if !path.exists() {
            fs::copy(root.join("catalog-build.default.toml"), &path)?;
        }
        let text = fs::read_to_string(&path)?;
        let config =
            toml::from_str(&text).with_context(|| format!("failed to parse {}", path.display()))?;
        Ok(config)
    }

    /// Resolve configuration paths from the repository root.
    pub fn resolve_paths(&mut self, root: &Path) {
        for path in [
            &mut self.logic_source,
            &mut self.retiling_source,
            &mut self.link_sprite_source,
            &mut self.asm,
            &mut self.asar_source,
            &mut self.output_directory,
            &mut self.tile_fingerprints,
            &mut self.map_pool,
            &mut self.presets,
            &mut self.tech_data,
            &mut self.notable_data,
            &mut self.items,
            &mut self.paired_keys,
            &mut self.dungeon_progress,
            &mut self.dungeon_maps,
            &mut self.overworld_progress,
        ] {
            *path = root.join(&*path);
        }
        if let Some(path) = &mut self.asar_executable {
            *path = root.join(&*path);
        }
    }
}
