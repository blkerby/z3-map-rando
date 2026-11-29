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
    /// A setting added after seeds were first saved. Resolved values saved before it lack it and
    /// receive the value reproducing their behavior. A settings document needs nothing: a live
    /// document inherits the current baseline, and a seed's pinned document is explained by its
    /// resolved values.
    Added {
        /// The setting's current path in the resolved values.
        path: &'static [&'static str],
        historical_value: Value,
    },
}

/// All migrations, oldest first. Add new ones at the end.
pub static MIGRATIONS: LazyLock<Vec<Migration>> = LazyLock::new(|| {
    vec![
        Migration::Added {
            path: &["keys"],
            historical_value: json!("simple"),
        },
        Migration::Added {
            path: &["keep_speed_through_transitions"],
            historical_value: json!(false),
        },
    ]
});

/// Bring a seed's resolved generation values to the current representation.
pub fn migrate_resolved_settings(values: &mut Value) {
    for migration in MIGRATIONS.iter() {
        match migration {
            Migration::Added {
                path,
                historical_value,
            } => {
                let (key, parents) = path.split_last().unwrap();
                let mut parent = Some(&mut *values);
                for name in parents {
                    parent = parent.and_then(|value| value.get_mut(*name));
                }
                if let Some(object) = parent.and_then(Value::as_object_mut)
                    && !object.contains_key(*key)
                {
                    object.insert((*key).to_owned(), historical_value.clone());
                }
            }
        }
    }
}

/// Bring a sparse generation settings document, live or pinned, to the current representation.
pub fn migrate_settings_document(_document: &mut Value) {
    for migration in MIGRATIONS.iter() {
        match migration {
            Migration::Added { .. } => {}
        }
    }
}
