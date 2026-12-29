//! Launch the game in an emulator at a position in the main area, as the editor previews it.

use std::{fs, path::Path, process::Command};

use anyhow::{Context, Result, bail};
use retiling_catalog::RetilingCatalog;

use crate::state::{AreaPosition, EditorState, TileCoord};

const PATCH_CATALOG: &[u8] = include_bytes!(env!("Z3_PATCH_CATALOG"));
const PRESET_CATALOG: &[u8] = include_bytes!(env!("Z3_PRESET_CATALOG"));
const TILE_FINGERPRINTS: &[u8] = include_bytes!(env!("Z3_TILE_FINGERPRINTS"));

pub fn compile_project(project_dir: &Path) -> Result<RetilingCatalog> {
    let fingerprints = serde_json::from_slice(TILE_FINGERPRINTS)?;
    retiling_compiler::compile_project(project_dir, fingerprints)
}

/// Patch the vanilla ROM with the project on disk, starting a new game with Link at the given
/// tile of the main area, and start the emulator with the result. The area uses its theme and
/// the condition preview's edge variants. Unless conditions are previewed, the area shows the
/// layers checked in the layer drawer, plus those that cutscenes and event overlays draw.
pub fn launch_emulator(state: &EditorState, x: TileCoord, y: TileCoord) -> Result<()> {
    let area = state.area(AreaPosition::Main);
    let Some(area_id) = area.vanilla_map_id else {
        bail!("Missing vanilla map ID.");
    };
    let rom_path = state
        .global_config
        .rom_path
        .as_ref()
        .context("Select a vanilla ROM in Settings.")?;
    let emulator_path = state
        .global_config
        .emulator_path
        .as_ref()
        .context("Select an emulator in Settings.")?;
    let project_dir = state.global_config.project_dir.as_ref().unwrap();

    let mut retiling = compile_project(project_dir)?;
    if !state.preview_conditions {
        let theme = retiling
            .areas
            .get_mut(&area.name)
            .unwrap()
            .themes
            .get_mut(&state.main_area_id.theme.to_lowercase())
            .unwrap();
        let mut event_layers = Vec::new();
        for cutscene in &theme.cutscenes {
            for action in &cutscene.actions {
                if let retiling_catalog::CutsceneAction::Draw { layer } = action {
                    event_layers.push(layer.clone());
                }
            }
        }
        for (layer, &visible) in theme.layers.iter_mut().zip(&state.visible_layers) {
            let shown = visible
                || event_layers.contains(&layer.name)
                || patcher::retiling::is_overworld_overlay(usize::from(area_id), layer);
            let condition = if shown { "true" } else { "false" };
            layer.condition = Some(condition.to_string());
        }
    }
    let patches = patch_catalog::decode_catalog(PATCH_CATALOG)?;
    let mut presets = preset_catalog::decode_catalog(PRESET_CATALOG)?;
    let seed = crate::preview_seed::build_preview_seed(
        &patches,
        &presets,
        area_id,
        &state.main_area_id.theme,
        &state.preview_edges,
    )?;
    let settings = patcher::PatchSettings {
        customization: presets.customization.swap_remove(0).settings,
        link_sprite: None,
        start_location: Some(patcher::StartLocation {
            area: area_id,
            x: x * 8,
            y: y * 8,
        }),
        quick_boot: true,
    };
    let rom = fs::read(rom_path).with_context(|| format!("reading {}", rom_path.display()))?;
    let output = patcher::patch_rom(&rom, &seed, &retiling, &patches, &settings)?;

    let project_dirs = directories::ProjectDirs::from("", "", "Z3OverworldEditor")
        .context("Unable to open cache directory.")?;
    let cache_dir = project_dirs.cache_dir();
    fs::create_dir_all(cache_dir)?;
    let output_path = cache_dir.join("preview.sfc");
    fs::write(&output_path, output)?;
    Command::new(emulator_path)
        .arg(&output_path)
        .spawn()
        .with_context(|| format!("starting {}", emulator_path.display()))?;
    Ok(())
}
