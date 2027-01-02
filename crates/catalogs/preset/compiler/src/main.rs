//! Prepare the built-in presets for the server and the frontend. Bazel runs this with paths relative to the action's directory.

use anyhow::{Context, Result, anyhow, bail};
use common_types::SourceRoomId;
use preset_catalog::{
    EndgamePreset, FortuneTellerPreset, ItemPoolPreset, ItemProgressionPreset, PresetCatalog,
    RootPreset, SkillPreset, StartingStatePreset,
};
use seed_data::{CustomizationPreset, ScopePreset, SettingsErrors, SettingsMode, SkillSettings};
use serde::{Deserialize, Serialize};
use serde_json::json;
use source_data::{
    link_sprites,
    z3_json_data::{self, collect_source_files, read_source},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    fs::File,
    io::BufWriter,
    path::{Path, PathBuf},
};

/// Difficulties ranked easiest to hardest. Others (e.g. "Ignored") never take part in skill presets.
const DIFFICULTIES: [&str; 5] = ["Basic", "Medium", "Hard", "Very Hard", "Expert"];

#[derive(Deserialize)]
struct TechRecord {
    tech_id: u32,
    name: String,
    /// Present on proficiencies, which have one record per level, lowest first.
    level: Option<u32>,
    difficulty: String,
}

#[derive(Deserialize)]
struct NotableRecord {
    room_id: SourceRoomId,
    room_name: String,
    notable_id: u32,
    name: String,
    difficulty: String,
}

/// The built-in preset IDs of each scope, from `manifest.json` in the presets directory, in
/// display order with the default first.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PresetManifest {
    generation: GenerationPresetIds,
    customization: CustomizationPresetIds,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GenerationPresetIds {
    root: Vec<String>,
    item_pool: Vec<String>,
    starting_state: Vec<String>,
    fortune_teller: Vec<String>,
    dungeon_items: Vec<String>,
    endgame: Vec<String>,
    item_progression: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CustomizationPresetIds {
    root: Vec<String>,
    menu_speed: Vec<String>,
    item_selection: Vec<String>,
    message_boxes: Vec<String>,
}

/// A built-in preset file: its scope-local ID, display label, and settings.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PresetFile {
    id: String,
    label: String,
    settings: serde_json::Value,
}

/// The inputs of the presets.
struct PresetInputs {
    logic_source: PathBuf,
    link_sprite_source: PathBuf,
    presets: PathBuf,
    tech_data: PathBuf,
    notable_data: PathBuf,
    items: PathBuf,
    logic_catalog: PathBuf,
}

/// Everything the frontend needs about generation and customization settings, written as
/// `settings_data.json`.
#[derive(Serialize)]
struct SettingsData {
    difficulties: [&'static str; 5],
    proficiencies: Vec<ProficiencyData>,
    techs: Vec<TechData>,
    notables: Vec<NotableData>,
    /// The item records, unchanged.
    items: serde_json::Value,
    /// The prepared presets of both contexts.
    presets: PresetCatalog,
}

#[derive(Serialize)]
struct ProficiencyData {
    id: u32,
    name: String,
    levels: Vec<LevelData>,
}

#[derive(Serialize)]
struct LevelData {
    level: u32,
    difficulty: String,
    /// The upstream note of the tier with this value; absent for level 0 (no proficiency).
    note: Option<String>,
}

#[derive(Serialize)]
struct TechData {
    id: u32,
    name: String,
    difficulty: String,
    note: String,
}

#[derive(Serialize)]
struct NotableData {
    room: SourceRoomId,
    room_name: String,
    id: u32,
    name: String,
    difficulty: String,
    note: String,
    detail_note: Option<String>,
}

/// Prepare the built-in presets, writing the preset catalog and `settings_data.json`.
///
/// Skill presets are derived from the difficulty classifications: the preset for a difficulty (ID
/// `hard` for "Hard") enables every technique and notable ranked at or below it, and sets each
/// proficiency to its highest level ranked at or below it (its lowest level if none is). Unranked
/// members are disabled. Root presets come from `<context>/root/*.json` under the preset directory,
/// the default first; generation root presets are resolved into complete settings by applying the
/// skill, item pool, and starting state presets they select.
///
/// Each technique, proficiency level, and notable is described by its upstream note in
/// z3-json-data, matched by ID. A note's lines are joined into one paragraph.
fn build_catalog(
    inputs: &PresetInputs,
    output: &Path,
    settings_data_output: &Path,
    compression_level: i32,
) -> Result<()> {
    let techs: Vec<TechRecord> = serde_json::from_slice(&fs::read(&inputs.tech_data)?)
        .with_context(|| format!("reading {}", inputs.tech_data.display()))?;
    let notables: Vec<NotableRecord> = serde_json::from_slice(&fs::read(&inputs.notable_data)?)
        .with_context(|| format!("reading {}", inputs.notable_data.display()))?;
    let items: serde_json::Value = serde_json::from_slice(&fs::read(&inputs.items)?)
        .with_context(|| format!("reading {}", inputs.items.display()))?;
    let manifest_path = inputs.presets.join("manifest.json");
    let manifest: PresetManifest = serde_json::from_slice(&fs::read(&manifest_path)?)
        .with_context(|| format!("reading {}", manifest_path.display()))?;

    let source_techs: z3_json_data::Techs = read_source(&inputs.logic_source.join("tech.json"))?;
    let mut tech_sources = BTreeMap::new();
    let mut pending = Vec::new();
    for category in source_techs.tech_categories {
        pending.extend(category.techs);
    }
    while let Some(mut tech) = pending.pop() {
        pending.append(&mut tech.extension_techs);
        tech_sources.insert(tech.id, tech);
    }
    let mut room_paths = Vec::new();
    collect_source_files(&inputs.logic_source.join("rooms"), &mut room_paths)?;
    let mut notable_sources = BTreeMap::new();
    for path in room_paths {
        let room: z3_json_data::Room = read_source(&path)?;
        for notable in room.notables {
            notable_sources.insert((room.id, notable.id), (room.name.clone(), notable));
        }
    }

    let mut catalog = PresetCatalog {
        root: Vec::new(),
        skill: Vec::new(),
        item_pool: Vec::new(),
        starting_state: Vec::new(),
        fortune_teller: Vec::new(),
        dungeon_items: read_scope_presets(
            &inputs.presets.join("generation/dungeon_items"),
            &manifest.generation.dungeon_items,
        )?,
        endgame: Vec::new(),
        item_progression: Vec::new(),
        customization: Vec::new(),
        menu_speed: read_scope_presets(
            &inputs.presets.join("customization/menu_speed"),
            &manifest.customization.menu_speed,
        )?,
        item_selection: read_scope_presets(
            &inputs.presets.join("customization/item_selection"),
            &manifest.customization.item_selection,
        )?,
        message_boxes: read_scope_presets(
            &inputs.presets.join("customization/message_boxes"),
            &manifest.customization.message_boxes,
        )?,
        proficiency_levels: BTreeMap::new(),
        item_minimums: BTreeMap::new(),
        ordinary_item_count: logic_catalog::decode_catalog(File::open(&inputs.logic_catalog)?)?
            .count_ordinary_item_locations(),
        link_sprites: link_sprites::read_records(&inputs.link_sprite_source)?
            .into_keys()
            .collect(),
    };
    for item in items.as_array().unwrap() {
        if matches!(item["category"].as_str(), Some("dungeon" | "prize")) {
            continue;
        }
        catalog.item_minimums.insert(
            serde_json::from_value(item["name"].clone())?,
            serde_json::from_value(item["min"].clone())?,
        );
    }
    for tech in &techs {
        if let Some(level) = tech.level {
            if !DIFFICULTIES.contains(&tech.difficulty.as_str()) {
                continue;
            }
            catalog
                .proficiency_levels
                .entry(tech.tech_id)
                .or_default()
                .push(level);
        }
    }
    for (max_rank, label) in DIFFICULTIES.iter().enumerate() {
        let reached = |difficulty: &str| matches!(DIFFICULTIES.iter().position(|d| *d == difficulty), Some(rank) if rank <= max_rank);
        let mut settings = SkillSettings {
            proficiencies: BTreeMap::new(),
            tech: BTreeMap::new(),
            notables: BTreeMap::new(),
        };
        for tech in &techs {
            match tech.level {
                Some(level) => {
                    if !DIFFICULTIES.contains(&tech.difficulty.as_str()) {
                        continue;
                    }
                    let current = settings.proficiencies.entry(tech.tech_id).or_insert(level);
                    if reached(&tech.difficulty) {
                        *current = level;
                    }
                }
                None => {
                    settings
                        .tech
                        .insert(tech.tech_id, reached(&tech.difficulty));
                }
            }
        }
        for notable in &notables {
            settings
                .notables
                .entry(notable.room_id)
                .or_default()
                .insert(notable.notable_id, reached(&notable.difficulty));
        }
        catalog.skill.push(SkillPreset {
            id: label.to_lowercase().replace(' ', "_"),
            label: label.to_string(),
            settings,
        });
    }

    for file in read_presets(
        &inputs.presets.join("generation/item_pool"),
        &manifest.generation.item_pool,
    )? {
        catalog.item_pool.push(ItemPoolPreset {
            settings: serde_json::from_value(file.settings)
                .with_context(|| format!("reading item pool preset {}", file.id))?,
            id: file.id,
            label: file.label,
        });
    }

    for file in read_presets(
        &inputs.presets.join("generation/starting_state"),
        &manifest.generation.starting_state,
    )? {
        catalog.starting_state.push(StartingStatePreset {
            settings: serde_json::from_value(file.settings)
                .with_context(|| format!("reading starting state preset {}", file.id))?,
            id: file.id,
            label: file.label,
        });
    }

    for file in read_presets(
        &inputs.presets.join("generation/fortune_teller"),
        &manifest.generation.fortune_teller,
    )? {
        catalog.fortune_teller.push(FortuneTellerPreset {
            settings: serde_json::from_value(file.settings)
                .with_context(|| format!("reading fortune teller preset {}", file.id))?,
            id: file.id,
            label: file.label,
        });
    }

    for file in read_presets(
        &inputs.presets.join("generation/endgame"),
        &manifest.generation.endgame,
    )? {
        catalog.endgame.push(EndgamePreset {
            settings: serde_json::from_value(file.settings)
                .with_context(|| format!("reading endgame preset {}", file.id))?,
            id: file.id,
            label: file.label,
        });
    }

    for file in read_presets(
        &inputs.presets.join("generation/item_progression"),
        &manifest.generation.item_progression,
    )? {
        catalog.item_progression.push(ItemProgressionPreset {
            settings: serde_json::from_value(file.settings)
                .with_context(|| format!("reading item progression preset {}", file.id))?,
            id: file.id,
            label: file.label,
        });
    }

    for file in read_presets(
        &inputs.presets.join("generation/root"),
        &manifest.generation.root,
    )? {
        let mut settings = file.settings;
        let skill_preset = settings["skill"]["preset"]
            .as_str()
            .with_context(|| format!("preset {} selects no skill preset", file.id))?
            .to_owned();
        let skill = catalog
            .skill
            .iter()
            .find(|p| p.id == skill_preset)
            .ok_or_else(|| anyhow!("unknown skill preset {skill_preset} in preset {}", file.id))?;
        let mut skill_values = serde_json::to_value(&skill.settings)?;
        settings["skill"].as_object_mut().unwrap().remove("preset");
        merge_settings(&mut skill_values, &settings["skill"]);
        settings["skill"] = skill_values;
        let item_pool_preset = settings["item_pool"]["preset"]
            .as_str()
            .with_context(|| format!("preset {} selects no item pool preset", file.id))?
            .to_owned();
        let item_pool = catalog
            .item_pool
            .iter()
            .find(|p| p.id == item_pool_preset)
            .ok_or_else(|| {
                anyhow!(
                    "unknown item pool preset {item_pool_preset} in preset {}",
                    file.id
                )
            })?;
        let mut item_pool_values = serde_json::to_value(&item_pool.settings)?;
        settings["item_pool"]
            .as_object_mut()
            .unwrap()
            .remove("preset");
        merge_settings(&mut item_pool_values, &settings["item_pool"]);
        settings["item_pool"] = item_pool_values;
        let starting_state_preset = settings["starting_state"]["preset"]
            .as_str()
            .with_context(|| format!("preset {} selects no starting state preset", file.id))?
            .to_owned();
        let starting_state = catalog
            .starting_state
            .iter()
            .find(|p| p.id == starting_state_preset)
            .ok_or_else(|| {
                anyhow!(
                    "unknown starting state preset {starting_state_preset} in preset {}",
                    file.id
                )
            })?;
        let mut starting_state_values = serde_json::to_value(&starting_state.settings)?;
        settings["starting_state"]
            .as_object_mut()
            .unwrap()
            .remove("preset");
        merge_settings(&mut starting_state_values, &settings["starting_state"]);
        settings["starting_state"] = starting_state_values;
        let fortune_teller_preset = settings["fortune_teller"]["preset"]
            .as_str()
            .with_context(|| format!("preset {} selects no fortune teller preset", file.id))?
            .to_owned();
        let fortune_teller = catalog
            .fortune_teller
            .iter()
            .find(|p| p.id == fortune_teller_preset)
            .ok_or_else(|| {
                anyhow!(
                    "unknown fortune teller preset {fortune_teller_preset} in preset {}",
                    file.id
                )
            })?;
        let mut fortune_teller_values = serde_json::to_value(&fortune_teller.settings)?;
        settings["fortune_teller"]
            .as_object_mut()
            .unwrap()
            .remove("preset");
        merge_settings(&mut fortune_teller_values, &settings["fortune_teller"]);
        settings["fortune_teller"] = fortune_teller_values;
        let dungeon_items_preset =
            resolve_scope(&mut settings, "dungeon_items", &catalog.dungeon_items)?;
        let endgame_preset = settings["endgame"]["preset"]
            .as_str()
            .with_context(|| format!("preset {} selects no endgame preset", file.id))?
            .to_owned();
        let endgame = catalog
            .endgame
            .iter()
            .find(|p| p.id == endgame_preset)
            .ok_or_else(|| {
                anyhow!(
                    "unknown endgame preset {endgame_preset} in preset {}",
                    file.id
                )
            })?;
        let mut endgame_values = serde_json::to_value(&endgame.settings)?;
        settings["endgame"]
            .as_object_mut()
            .unwrap()
            .remove("preset");
        merge_settings(&mut endgame_values, &settings["endgame"]);
        settings["endgame"] = endgame_values;
        let item_progression_preset = settings["item_progression"]["preset"]
            .as_str()
            .with_context(|| format!("preset {} selects no item progression preset", file.id))?
            .to_owned();
        let item_progression = catalog
            .item_progression
            .iter()
            .find(|p| p.id == item_progression_preset)
            .ok_or_else(|| {
                anyhow!(
                    "unknown item progression preset {item_progression_preset} in preset {}",
                    file.id
                )
            })?;
        let mut item_progression_values = serde_json::to_value(&item_progression.settings)?;
        settings["item_progression"]
            .as_object_mut()
            .unwrap()
            .remove("preset");
        merge_settings(&mut item_progression_values, &settings["item_progression"]);
        settings["item_progression"] = item_progression_values;
        catalog
            .validate_generation_settings(&mut settings)
            .with_context(|| format!("validating preset {}", file.id))?;
        catalog.root.push(RootPreset {
            settings: serde_json::from_value(settings)
                .with_context(|| format!("resolving preset {}", file.id))?,
            id: file.id,
            label: file.label,
            skill_preset,
            item_pool_preset,
            starting_state_preset,
            fortune_teller_preset,
            dungeon_items_preset,
            endgame_preset,
            item_progression_preset,
        });
    }

    for file in read_presets(
        &inputs.presets.join("customization/root"),
        &manifest.customization.root,
    )? {
        let mut settings = file.settings;
        let menu_speed_preset = resolve_scope(&mut settings, "menu_speed", &catalog.menu_speed)?;
        let item_selection_preset =
            resolve_scope(&mut settings, "item_selection", &catalog.item_selection)?;
        let message_boxes_preset =
            resolve_scope(&mut settings, "message_boxes", &catalog.message_boxes)?;
        catalog.customization.push(CustomizationPreset {
            menu_speed_preset,
            item_selection_preset,
            message_boxes_preset,
            settings: serde_json::from_value(settings)
                .with_context(|| format!("reading customization preset {}", file.id))?,
            id: file.id,
            label: file.label,
        });
    }
    // Processing a customization preset without tweaks validates it against the schema. The
    // processed document is discarded, so it needs no real randomizer version.
    for preset in &catalog.customization {
        let document = json!({"preset": preset.id});
        let report = catalog.process_customization_settings(&document, SettingsMode::Strict, "")?;
        if !report.errors.is_empty() {
            bail!(
                "validating customization preset {}: {}",
                preset.id,
                SettingsErrors(report.errors)
            );
        }
    }

    let mut settings_data = SettingsData {
        difficulties: DIFFICULTIES,
        proficiencies: Vec::new(),
        techs: Vec::new(),
        notables: Vec::new(),
        items,
        presets: catalog,
    };
    let mut seen_techs = BTreeSet::new();
    let mut seen_proficiency_levels = BTreeSet::new();
    for tech in techs {
        let source = tech_sources
            .get(&tech.tech_id)
            .with_context(|| format!("tech {} is not in tech.json", tech.name))?;
        let Some(level) = tech.level else {
            if source.note.is_empty() {
                bail!("tech {} has no note", tech.name);
            }
            seen_techs.insert(tech.tech_id);
            settings_data.techs.push(TechData {
                id: tech.tech_id,
                name: tech.name,
                difficulty: tech.difficulty,
                note: source.note.join(" "),
            });
            continue;
        };
        seen_proficiency_levels.insert((tech.tech_id, level));
        let note = if level == 0 {
            None
        } else {
            let tier = source
                .tiers
                .iter()
                .find(|t| t.value == level)
                .with_context(|| format!("tech {} has no tier {level}", tech.name))?;
            Some(tier.note.join(" "))
        };
        let level = LevelData {
            level,
            difficulty: tech.difficulty,
            note,
        };
        match settings_data
            .proficiencies
            .iter_mut()
            .find(|p| p.id == tech.tech_id)
        {
            Some(proficiency) => proficiency.levels.push(level),
            None => settings_data.proficiencies.push(ProficiencyData {
                id: tech.tech_id,
                name: tech.name,
                levels: vec![level],
            }),
        }
    }
    let mut seen_notables = BTreeSet::new();
    for notable in notables {
        let (_, source) = notable_sources
            .get(&(notable.room_id, notable.notable_id))
            .with_context(|| format!("notable {} is not in the room data", notable.name))?;
        seen_notables.insert((notable.room_id, notable.notable_id));
        settings_data.notables.push(NotableData {
            room: notable.room_id,
            room_name: notable.room_name,
            id: notable.notable_id,
            name: notable.name,
            difficulty: notable.difficulty,
            note: source.note.join(" "),
            detail_note: if source.detail_note.is_empty() {
                None
            } else {
                Some(source.detail_note.join(" "))
            },
        });
    }

    let mut missing = Vec::new();
    for source in tech_sources.values() {
        if source.tiers.is_empty() {
            if !seen_techs.contains(&source.id) {
                missing.push(format!(
                    "tech {} (id {}) missing from {}",
                    source.name,
                    source.id,
                    inputs.tech_data.display()
                ));
            }
        } else {
            for tier in &source.tiers {
                if !seen_proficiency_levels.contains(&(source.id, tier.value)) {
                    missing.push(format!(
                        "proficiency {} (id {}, level {}) missing from {}",
                        source.name,
                        source.id,
                        tier.value,
                        inputs.tech_data.display()
                    ));
                }
            }
        }
    }
    for (&(room_id, notable_id), (room_name, source)) in &notable_sources {
        if !seen_notables.contains(&(room_id, notable_id)) {
            missing.push(format!(
                "notable {} (id {}) in {} (room {}) missing from {}",
                source.name,
                notable_id,
                room_name,
                room_id.0,
                inputs.notable_data.display()
            ));
        }
    }
    if !missing.is_empty() {
        bail!("unclassified upstream entries:\n  {}", missing.join("\n  "));
    }

    preset_catalog::encode_catalog(
        &settings_data.presets,
        BufWriter::new(File::create(output)?),
        compression_level,
    )?;
    serde_json::to_writer(
        BufWriter::new(File::create(settings_data_output)?),
        &settings_data,
    )?;
    Ok(())
}

fn merge_settings(values: &mut serde_json::Value, tweaks: &serde_json::Value) {
    if let (Some(values), Some(tweaks)) = (values.as_object_mut(), tweaks.as_object()) {
        for (key, tweak) in tweaks {
            merge_settings(
                values.entry(key.clone()).or_insert(serde_json::Value::Null),
                tweak,
            );
        }
    } else {
        *values = tweaks.clone();
    }
}

fn read_scope_presets<T: serde::de::DeserializeOwned>(
    directory: &Path,
    ids: &[String],
) -> Result<Vec<ScopePreset<T>>> {
    let mut presets = Vec::new();
    for file in read_presets(directory, ids)? {
        presets.push(ScopePreset {
            settings: serde_json::from_value(file.settings).with_context(|| {
                format!("reading preset {} in {}", file.id, directory.display())
            })?,
            id: file.id,
            label: file.label,
        });
    }
    Ok(presets)
}

fn resolve_scope<T: Serialize>(
    settings: &mut serde_json::Value,
    scope: &str,
    presets: &[ScopePreset<T>],
) -> Result<String> {
    let tweaks = settings[scope]
        .as_object_mut()
        .with_context(|| format!("missing {scope} scope"))?;
    let id = tweaks
        .remove("preset")
        .with_context(|| format!("missing {scope} preset"))?;
    let selected = presets
        .iter()
        .find(|p| id == p.id)
        .with_context(|| format!("unknown {scope} preset {id}"))?;
    let mut values = serde_json::to_value(&selected.settings)?;
    merge_settings(&mut values, &settings[scope]);
    settings[scope] = values;
    Ok(selected.id.clone())
}

/// Read the built-in presets of one scope from `<directory>/<id>.json`, in the manifest's order.
fn read_presets(directory: &Path, ids: &[String]) -> Result<Vec<PresetFile>> {
    let mut files = Vec::new();
    for id in ids {
        let path = directory.join(format!("{id}.json"));
        files.push(
            serde_json::from_slice(&fs::read(&path)?)
                .with_context(|| format!("reading preset {}", path.display()))?,
        );
    }
    Ok(files)
}

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [
        logic_source,
        link_sprite_source,
        presets,
        tech_data,
        notable_data,
        items,
        logic_catalog,
        compression_level,
        output,
        settings_data,
    ] = args.as_slice()
    else {
        bail!(
            "expected z3-json-data, z3-sprites, presets, tech data, notable data, items, logic catalog, compression level, catalog output and settings data output"
        );
    };
    build_catalog(
        &PresetInputs {
            logic_source: logic_source.into(),
            link_sprite_source: link_sprite_source.into(),
            presets: presets.into(),
            tech_data: tech_data.into(),
            notable_data: notable_data.into(),
            items: items.into(),
            logic_catalog: logic_catalog.into(),
        },
        Path::new(output),
        Path::new(settings_data),
        compression_level.parse()?,
    )
}
