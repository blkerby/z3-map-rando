//! Migration of identifiers saved in generation results to their current names (see
//! `docs/reference/data-formats/seed-data.md#versioning-and-migration`).

/// Retired border variant names and their replacements, oldest first. Add new ones at the end.
/// `SeedData::read` applies each entry in order, so a name renamed again later reaches its
/// current form. A retired name is never reused.
pub const RENAMED_EDGE_VARIANTS: &[(&str, &str)] = &[
    ("horizonal-water-land", "horizontal-water-land"),
    ("horizonal-water-land_v2", "horizontal-water-land-v2"),
    ("horizonal-water-land_v3", "horizontal-water-land-v3"),
    ("vertical-water-land_v2", "vertical-water-land-v2"),
];
