use anyhow::{Context, Result};
use catalog_builder::config::BuildConfig;
use generator::{
    generate,
    metadata::create_metadata,
    spoiler::{SpoilerGrouping, replay_spoiler},
};
use logic_catalog::LogicCatalog;
use preset_catalog::PresetCatalog;
use rand::{SeedableRng, rngs::StdRng};
use retiling_catalog::RetilingCatalog;
use seed_data::{ResolvedGenerationSettings, SeedData, SettingsMode};
use serde::Deserialize;
use serde_json::{json, value::RawValue};
use std::{fs, fs::File, path::Path};

const RNG_SEED: u64 = 1;

struct Inputs {
    logic: LogicCatalog,
    presets: PresetCatalog,
    retiling: RetilingCatalog,
    map_pool: Vec<u8>,
}

#[derive(Deserialize)]
struct Fixture {
    seed_data: Box<RawValue>,
}

#[test]
fn generate_and_replay_builtin_presets() -> Result<()> {
    let inputs = read_inputs()?;
    for preset in &inputs.presets.root {
        let case = format!("preset {} with RNG seed {RNG_SEED}", preset.id);
        let settings = inputs
            .presets
            .process_generation_settings(&json!({"preset": preset.id}), SettingsMode::Strict, "")
            .with_context(|| format!("processing {case}"))?
            .finish_processing()
            .with_context(|| format!("resolving {case}"))?;
        generate_and_replay(&inputs, settings, &case)?;
    }
    Ok(())
}

/// Cover the settings that most affect logic and the progression analysis. Run this in a build with
/// overflow checks, which release builds lack.
#[test]
#[ignore = "slow; run before a release"]
fn generate_and_replay_skill_and_progression_presets() -> Result<()> {
    let inputs = read_inputs()?;
    for skill in &inputs.presets.skill {
        for progression in &inputs.presets.item_progression {
            let case = format!(
                "skill {} and item progression {} with RNG seed {RNG_SEED}",
                skill.id, progression.id
            );
            println!("generating {case}");
            let document = json!({
                "skill": {"preset": skill.id},
                "item_progression": {"preset": progression.id},
            });
            let settings = inputs
                .presets
                .process_generation_settings(&document, SettingsMode::Strict, "")
                .with_context(|| format!("processing {case}"))?
                .finish_processing()
                .with_context(|| format!("resolving {case}"))?;
            generate_and_replay(&inputs, settings, &case)?;
        }
    }
    Ok(())
}

/// Generate new seeds with the migrated settings of old ones, as reusing a seed's settings does.
#[test]
#[ignore = "slow; run before a release"]
fn generate_and_replay_seed_corpus() -> Result<()> {
    let inputs = read_inputs()?;
    let mut paths = Vec::new();
    for entry in fs::read_dir("../../data/seed_corpus")? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            paths.push(path);
        }
    }
    assert!(!paths.is_empty(), "empty seed corpus");
    paths.sort();
    for path in paths {
        let case = format!("settings of {} with RNG seed {RNG_SEED}", path.display());
        let fixture: Fixture = serde_json::from_slice(&fs::read(&path)?)?;
        let seed = SeedData::read(fixture.seed_data.get().as_bytes())
            .with_context(|| format!("reading {}", path.display()))?;
        let settings = ResolvedGenerationSettings {
            values: seed.settings,
            document: seed.settings_document,
        };
        generate_and_replay(&inputs, settings, &case)?;
    }
    Ok(())
}

fn read_inputs() -> Result<Inputs> {
    let root = Path::new("../..");
    let mut config = BuildConfig::read_config(root)?;
    config.resolve_paths(root);
    let open_catalog = |name: &str| {
        let path = config.output_directory.join(name);
        File::open(&path).with_context(|| format!("opening {}", path.display()))
    };
    Ok(Inputs {
        logic: logic_catalog::decode_catalog(open_catalog("logic_catalog.bin")?)?,
        presets: preset_catalog::decode_catalog(open_catalog("preset_catalog.bin")?)?,
        retiling: retiling_catalog::decode_catalog(open_catalog("retiling_catalog.bin")?)?,
        map_pool: fs::read(&config.map_pool).with_context(|| {
            format!(
                "reading {} (run scripts/download_data.sh for the default pool)",
                config.map_pool.display()
            )
        })?,
    })
}

fn generate_and_replay(
    inputs: &Inputs,
    settings: ResolvedGenerationSettings,
    case: &str,
) -> Result<()> {
    let seed = generate(
        settings,
        &inputs.logic,
        &inputs.retiling.palette_profiles,
        "desert",
        Some(&inputs.map_pool),
        create_metadata("", RNG_SEED, "", "")?,
        None,
        &mut StdRng::seed_from_u64(RNG_SEED),
    )
    .with_context(|| format!("generating {case}"))?;
    let replay = replay_spoiler(
        &inputs.logic,
        &seed,
        &seed.settings,
        Vec::new(),
        SpoilerGrouping::CollapsedSpheres,
    )
    .with_context(|| format!("replaying {case}"))?;
    // Dropping items can make locations unreachable.
    if seed.settings.item_progression.drop_unneeded_items {
        return Ok(());
    }
    let mut unreachable = Vec::new();
    for index in replay.unreachable {
        unreachable.push(&inputs.logic.item_locations[index.0 as usize].name);
    }
    assert!(
        unreachable.is_empty(),
        "{case}: unreachable locations {unreachable:?}"
    );
    Ok(())
}
