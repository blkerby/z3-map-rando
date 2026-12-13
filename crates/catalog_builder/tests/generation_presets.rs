use anyhow::{Context, Result};
use catalog_builder::config::BuildConfig;
use generator::{
    generate,
    metadata::create_metadata,
    spoiler::{SpoilerGrouping, replay_spoiler},
};
use rand::{SeedableRng, rngs::StdRng};
use seed_data::SettingsMode;
use serde_json::json;
use std::{fs, fs::File, path::Path};

#[test]
fn generate_and_replay_builtin_presets() -> Result<()> {
    const RNG_SEED: u64 = 1;
    let root = Path::new("../..");
    let mut config = BuildConfig::read_config(root)?;
    config.resolve_paths(root);
    let open_catalog = |name: &str| {
        let path = config.output_directory.join(name);
        File::open(&path).with_context(|| format!("opening {}", path.display()))
    };
    let logic = logic_catalog::decode_catalog(open_catalog("logic_catalog.bin")?)?;
    let presets = preset_catalog::decode_catalog(open_catalog("preset_catalog.bin")?)?;
    let retiling = retiling_catalog::decode_catalog(open_catalog("retiling_catalog.bin")?)?;
    let pool = fs::read(&config.map_pool).with_context(|| {
        format!(
            "reading {} (run scripts/download_data.sh for the default pool)",
            config.map_pool.display()
        )
    })?;

    for preset in &presets.root {
        let case = format!("preset {} with RNG seed {RNG_SEED}", preset.id);
        let settings = presets
            .process_generation_settings(&json!({"preset": preset.id}), SettingsMode::Strict, "")
            .with_context(|| format!("processing {case}"))?
            .finish_processing()
            .with_context(|| format!("resolving {case}"))?;
        let seed = generate(
            settings,
            &logic,
            &retiling.palette_profiles,
            "desert",
            Some(&pool),
            create_metadata("", RNG_SEED, "", "")?,
            None,
            &mut StdRng::seed_from_u64(RNG_SEED),
        )
        .with_context(|| format!("generating {case}"))?;
        let replay = replay_spoiler(
            &logic,
            &seed,
            &seed.settings,
            SpoilerGrouping::CollapsedSpheres,
        )
        .with_context(|| format!("replaying {case}"))?;
        let mut unreachable = Vec::new();
        for index in replay.unreachable {
            unreachable.push(&logic.item_locations[index.0 as usize].name);
        }
        assert!(
            unreachable.is_empty(),
            "{case}: unreachable locations {unreachable:?}"
        );
    }
    Ok(())
}
