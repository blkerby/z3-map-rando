//! Shape-based migration of persisted generation and customization settings to the current settings representation,
//! preserving their behavior (see `docs/reference/data-formats/settings.md#versioning-and-migration`).
//!
//! Each list is applied to its own inputs, in list order, wherever its shape is found; no
//! version is consulted. A migration that retires an identifier never overwrites a current value
//! already present, so a migration is harmless on input that is already current.

use serde_json::{Value, json};
use std::sync::LazyLock;

/// A change to the settings representation.
pub enum Migration {
    /// The JSON Pointer to an added setting and the value that preserves historical behavior.
    /// Only resolved settings need this value. Live documents inherit the current baseline,
    /// and a seed's resolved values explain its pinned document.
    Added(&'static str, Value),
    /// The JSON Pointers to an added setting and to the existing one whose value preserves
    /// historical behavior, such as when a tech is split. Like `Added`, this applies only to
    /// resolved settings.
    AddedFrom(&'static str, &'static str),
    /// The JSON Pointer to an added child scope and the built-in preset of that scope closest to the
    /// values the scope's `Added` settings give. A seed's resolved values lacking the scope receive
    /// an empty object for those settings to fill, and its pinned document selects the preset, so
    /// that the seed shows tweaks only where the historical values differ from it.
    AddedScope(&'static str, &'static str),
    /// The setting's JSON Pointer, retired option token, and replacement token.
    RenamedOption(&'static str, &'static str, &'static str),
    /// The retired setting's JSON Pointer and its new key in the same object.
    RenamedSetting(&'static str, &'static str),
    /// The old and new JSON Pointers. Create the destination scope for explicit values.
    MovedSetting(&'static str, &'static str),
    /// The setting's JSON Pointer and the option tokens for false and true.
    BooleanToChoice(&'static str, &'static str, &'static str),
    /// The JSON Pointers to an existing choice and to an added one whose historical value depends
    /// on it, with the added option token for each existing token. The added setting is given a
    /// value wherever the existing one has one and it does not. For documents, this requires the
    /// existing setting to be retired by a later migration: a current document omits an added
    /// setting that matches its baseline, which would otherwise look like an older document.
    DerivedChoice(
        &'static str,
        &'static str,
        &'static [(&'static str, &'static str)],
    ),
}

/// Generation migrations, oldest first. Add new ones at the end.
pub static GENERATION_MIGRATIONS: LazyLock<Vec<Migration>> = LazyLock::new(|| {
    let mut uniform_weights = serde_json::Map::new();
    for item in [
        "hammer",
        "hookshot",
        "moon_pearl",
        "magic_mirror",
        "flippers",
        "ocarina",
        "pegasus_boots",
        "lamp",
        "book_of_mudora",
        "bombos",
        "ether",
        "quake",
        "fire_rod",
        "cane_of_somaria",
        "ice_rod",
        "cane_of_byrna",
        "shovel",
        "cape",
        "mushroom",
        "magic_powder",
        "bug_catching_net",
        "half_magic",
        "glove",
        "bow",
        "sword",
        "boomerang",
        "shield",
        "mail",
        "heart_container",
        "piece_of_heart",
        "bottle",
        "bomb_capacity_upgrade",
        "arrow_capacity_upgrade",
        "three_hundred_rupees",
        "one_hundred_rupees",
        "fifty_rupees",
        "twenty_rupees",
        "five_rupees",
        "one_rupee",
        "ten_arrows",
        "arrow",
        "three_bombs",
        "nothing",
    ] {
        uniform_weights.insert(item.to_owned(), json!(1));
    }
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
        // Uniform sampling. The Tricky preset is the closest, differing only in the weights of the
        // Pegasus Boots and Ocarina, which these seeds show as tweaks.
        Migration::AddedScope("/item_progression", "tricky"),
        Migration::Added("/item_progression/weights", Value::Object(uniform_weights)),
        Migration::Added("/item_progression/delay_progression", json!(false)),
        Migration::Added("/item_progression/drop_unneeded_items", json!(false)),
        // The single `keys` setting controlled both keys and Maps.
        Migration::DerivedChoice(
            "/keys",
            "/map_placement",
            &[
                ("fixed", "dungeon"),
                ("subdungeon", "dungeon"),
                ("dungeon", "dungeon"),
                ("world", "world"),
                ("anywhere", "anywhere"),
            ],
        ),
        Migration::RenamedSetting("/keys", "key_placement"),
        Migration::Added("/item_pool/scale_consumables", json!(false)),
        // Overworld maps had no clouds, and dungeon maps showed every room.
        Migration::Added("/starting_state/maps", json!({})),
        Migration::Added("/starting_state/maps/dungeon_maps", json!(true)),
        Migration::Added("/starting_state/maps/dungeon_compasses", json!(false)),
        Migration::Added("/starting_state/maps/overworld_maps", json!(true)),
        Migration::Added("/starting_state/maps/overworld_compasses", json!(false)),
        // Pools could leave locations empty without counting them. `SeedData::read` counts them.
        Migration::Added("/item_pool/items/nothing", json!(0)),
        // canSuperbunnyTreePull was part of canPearllessLink, now canDungeonBunnyRevival.
        Migration::AddedFrom("/skill/tech/22", "/skill/tech/13"),
        Migration::Added("/item_progression/first_step_items", json!([])),
        Migration::AddedScope("/dungeon_items", "friendly"),
        Migration::DerivedChoice(
            "/key_placement",
            "/dungeon_items/big_keys",
            &[
                ("fixed", "dungeon"),
                ("subdungeon", "dungeon"),
                ("dungeon", "dungeon"),
                ("world", "world"),
                ("anywhere", "anywhere"),
            ],
        ),
        Migration::DerivedChoice(
            "/key_placement",
            "/dungeon_items/key_restriction",
            &[
                ("fixed", "friendly"),
                ("subdungeon", "friendly"),
                ("dungeon", "unconstrained"),
                ("world", "unconstrained"),
                ("anywhere", "unconstrained"),
            ],
        ),
        Migration::RenamedOption("/key_placement", "fixed", "dungeon"),
        Migration::RenamedOption("/key_placement", "subdungeon", "dungeon"),
        Migration::MovedSetting("/key_placement", "/dungeon_items/small_keys"),
        Migration::BooleanToChoice("/randomize_loose_keys", "fixed", "shuffled"),
        Migration::MovedSetting("/randomize_loose_keys", "/dungeon_items/key_drops"),
        Migration::DerivedChoice(
            "/map_placement",
            "/dungeon_items/compasses",
            &[
                ("dungeon", "dungeon"),
                ("world", "world"),
                ("anywhere", "anywhere"),
            ],
        ),
        Migration::MovedSetting("/map_placement", "/dungeon_items/maps"),
        Migration::Added("/map_connectedness", json!("open")),
    ]
});

/// Customization migrations, oldest first. Add new ones at the end.
pub static CUSTOMIZATION_MIGRATIONS: LazyLock<Vec<Migration>> = LazyLock::new(|| {
    vec![
        Migration::Added("/other_item_messages", json!(true)),
        Migration::Added("/crystal_cutscenes", json!(true)),
        Migration::Added("/fast_text", json!(false)),
        Migration::Added("/quickswap", json!(false)),
        Migration::Added("/instant_pause_menu", json!(false)),
        Migration::Added("/navigate_empty_slots", json!(false)),
        Migration::Added("/allow_diagonal_movement", json!(false)),
        Migration::Added("/cycle_through_bottles", json!(false)),
        Migration::Added("/straight_horizontal_wrap", json!(false)),
        Migration::BooleanToChoice("/quickswap", "off", "classic"),
        Migration::AddedScope("/item_selection", "default"),
        Migration::MovedSetting("/instant_pause_menu", "/item_selection/instant_pause_menu"),
        Migration::MovedSetting(
            "/navigate_empty_slots",
            "/item_selection/navigate_empty_slots",
        ),
        Migration::MovedSetting(
            "/straight_horizontal_wrap",
            "/item_selection/straight_horizontal_wrap",
        ),
        Migration::MovedSetting(
            "/allow_diagonal_movement",
            "/item_selection/allow_diagonal_movement",
        ),
        Migration::MovedSetting(
            "/cycle_through_bottles",
            "/item_selection/cycle_through_bottles",
        ),
        Migration::MovedSetting("/quickswap", "/item_selection/quickswap"),
        Migration::AddedScope("/message_boxes", "default"),
        Migration::MovedSetting("/key_pickup_message", "/message_boxes/key_pickup_message"),
        Migration::MovedSetting("/other_item_messages", "/message_boxes/other_item_messages"),
        Migration::MovedSetting("/crystal_cutscenes", "/message_boxes/crystal_cutscenes"),
        Migration::MovedSetting("/fast_text", "/message_boxes/fast_text"),
        Migration::Added("/item_selection/instant_bottle_submenu", json!(false)),
        Migration::Added("/button_bindings", json!({})),
        Migration::Added("/button_bindings/grid_quickswap_up", json!("x")),
        Migration::Added("/button_bindings/grid_quickswap_down", json!("b")),
        Migration::Added("/button_bindings/grid_quickswap_left", json!("y")),
        Migration::Added("/button_bindings/grid_quickswap_right", json!("a")),
        Migration::Added("/button_bindings/grid_quickswap_activate", json!("l_or_r")),
        Migration::Added("/music", json!(true)),
        Migration::Added("/reduced_rain_noise", json!(false)),
        Migration::AddedScope("/menu_speed", "default"),
        Migration::MovedSetting(
            "/item_selection/instant_pause_menu",
            "/menu_speed/instant_pause_menu",
        ),
        Migration::MovedSetting(
            "/item_selection/instant_bottle_submenu",
            "/menu_speed/instant_bottle_submenu",
        ),
        Migration::MovedSetting("/message_boxes/fast_text", "/menu_speed/fast_text"),
        // The instant pause menu also shortened the progress screens' fades.
        Migration::AddedFrom(
            "/menu_speed/fast_map_screen",
            "/menu_speed/instant_pause_menu",
        ),
        Migration::Added("/heart_beep", json!("normal")),
        Migration::Added("/link_sprite", json!("default")),
        Migration::Added("/message_boxes/fast_cutscenes", json!(false)),
        Migration::Added("/shared_exploration", json!(false)),
    ]
});

/// Bring resolved values to the current representation. For a saved seed, also update
/// the preset selections of its pinned document where the seed predates a scope, and return
/// those scopes.
pub fn migrate_resolved_settings(
    migrations: &[Migration],
    values: &mut Value,
    mut pinned_document: Option<&mut Value>,
) -> Vec<String> {
    let mut added_scopes = Vec::new();
    for migration in migrations {
        match migration {
            Migration::AddedScope(path, preset) => {
                let (parent, key) = path.rsplit_once('/').unwrap();
                if let Some(object) = values.pointer_mut(parent).and_then(Value::as_object_mut)
                    && !object.contains_key(key)
                {
                    object.insert(key.to_owned(), json!({}));
                    if let Some(document) = pinned_document
                        .as_deref_mut()
                        .and_then(|document| document.pointer_mut(parent))
                        .and_then(Value::as_object_mut)
                    {
                        document.insert(key.to_owned(), json!({"preset": preset}));
                        added_scopes.push(key.to_owned());
                    }
                }
            }
            Migration::Added(path, historical_value) => {
                let (parent, key) = path.rsplit_once('/').unwrap();
                if let Some(object) = values.pointer_mut(parent).and_then(Value::as_object_mut)
                    && !object.contains_key(key)
                {
                    object.insert(key.to_owned(), historical_value.clone());
                }
            }
            Migration::AddedFrom(path, source) => {
                let Some(value) = values.pointer(source).cloned() else {
                    continue;
                };
                let (parent, key) = path.rsplit_once('/').unwrap();
                if let Some(object) = values.pointer_mut(parent).and_then(Value::as_object_mut) {
                    object.entry(key).or_insert(value);
                }
            }
            _ => migrate_entry(migration, values),
        }
    }
    added_scopes
}

/// Bring a sparse settings document, live or pinned, to the current representation.
pub fn migrate_settings_document(migrations: &[Migration], document: &mut Value) {
    for migration in migrations {
        migrate_entry(migration, document);
    }
}

fn migrate_entry(migration: &Migration, settings: &mut Value) {
    match migration {
        Migration::Added(..) | Migration::AddedFrom(..) | Migration::AddedScope(..) => {}
        Migration::RenamedOption(path, old, new) => rename_option(settings, path, old, new),
        Migration::RenamedSetting(path, new) => rename_setting(settings, path, new),
        Migration::BooleanToChoice(path, disabled, enabled) => {
            if let Some(value) = settings.pointer_mut(path)
                && let Some(on) = value.as_bool()
            {
                *value = Value::from(if on { *enabled } else { *disabled });
            }
        }
        Migration::DerivedChoice(source, target, tokens) => {
            let Some(source_token) = settings.pointer(source).and_then(Value::as_str) else {
                return;
            };
            let Some(&(_, token)) = tokens.iter().find(|(old, _)| *old == source_token) else {
                return;
            };
            insert_setting(settings, target, Value::from(token));
        }
        Migration::MovedSetting(old, new) => {
            let (parent, key) = old.rsplit_once('/').unwrap();
            let Some(value) = settings
                .pointer_mut(parent)
                .and_then(Value::as_object_mut)
                .and_then(|object| object.remove(key))
            else {
                return;
            };
            insert_setting(settings, new, value);
        }
    }
}

fn insert_setting(settings: &mut Value, path: &str, value: Value) {
    let (parent, key) = path.rsplit_once('/').unwrap();
    let mut target = settings;
    for scope in parent.split('/').skip(1) {
        let Some(object) = target.as_object_mut() else {
            return;
        };
        target = object.entry(scope).or_insert_with(|| json!({}));
    }
    if let Some(object) = target.as_object_mut() {
        object.entry(key).or_insert(value);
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
