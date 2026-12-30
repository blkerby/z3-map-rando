//! Check the identifiers that saved seeds and customization files use against `data/seed_vocabulary.json`.
//!
//! Seeds are interpreted against current catalogs, so every identifier a seed
//! saves is permanent (see `docs/reference/data-formats/seed-data.md`). This test fails
//! whenever the catalogs and the committed vocabulary disagree, so that each
//! change to a saved identifier is a deliberate edit of the vocabulary file.
//!
//! RULES FOR UPDATING `data/seed_vocabulary.json`:
//!
//! - A new identifier is added to the vocabulary with its current name.
//! - A changed name is updated only when the identifier keeps its meaning, such
//!   as a corrected spelling. If the identifier now refers to a different
//!   location, door, or variant, the source data is wrong: the old identifier
//!   must be retired and the new one given a fresh identifier.
//! - An edge slot may gain variants. Losing one counts as removing an
//!   identifier, since saved borders may use it.
//! - Keep recorded identifiers in the vocabulary, except a renamed border
//!   variant: replace it with its new name in every slot, and append the rename
//!   to `RENAMED_EDGE_VARIANTS` in `crates/seed_data/src/seed_migration.rs`,
//!   which then records the retired name. A retired name is never reused.
//!   A retired item value is replaced in `migrate_items` in the same module.
//!   Migrations for other retired identifiers are to be designed when first
//!   needed.
//!
//! RULES FOR THE `generation_settings` AND `customization_settings` LISTS:
//!
//! - Each lists the initial paths for its kind of resolved settings and
//!   never gains entries. A new setting instead gets an `Added` migration in
//!   `crates/seed_data/src/settings_migration.rs`, giving the value that
//!   reproduces the behavior of files saved before it.
//! - Renaming, moving, or removing a listed setting likewise needs a migration
//!   (see `docs/reference/data-formats/settings.md#versioning-and-migration`).
//!
//! RULES FOR THE `generation_options` AND `customization_options` MAPS:
//!
//! - Add each new string option token under its resolved setting path.
//! - Keep the entry of a renamed or moved setting under its old path, and record its current
//!   tokens under the new path.
//! - Keep retired tokens in the map. Retiring a token requires a migration
//!   for that token at that path.
//!
//! RULES FOR THE `presets` LIST:
//!
//! - A new built-in generation preset ID is added to its scope's list.
//! - A preset may be retuned under its ID. Renaming or retiring one needs a
//!   preset-replacement migration to its new ID or closest alternative (see
//!   `docs/reference/data-formats/settings.md#vocabulary-rules`).

use anyhow::{Context, Result};
use catalog_builder::config::BuildConfig;
use common_types::{ItemKind, SUPPORTED_THEMES};
use logic_catalog::LockKind;
use preset_catalog::PresetCatalog;
use seed_data::seed_migration::RENAMED_EDGE_VARIANTS;
use seed_data::settings_migration::{
    CUSTOMIZATION_MIGRATIONS, GENERATION_MIGRATIONS, Migration, migrate_resolved_settings,
    migrate_settings_document,
};
use seed_data::{CustomizationSettings, GenerationSettings, Preset};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Debug,
    fs::{self, File},
    path::Path,
};

/// Keys are formatted identifiers. Theme IDs and item names are their own names.
#[derive(Deserialize)]
struct SeedVocabulary {
    /// Every authored room, keyed by `<overworld|underworld>:<room_id>`.
    rooms: BTreeMap<String, String>,
    /// Keyed by `<room key>:<item_id>`.
    item_locations: BTreeMap<String, String>,
    /// Doors that a Small Key can be assigned to, keyed by `<room key>:<door_id>`.
    small_key_doors: BTreeMap<String, String>,
    /// Variants that each room edge slot allows, including `closed`, keyed by
    /// `<room key>:<slot>` with retiling slot names such as `north` or `north-1`.
    /// A saved border needs its variant in the slots of both rooms it joins.
    edge_variants: BTreeMap<String, BTreeSet<String>>,
    /// Retiling theme IDs in `SUPPORTED_THEMES`.
    themes: BTreeSet<String>,
    /// `ItemKind` names, as saved in item placements.
    items: BTreeSet<String>,
    /// JSON Pointers to resolved generation settings that every saved seed contains.
    /// A dynamic map, such as `/item_pool/items`, is one entry.
    generation_settings: BTreeSet<String>,
    /// String option tokens, keyed by resolved generation setting path.
    generation_options: BTreeMap<String, BTreeSet<String>>,
    /// Resolved customization paths in v1.0 and string options by path.
    customization_settings: BTreeSet<String>,
    customization_options: BTreeMap<String, BTreeSet<String>>,
    /// Built-in generation preset IDs, which saved settings documents select,
    /// keyed by scope: `root`, `skill`, `item_pool`, `starting_state`, `fortune_teller`,
    /// `endgame`, and `item_progression`.
    presets: BTreeMap<String, BTreeSet<String>>,
}

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn read_build_config() -> Result<BuildConfig> {
    let root = Path::new(ROOT);
    let mut config = BuildConfig::read_config(root)?;
    config.resolve_paths(root);
    Ok(config)
}

fn read_preset_catalog(config: &BuildConfig) -> Result<PresetCatalog> {
    let path = config.output_directory.join("preset_catalog.bin");
    preset_catalog::decode_catalog(
        File::open(&path)
            .with_context(|| format!("run catalog_builder to build {}", path.display()))?,
    )
}

#[test]
fn check_seed_vocabulary() -> Result<()> {
    let root = Path::new(ROOT);
    let vocabulary: SeedVocabulary =
        serde_json::from_slice(&fs::read(root.join("data/seed_vocabulary.json"))?)?;
    let config = read_build_config()?;
    // The catalogs are prerequisites, built by `catalog_builder` before the tests run.
    let logic_path = config.output_directory.join("logic_catalog.bin");
    let logic_catalog = logic_catalog::decode_catalog(
        File::open(&logic_path)
            .with_context(|| format!("run catalog_builder to build {}", logic_path.display()))?,
    )?;
    let retiling_path = config.output_directory.join("retiling_catalog.bin");
    let retiling_catalog =
        retiling_catalog::decode_catalog(File::open(&retiling_path).with_context(|| {
            format!("run catalog_builder to build {}", retiling_path.display())
        })?)?;

    let mut errors = Vec::new();

    let mut rooms = BTreeMap::new();
    for room in &logic_catalog.rooms {
        if let Some(room_id) = room.room_id {
            rooms.insert(room_id.0.to_string(), room.name.clone());
        }
    }
    compare_entries("rooms", &vocabulary.rooms, &rooms, &mut errors);

    let mut item_locations = BTreeMap::new();
    for location in &logic_catalog.item_locations {
        item_locations.insert(
            format!("{}:{}", location.id.room_id.0, location.id.item_id),
            location.name.clone(),
        );
    }
    compare_entries(
        "item_locations",
        &vocabulary.item_locations,
        &item_locations,
        &mut errors,
    );

    let mut small_key_doors = BTreeMap::new();
    for door in &logic_catalog.doors {
        if door.lock == LockKind::SmallKey {
            let room = &logic_catalog.rooms[door.room_idx.0 as usize];
            small_key_doors.insert(
                format!("{}:{}", room.room_id.unwrap().0, door.door_id),
                format!("{} - {}", room.name, door.name),
            );
        }
    }
    compare_entries(
        "small_key_doors",
        &vocabulary.small_key_doors,
        &small_key_doors,
        &mut errors,
    );

    let mut edge_variants = BTreeMap::new();
    for room in &logic_catalog.rooms {
        for (side, segments) in ["north", "south", "east", "west"]
            .into_iter()
            .zip(&room.edge_segments)
        {
            for (index, segment) in segments.iter().enumerate() {
                let slot = if segments.len() == 1 {
                    side.to_owned()
                } else {
                    format!("{side}-{}", index + 1)
                };
                let mut variants = BTreeSet::new();
                for variant in segment.variants.keys() {
                    if !retiling_catalog.conditions.edge_variants.contains(variant) {
                        errors.push(format!(
                            "edge_variants: {variant} is missing from the retiling conditions"
                        ));
                    }
                    variants.insert(variant.clone());
                }
                edge_variants.insert(format!("{}:{slot}", room.room_id.unwrap().0), variants);
            }
        }
    }
    compare_entries(
        "edge_variants",
        &vocabulary.edge_variants,
        &edge_variants,
        &mut errors,
    );
    let mut recorded_variants = BTreeSet::new();
    for variants in vocabulary.edge_variants.values() {
        for variant in variants {
            recorded_variants.insert(variant.as_str());
        }
    }
    for (old, new) in RENAMED_EDGE_VARIANTS {
        if recorded_variants.contains(old) {
            errors.push(format!(
                "edge_variants: retired variant {old} is still recorded"
            ));
        }
        if !recorded_variants.contains(new) {
            errors.push(format!(
                "edge_variants: {old} is renamed to {new}, which is not recorded"
            ));
        }
    }

    let mut committed_themes = BTreeMap::new();
    for theme in &vocabulary.themes {
        committed_themes.insert(theme.clone(), theme.clone());
    }
    let mut themes = BTreeMap::new();
    for theme in SUPPORTED_THEMES {
        themes.insert(theme.to_owned(), theme.to_owned());
        for (area_name, area) in &retiling_catalog.areas {
            if area.vanilla_map_id.is_some() && !area.themes.contains_key(theme) {
                errors.push(format!(
                    "themes: supported theme {theme} is missing from retiling area {area_name}"
                ));
            }
        }
    }
    compare_entries("themes", &committed_themes, &themes, &mut errors);

    // `ItemKind` variants cannot be enumerated, so check committed names against the
    // enum, and the names that settings can place against the vocabulary. The
    // vocabulary also lists `nothing`, which an empty slot saves.
    for name in &vocabulary.items {
        if serde_json::from_value::<ItemKind>(json!(name)).is_err() {
            errors.push(format!("items: {name} is no longer an item"));
        }
    }
    let mut items = BTreeSet::new();
    let records: Vec<Value> = serde_json::from_slice(&fs::read(&config.items)?)?;
    for record in records {
        items.insert(record["name"].as_str().unwrap().to_owned());
    }
    for name in &items {
        if !vocabulary.items.contains(name) {
            errors.push(format!("items: {name} is missing from the vocabulary"));
        }
    }

    let presets = read_preset_catalog(&config)?;
    let mut preset_ids = BTreeMap::new();
    preset_ids.insert("root".to_owned(), collect_preset_ids(&presets.root));
    preset_ids.insert("skill".to_owned(), collect_preset_ids(&presets.skill));
    preset_ids.insert(
        "item_pool".to_owned(),
        collect_preset_ids(&presets.item_pool),
    );
    preset_ids.insert(
        "starting_state".to_owned(),
        collect_preset_ids(&presets.starting_state),
    );
    preset_ids.insert(
        "fortune_teller".to_owned(),
        collect_preset_ids(&presets.fortune_teller),
    );
    preset_ids.insert(
        "dungeon_items".to_owned(),
        collect_preset_ids(&presets.dungeon_items),
    );
    preset_ids.insert("endgame".to_owned(), collect_preset_ids(&presets.endgame));
    preset_ids.insert(
        "item_progression".to_owned(),
        collect_preset_ids(&presets.item_progression),
    );
    compare_entries("presets", &vocabulary.presets, &preset_ids, &mut errors);

    check_settings_vocabulary(
        "generation",
        &vocabulary.generation_settings,
        &vocabulary.generation_options,
        &GENERATION_MIGRATIONS,
        serde_json::to_value(&presets.root[0].settings)?,
        &mut errors,
    )?;
    check_settings_vocabulary(
        "customization",
        &vocabulary.customization_settings,
        &vocabulary.customization_options,
        &CUSTOMIZATION_MIGRATIONS,
        serde_json::to_value(&presets.customization[0].settings)?,
        &mut errors,
    )?;

    // Prepend a big red bullet to make the error messages easy to spot in the logs:
    let errors: Vec<String> = errors
        .into_iter()
        .map(|x| "🔴 ".to_string() + x.as_str())
        .collect();
    assert!(
        errors.is_empty(),
        "data/seed_vocabulary.json disagrees with the catalogs. Follow the rules at the top of \
         crates/catalog_builder/tests/seed_vocabulary.rs to update it:\n{}",
        errors.join("\n")
    );
    Ok(())
}

fn check_settings_vocabulary(
    kind: &str,
    paths: &BTreeSet<String>,
    options: &BTreeMap<String, BTreeSet<String>>,
    migrations: &[Migration],
    default: Value,
    errors: &mut Vec<String>,
) -> Result<()> {
    let settings = read_setting_fields(kind)?;
    let mut expected = paths.clone();
    for migration in migrations {
        match migration {
            Migration::Added(path, _)
            | Migration::AddedFrom(path, _)
            | Migration::AddedScope(path, _)
            | Migration::DerivedChoice(_, path, _) => {
                expected.insert((*path).to_owned());
            }
            Migration::RenamedSetting(path, new) => {
                if expected.remove(*path) {
                    let (parent, _) = path.rsplit_once('/').unwrap();
                    expected.insert(format!("{parent}/{new}"));
                } else {
                    errors.push(format!("{kind} settings: renamed unknown setting {path}"));
                }
            }
            Migration::MovedSetting(old, new) => {
                if expected.remove(*old) {
                    expected.insert((*new).to_owned());
                } else {
                    errors.push(format!("{kind} settings: moved unknown setting {old}"));
                }
            }
            Migration::RenamedOption(..) | Migration::BooleanToChoice(..) => {}
        }
    }
    for path in settings.keys() {
        if !expected.contains(path) {
            errors.push(format!(
                "{kind} settings: {path} needs an `Added` migration for older files"
            ));
        }
    }
    for path in &expected {
        if !settings.contains_key(path) && default.pointer(path).is_none() {
            errors.push(format!("{kind} settings: {path} is no longer a setting"));
        }
    }

    for (path, tokens) in &settings {
        for token in tokens {
            if !options
                .get(path)
                .is_some_and(|recorded| recorded.contains(token))
            {
                errors.push(format!(
                    "{kind} options: add {path} = {token:?} to the vocabulary"
                ));
            }
        }
    }
    for (path, tokens) in options {
        let mut current_path = path.clone();
        for migration in migrations {
            match migration {
                Migration::RenamedSetting(old, new) if current_path == *old => {
                    let (parent, _) = old.rsplit_once('/').unwrap();
                    current_path = format!("{parent}/{new}");
                }
                Migration::MovedSetting(old, new) if current_path == *old => {
                    current_path = (*new).to_owned();
                }
                _ => {}
            }
        }
        for token in tokens {
            let mut document = json!(token);
            for key in path
                .split('/')
                .skip(1)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
            {
                document = json!({ key: document });
            }
            migrate_settings_document(migrations, &mut document);
            let migrated = document.pointer(&current_path).and_then(Value::as_str);
            if !settings
                .get(&current_path)
                .is_some_and(|current| current.iter().any(|t| Some(t.as_str()) == migrated))
            {
                errors.push(format!(
                    "{kind} options: {path} = {token:?} needs a migration"
                ));
            }
        }
    }
    Ok(())
}

fn collect_preset_ids<P: Preset>(presets: &[P]) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for preset in presets {
        ids.insert(preset.id().to_owned());
    }
    ids
}

/// Fixed paths and their string options. A map with dynamic keys is one leaf.
fn read_setting_fields(kind: &str) -> Result<BTreeMap<String, Vec<String>>> {
    let mut schemas = BTreeMap::new();
    for entry in fs::read_dir(Path::new(ROOT).join("schema/settings"))? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            let schema: Value = serde_json::from_reader(File::open(path)?)?;
            schemas.insert(schema["$id"].as_str().unwrap().to_owned(), schema);
        }
    }
    let root = &schemas[&format!("urn:z3-map-rando:schema:settings:{kind}")];
    let mut fields = BTreeMap::new();
    collect_setting_fields(root, root, &schemas, "", &mut fields)?;
    Ok(fields)
}

fn collect_setting_fields(
    node: &Value,
    document: &Value,
    schemas: &BTreeMap<String, Value>,
    path: &str,
    fields: &mut BTreeMap<String, Vec<String>>,
) -> Result<()> {
    if let Some(reference) = node["$ref"].as_str() {
        let (id, pointer) = reference.split_once('#').unwrap_or((reference, ""));
        let target = if id.is_empty() {
            document
        } else {
            &schemas[id]
        };
        let node = target
            .pointer(pointer)
            .with_context(|| format!("resolving {reference} at {path}"))?;
        collect_setting_fields(node, target, schemas, path, fields)?;
    } else if let Some(properties) = node["properties"].as_object() {
        for (key, child) in properties {
            let child_path = format!("{path}/{key}");
            collect_setting_fields(child, document, schemas, &child_path, fields)?;
        }
    } else {
        let mut tokens = Vec::new();
        if node["type"] == "string"
            && let Some(options) = node["enum"].as_array()
        {
            for token in options {
                tokens.push(token.as_str().unwrap().to_owned());
            }
        }
        fields.insert(path.to_owned(), tokens);
    }
    Ok(())
}

#[test]
fn round_trip_generation_settings_options() -> Result<()> {
    let presets = read_preset_catalog(&read_build_config()?)?;
    let mut default = serde_json::to_value(&presets.root[0].settings)?;
    presets.validate_generation_settings(&mut default)?;
    let fields = read_setting_fields("generation")?;
    let passes = fields.values().map(Vec::len).max().unwrap_or(0).max(1);
    for index in 0..passes {
        let mut input = default.clone();
        for (path, tokens) in &fields {
            if let Some(token) = tokens.get(index) {
                *input
                    .pointer_mut(path)
                    .with_context(|| format!("missing default for {path}"))? = json!(token);
            }
        }
        let settings: GenerationSettings = serde_path_to_error::deserialize(&input)?;
        let mut output = serde_json::to_value(settings)?;
        // Whole-valued floats, such as item weights, serialize as `2.0`; normalize them as input is.
        presets.validate_generation_settings(&mut output)?;
        if input != output {
            for path in fields.keys() {
                assert_eq!(
                    input.pointer(path),
                    output.pointer(path),
                    "round trip of {path}"
                );
            }
            anyhow::bail!("round trip changed settings outside the schema: {output}");
        }
    }
    Ok(())
}

#[test]
fn migrate_generation_settings_corpus() -> Result<()> {
    let presets = read_preset_catalog(&read_build_config()?)?;
    check_settings_corpus(
        "generation_settings_corpus",
        &GENERATION_MIGRATIONS,
        |values| {
            presets.validate_generation_settings(values)?;
            let _: GenerationSettings = serde_path_to_error::deserialize(&*values)?;
            Ok(())
        },
    )
}

#[test]
fn migrate_customization_settings_corpus() -> Result<()> {
    check_settings_corpus(
        "customization_settings_corpus",
        &CUSTOMIZATION_MIGRATIONS,
        |values| {
            CustomizationSettings::validate(values)?;
            let _: CustomizationSettings = serde_path_to_error::deserialize(&*values)?;
            Ok(())
        },
    )
}

fn check_settings_corpus(
    directory: &str,
    migrations: &[Migration],
    validate: impl Fn(&mut Value) -> Result<()>,
) -> Result<()> {
    let mut count = 0;
    for entry in fs::read_dir(Path::new(ROOT).join("data").join(directory))? {
        let path = entry?.path();
        if !path.extension().is_some_and(|ext| ext == "json") {
            continue;
        }
        let mut settings: Value = serde_json::from_reader(File::open(&path)?)
            .with_context(|| format!("reading {}", path.display()))?;
        migrate_resolved_settings(migrations, &mut settings, None);
        let mut second_pass = settings.clone();
        migrate_resolved_settings(migrations, &mut second_pass, None);
        assert_eq!(
            second_pass,
            settings,
            "second migration of {}",
            path.display()
        );
        validate(&mut settings).with_context(|| format!("checking {}", path.display()))?;
        count += 1;
    }
    assert!(count > 0, "empty {directory}");
    Ok(())
}

fn compare_entries<V: PartialEq + Debug>(
    kind: &str,
    committed: &BTreeMap<String, V>,
    current: &BTreeMap<String, V>,
    errors: &mut Vec<String>,
) {
    for (key, value) in current {
        match committed.get(key) {
            None => errors.push(format!(
                "{kind}: {key} ({value:?}) is missing from the vocabulary"
            )),
            Some(committed_value) if committed_value != value => errors.push(format!(
                "{kind}: {key} is {committed_value:?} in the vocabulary but {value:?} in the catalog"
            )),
            Some(_) => {}
        }
    }
    for (key, value) in committed {
        if !current.contains_key(key) {
            errors.push(format!(
                "{kind}: {key} ({value:?}) is no longer in the catalog"
            ));
        }
    }
}
