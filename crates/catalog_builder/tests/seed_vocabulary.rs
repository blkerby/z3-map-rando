//! Check the identifiers that saved seeds use against `data/seed_vocabulary.json`.
//!
//! Seeds are interpreted against current catalogs, so every identifier a seed
//! saves is permanent (see `docs/data-formats/seed-data.md`). This test fails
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
//! - Before the first release, an identifier may be removed from the vocabulary.
//! - AFTER THE FIRST RELEASE, AN IDENTIFIER IS NEVER REMOVED. It moves to a
//!   retired list together with a migration to a current equivalent that
//!   preserves connectivity and gameplay meaning, and it is never reused.
//!   The retired list and migration form are to be designed when first needed.
//!
//! RULES FOR THE `settings` LIST:
//!
//! - It lists the resolved setting paths that every saved seed contains, so it
//!   never gains entries. A new setting instead gets an `Added` migration in
//!   `crates/seed_data/src/settings_migration.rs`, giving the value that
//!   reproduces the behavior of seeds saved before it.
//! - Renaming, moving, or removing a listed setting likewise needs a migration
//!   (see `docs/data-formats/settings.md#versioning-and-migration`).
//!
//! RULES FOR THE `presets` LIST:
//!
//! - A new built-in generation preset ID is added to its scope's list.
//! - A preset may be retuned under its ID. Renaming or retiring one needs a
//!   preset-replacement migration to its new ID or closest alternative (see
//!   `docs/data-formats/settings.md#vocabulary-rules`).

use anyhow::{Context, Result};
use catalog_builder::config::BuildConfig;
use common_types::{ItemKind, SUPPORTED_THEMES};
use logic_catalog::LockKind;
use seed_data::Preset;
use seed_data::settings_migration::{MIGRATIONS, Migration};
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
    /// Resolved generation setting paths, joined with `.`, that every saved seed
    /// contains. A dynamic map, such as `item_pool.items`, is one entry.
    settings: BTreeSet<String>,
    /// Built-in generation preset IDs, which saved settings documents select,
    /// keyed by scope: `root`, `skill`, `item_pool`, and `starting_state`.
    presets: BTreeMap<String, BTreeSet<String>>,
}

/// Resolved settings maps keyed by dynamic identities rather than setting names.
const DYNAMIC_MAPS: [&str; 4] = [
    "item_pool.items",
    "skill.proficiencies",
    "skill.tech",
    "skill.notables",
];

#[test]
fn check_seed_vocabulary() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let vocabulary: SeedVocabulary =
        serde_json::from_slice(&fs::read(root.join("data/seed_vocabulary.json"))?)?;
    let mut config = BuildConfig::read_config(&root)?;
    config.resolve_paths(&root);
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
            .zip(&room.edge_variants)
        {
            for (index, segment) in segments.iter().enumerate() {
                let slot = if segments.len() == 1 {
                    side.to_owned()
                } else {
                    format!("{side}-{}", index + 1)
                };
                let mut variants = BTreeSet::new();
                for variant in segment.keys() {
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

    let preset_path = config.output_directory.join("preset_catalog.bin");
    let presets = preset_catalog::decode_catalog(
        File::open(&preset_path)
            .with_context(|| format!("run catalog_builder to build {}", preset_path.display()))?,
    )?;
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
    compare_entries("presets", &vocabulary.presets, &preset_ids, &mut errors);

    let mut settings = BTreeSet::new();
    collect_setting_paths(
        &serde_json::to_value(&presets.root[0].settings)?,
        "",
        &mut settings,
    );
    let mut added = BTreeSet::new();
    for migration in MIGRATIONS.iter() {
        match migration {
            Migration::Added { path, .. } => {
                added.insert(path.join("."));
            }
        }
    }
    for path in &settings {
        if !vocabulary.settings.contains(path) && !added.contains(path) {
            errors.push(format!(
                "settings: {path} needs an `Added` migration for seeds saved before it"
            ));
        }
    }
    for path in vocabulary.settings.iter().chain(&added) {
        if !settings.contains(path) {
            errors.push(format!("settings: {path} is no longer a setting"));
        }
    }

    assert!(
        errors.is_empty(),
        "data/seed_vocabulary.json disagrees with the catalogs. Follow the rules at the top of \
         crates/catalog_builder/tests/seed_vocabulary.rs to update it:\n{}",
        errors.join("\n")
    );
    Ok(())
}

fn collect_preset_ids<P: Preset>(presets: &[P]) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for preset in presets {
        ids.insert(preset.id().to_owned());
    }
    ids
}

fn collect_setting_paths(value: &Value, path: &str, paths: &mut BTreeSet<String>) {
    match value.as_object() {
        Some(object) if !DYNAMIC_MAPS.contains(&path) => {
            for (key, child) in object {
                let child_path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                collect_setting_paths(child, &child_path, paths);
            }
        }
        _ => {
            paths.insert(path.to_owned());
        }
    }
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
