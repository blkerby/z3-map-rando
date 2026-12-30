use crate::{
    CustomizationSettings, EndgameSettings, FortuneTellerSettings, GenerationSettings,
    ItemPoolSettings, ItemProgressionSettings, SkillSettings, StartingState,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Sparse, public settings: built-in selections and explicit tweaks, without user preset metadata.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SettingsDocument {
    /// The randomizer version whose settings representation the document follows. Every writer
    /// sets it; documents written before it existed lack it.
    #[serde(default)]
    pub randomizer_version: Option<String>,
    pub preset: String,
    #[serde(flatten)]
    pub tweaks: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RootPreset {
    pub id: String,
    pub label: String,
    pub skill_preset: String,
    pub item_pool_preset: String,
    pub starting_state_preset: String,
    pub fortune_teller_preset: String,
    pub dungeon_items_preset: String,
    pub endgame_preset: String,
    pub item_progression_preset: String,
    pub settings: GenerationSettings,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SkillPreset {
    pub id: String,
    pub label: String,
    pub settings: SkillSettings,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemPoolPreset {
    pub id: String,
    pub label: String,
    pub settings: ItemPoolSettings,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StartingStatePreset {
    pub id: String,
    pub label: String,
    pub settings: StartingState,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FortuneTellerPreset {
    pub id: String,
    pub label: String,
    pub settings: FortuneTellerSettings,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EndgamePreset {
    pub id: String,
    pub label: String,
    pub settings: EndgameSettings,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemProgressionPreset {
    pub id: String,
    pub label: String,
    pub settings: ItemProgressionSettings,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ScopePreset<T> {
    pub id: String,
    pub label: String,
    pub settings: T,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CustomizationPreset {
    pub menu_speed_preset: String,
    pub item_selection_preset: String,
    pub message_boxes_preset: String,
    pub id: String,
    pub label: String,
    pub settings: CustomizationSettings,
}

/// A built-in preset, identified within its scope.
pub trait Preset {
    fn id(&self) -> &str;
}

impl Preset for RootPreset {
    fn id(&self) -> &str {
        &self.id
    }
}

impl Preset for SkillPreset {
    fn id(&self) -> &str {
        &self.id
    }
}

impl Preset for ItemPoolPreset {
    fn id(&self) -> &str {
        &self.id
    }
}

impl Preset for StartingStatePreset {
    fn id(&self) -> &str {
        &self.id
    }
}

impl Preset for FortuneTellerPreset {
    fn id(&self) -> &str {
        &self.id
    }
}

impl Preset for EndgamePreset {
    fn id(&self) -> &str {
        &self.id
    }
}

impl Preset for ItemProgressionPreset {
    fn id(&self) -> &str {
        &self.id
    }
}

impl<T> Preset for ScopePreset<T> {
    fn id(&self) -> &str {
        &self.id
    }
}

impl Preset for CustomizationPreset {
    fn id(&self) -> &str {
        &self.id
    }
}

pub struct ResolvedGenerationSettings {
    pub values: GenerationSettings,
    pub document: SettingsDocument,
}
