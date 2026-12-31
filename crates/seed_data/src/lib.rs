//! Settings and saved seed data shared by generation and patching.

pub mod layout;
pub mod output;
pub mod seed_migration;
pub mod settings;
pub mod settings_document;
pub mod settings_migration;
pub mod settings_processing;

pub use layout::{OverworldRoomPlacement, WorldLayout};
pub use output::{BorderSide, ItemPlacement, MapBorder, RoomData, SeedData, SeedMetadata};
pub use settings::{
    ButtonBindings, CustomizationSettings, DungeonItemPlacement, DungeonItemSettings,
    EndgameSettings, FaceButton, FortuneTellerSettings, GenerationSettings, GridActivation,
    HeartBeep, HintLocation, InsufficientPoolItems, ItemPoolSettings, ItemProgressionSettings,
    ItemSelectionSettings, KeyDropSetting, KeyRestriction, MapConnectednessSetting,
    MapLayoutSetting, MenuSpeedSettings, MessageBoxSettings, Quickswap, SkillSettings,
    StartingBoomerang, StartingBottle, StartingBow, StartingEquipment, StartingGlove, StartingMail,
    StartingMaps, StartingOcarina, StartingResources, StartingShield, StartingState, StartingSword,
};
pub use settings_document::{
    CustomizationPreset, EndgamePreset, FortuneTellerPreset, ItemPoolPreset, ItemProgressionPreset,
    Preset, ResolvedGenerationSettings, RootPreset, ScopePreset, SettingsDocument, SkillPreset,
    StartingStatePreset,
};
pub use settings_processing::{
    SettingsContext, SettingsErrors, SettingsIssue, SettingsMode, SettingsReport,
};
