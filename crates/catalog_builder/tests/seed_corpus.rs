use anyhow::{Context, Result, bail};
use catalog_builder::config::BuildConfig;
use generator::spoiler::replay_spoiler;
use seed_data::SeedData;
use serde::Deserialize;
use serde_json::value::RawValue;
use std::{fs, fs::File, path::Path};

#[derive(Deserialize)]
struct Fixture {
    seed_data: Box<RawValue>,
    check_reachable: bool,
}

#[test]
fn check_seed_corpus() -> Result<()> {
    run_seed_corpus(None)
}

#[test]
#[ignore = "requires Z3_VANILLA_ROM"]
fn patch_seed_corpus() -> Result<()> {
    let path = std::env::var_os("Z3_VANILLA_ROM")
        .context("set Z3_VANILLA_ROM to the absolute path of the unheadered Japanese 1.0 ROM")?;
    let path = Path::new(&path);
    let rom = fs::read(path).with_context(|| format!("reading ROM {}", path.display()))?;
    run_seed_corpus(Some(&rom))
}

fn run_seed_corpus(rom: Option<&[u8]>) -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut config = BuildConfig::read_config(&root)?;
    config.resolve_paths(&root);
    let open_catalog = |name: &str| {
        let path = config.output_directory.join(name);
        File::open(&path)
            .with_context(|| format!("run catalog_builder to build {}", path.display()))
    };
    let logic = logic_catalog::decode_catalog(open_catalog("logic_catalog.bin")?)?;
    let presets = preset_catalog::decode_catalog(open_catalog("preset_catalog.bin")?)?;
    let retiling = retiling_catalog::decode_catalog(open_catalog("retiling_catalog.bin")?)?;
    let patches = patch_catalog::decode_catalog(open_catalog("patch_catalog.bin")?)?;

    let mut count = 0;
    for entry in fs::read_dir(root.join("data/seed_corpus"))? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            check_fixture(&path, &logic, &presets, &retiling, &patches, rom)
                .with_context(|| format!("checking {}", path.display()))?;
            count += 1;
        }
    }
    assert!(count > 0, "empty seed corpus");
    Ok(())
}

fn check_fixture(
    path: &Path,
    logic: &logic_catalog::LogicCatalog,
    presets: &preset_catalog::PresetCatalog,
    retiling: &retiling_catalog::RetilingCatalog,
    patches: &patch_catalog::PatchCatalog,
    rom: Option<&[u8]>,
) -> Result<()> {
    let fixture: Fixture = serde_json::from_slice(&fs::read(path)?)?;
    let seed = SeedData::read(fixture.seed_data.get().as_bytes())?;
    presets.validate_settings(&mut serde_json::to_value(&seed.settings)?)?;
    let replay = replay_spoiler(logic, &seed, &seed.settings, true).context("replaying spoiler")?;
    let filtered = patcher::filter_retiling_catalog(&seed, retiling, patches)
        .context("preparing seed-specific retiling catalog")?;
    if let Some(rom) = rom {
        let settings = patcher::PatchSettings {
            customization: presets.customization[0].settings.clone(),
            transition_asset_phase: Default::default(),
        };
        patcher::patch_rom(rom, &seed, &filtered, patches, &settings).context("patching ROM")?;
    }
    if fixture.check_reachable && !replay.unreachable.is_empty() {
        let mut locations = Vec::new();
        for index in replay.unreachable {
            let location = &logic.item_locations[index.0 as usize];
            locations.push(format!("{} ({:?})", location.name, location.id));
        }
        bail!("unreachable locations:\n{}", locations.join("\n"));
    }
    Ok(())
}
