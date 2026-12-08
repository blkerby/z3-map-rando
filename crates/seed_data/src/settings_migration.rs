//! Shape-based migration of persisted generation settings to the current settings representation,
//! preserving their behavior (see `docs/data-formats/settings.md#versioning-and-migration`).
//!
//! Every migration is applied to every input, in list order, wherever its shape is found; no
//! version is consulted. A migration that retires an identifier never overwrites a current value
//! already present, so a migration is harmless on input that is already current.

use serde_json::{Value, json};
use std::sync::LazyLock;

/// A change to the settings representation.
pub enum Migration {
    /// The JSON Pointer to an added setting and the value that preserves older seeds' behavior.
    /// Only resolved settings need this value. Live documents inherit the current baseline,
    /// and a seed's resolved values explain its pinned document.
    Added(&'static str, Value),
    /// The setting's JSON Pointer, retired option token, and replacement token.
    RenamedOption(&'static str, &'static str, &'static str),
    /// The retired setting's JSON Pointer and its new key in the same object.
    RenamedSetting(&'static str, &'static str),
}

/// All migrations, oldest first. Add new ones at the end.
pub static MIGRATIONS: LazyLock<Vec<Migration>> = LazyLock::new(|| {
    vec![
        Migration::Added("/keys", json!("simple")),
        Migration::Added("/keep_speed_through_transitions", json!(false)),
        Migration::Added("/skill/tech/15", json!(true)), // canUseWhirlpools
        Migration::Added("/randomize_loose_keys", json!(false)),
        Migration::RenamedOption("/keys", "simple", "fixed"),
        Migration::RenamedOption("/keys", "semi_random", "subdungeon"),
        Migration::RenamedOption("/keys", "random", "dungeon"),
        Migration::RenamedOption("/keys", "cross_dungeon", "anywhere"),
        Migration::RenamedSetting("/keep_speed_through_transitions", "cross_room_dash"),
        // The scope's settings are added one by one below. Together they make readings show
        // the hints-disabled message, at the vanilla prices.
        Migration::Added("/fortune_teller", json!({})),
        Migration::Added("/fortune_teller/hint_item_name", json!(false)),
        Migration::Added("/fortune_teller/hint_location", json!("none")),
        Migration::Added("/fortune_teller/base_price", json!(10)),
        Migration::Added("/fortune_teller/mark_map", json!(false)),
        // Vanilla requirements. The Super Bomb needs two crystals rather than crystals 5 and 6,
        // which only relaxes it.
        Migration::Added("/endgame", json!({})),
        Migration::Added("/endgame/ganons_tower_crystals", json!(7)),
        Migration::Added("/endgame/ganon_crystals", json!(7)),
        Migration::Added("/endgame/super_bomb_crystals", json!(2)),
        Migration::Added("/endgame/fast_ganon", json!(false)),
    ]
});

/// Bring a seed's resolved generation values to the current representation.
pub fn migrate_resolved_settings(values: &mut Value) {
    for migration in MIGRATIONS.iter() {
        match migration {
            Migration::Added(path, historical_value) => {
                let (parent, key) = path.rsplit_once('/').unwrap();
                if let Some(object) = values.pointer_mut(parent).and_then(Value::as_object_mut)
                    && !object.contains_key(key)
                {
                    object.insert(key.to_owned(), historical_value.clone());
                }
            }
            Migration::RenamedOption(path, old, new) => rename_option(values, path, old, new),
            Migration::RenamedSetting(path, new) => rename_setting(values, path, new),
        }
    }
}

/// Bring a sparse generation settings document, live or pinned, to the current representation.
pub fn migrate_settings_document(document: &mut Value) {
    for migration in MIGRATIONS.iter() {
        match migration {
            Migration::Added(..) => {}
            Migration::RenamedOption(path, old, new) => rename_option(document, path, old, new),
            Migration::RenamedSetting(path, new) => rename_setting(document, path, new),
        }
    }
}

fn rename_option(settings: &mut Value, path: &str, old: &str, new: &str) {
    if let Some(value) = settings.pointer_mut(path)
        && value.as_str() == Some(old)
    {
        *value = Value::from(new);
    }
}

fn rename_setting(settings: &mut Value, path: &str, new: &str) {
    let (parent, old) = path.rsplit_once('/').unwrap();
    if let Some(object) = settings.pointer_mut(parent).and_then(Value::as_object_mut)
        && let Some(value) = object.remove(old)
    {
        object.entry(new).or_insert(value);
    }
}
