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
        }
    }
}

/// Bring a sparse generation settings document, live or pinned, to the current representation.
pub fn migrate_settings_document(document: &mut Value) {
    for migration in MIGRATIONS.iter() {
        match migration {
            Migration::Added(..) => {}
            Migration::RenamedOption(path, old, new) => rename_option(document, path, old, new),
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
