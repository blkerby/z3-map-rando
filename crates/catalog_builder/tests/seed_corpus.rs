use anyhow::{Context, Result, bail};
use catalog_builder::config::BuildConfig;
use generator::spoiler::{SpoilerGrouping, replay_spoiler};
use link_sprite::LinkSprite;
use rand::{Rng, SeedableRng, rngs::StdRng, seq::SliceRandom};
use seed_data::{
    ButtonBindings, CustomizationSettings, FaceButton, GridActivation, HeartBeep,
    ItemSelectionSettings, MenuSpeedSettings, MessageBoxSettings, Quickswap, SeedData,
};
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

    let mut paths = Vec::new();
    for entry in fs::read_dir(root.join("data/seed_corpus"))? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            paths.push(path);
        }
    }
    assert!(!paths.is_empty(), "empty seed corpus");
    paths.sort();
    let mut rng = StdRng::seed_from_u64(0);
    for path in paths {
        check_fixture(&path, &logic, &presets, &retiling, &patches, rom, &mut rng)
            .with_context(|| format!("checking {}", path.display()))?;
    }
    Ok(())
}

fn check_fixture(
    path: &Path,
    logic: &logic_catalog::LogicCatalog,
    presets: &preset_catalog::PresetCatalog,
    retiling: &retiling_catalog::RetilingCatalog,
    patches: &patch_catalog::PatchCatalog,
    rom: Option<&[u8]>,
    rng: &mut StdRng,
) -> Result<()> {
    let fixture: Fixture = serde_json::from_slice(&fs::read(path)?)?;
    let seed = SeedData::read(fixture.seed_data.get().as_bytes())?;
    presets.validate_generation_settings(&mut serde_json::to_value(&seed.settings)?)?;
    let replay = replay_spoiler(
        logic,
        &seed,
        &seed.settings,
        Vec::new(),
        SpoilerGrouping::CollapsedSpheres,
    )
    .context("replaying spoiler")?;
    let filtered = patcher::filter_retiling_catalog(&seed, retiling, patches)
        .context("preparing seed-specific retiling catalog")?;
    if let Some(rom) = rom {
        for sample in 1..=8 {
            let navigate_empty_slots = rng.random();
            let mut buttons = [FaceButton::A, FaceButton::B, FaceButton::X, FaceButton::Y];
            buttons.shuffle(rng);
            // Exercise editor launches in an ordinary overworld area and the Sacred Grove.
            let start_location = match sample {
                1 => Some(patcher::StartLocation {
                    area: 0x28,
                    x: 128,
                    y: 128,
                }),
                2 => Some(patcher::StartLocation {
                    area: 0x80,
                    x: 128,
                    y: 128,
                }),
                _ => None,
            };
            let settings = patcher::PatchSettings {
                customization: CustomizationSettings {
                    link_sprite: "default".to_owned(),
                    heart_color: format!("{:06x}", rng.random_range(0..=0xffffff_u32)),
                    heart_beep: [
                        HeartBeep::Normal,
                        HeartBeep::Half,
                        HeartBeep::Quarter,
                        HeartBeep::Off,
                    ][rng.random_range(0..4)],
                    reduced_flashing: rng.random(),
                    reduced_rain_noise: rng.random(),
                    music: rng.random(),
                    shared_exploration: rng.random(),
                    menu_speed: MenuSpeedSettings {
                        instant_pause_menu: rng.random(),
                        instant_bottle_submenu: rng.random(),
                        fast_map_screen: rng.random(),
                        fast_text: rng.random(),
                    },
                    item_selection: ItemSelectionSettings {
                        navigate_empty_slots,
                        straight_horizontal_wrap: navigate_empty_slots && rng.random(),
                        allow_diagonal_movement: rng.random(),
                        cycle_through_bottles: rng.random(),
                        quickswap: [Quickswap::Off, Quickswap::Classic, Quickswap::Grid]
                            [rng.random_range(0..3)],
                    },
                    message_boxes: MessageBoxSettings {
                        key_pickup_message: rng.random(),
                        other_item_messages: rng.random(),
                        crystal_cutscenes: rng.random(),
                        fast_cutscenes: rng.random(),
                    },
                    button_bindings: ButtonBindings {
                        grid_quickswap_activate: [
                            GridActivation::L,
                            GridActivation::R,
                            GridActivation::LOrR,
                        ][rng.random_range(0..3)],
                        grid_quickswap_up: buttons[0],
                        grid_quickswap_down: buttons[1],
                        grid_quickswap_left: buttons[2],
                        grid_quickswap_right: buttons[3],
                    },
                },
                link_sprite: if rng.random() {
                    Some(LinkSprite {
                        name: String::new(),
                        author: String::new(),
                        graphics: vec![0; link_sprite::GRAPHICS_SIZE],
                        mail_palettes: vec![0; link_sprite::MAIL_PALETTES_SIZE],
                        glove_colors: vec![0; link_sprite::GLOVE_COLORS_SIZE],
                    })
                } else {
                    None
                },
                start_location,
                quick_boot: start_location.is_some(),
            };
            patcher::patch_rom(rom, &seed, &filtered, patches, &settings)
                .with_context(|| format!("patching ROM for sample {sample} with {settings:?}"))?;
        }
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
