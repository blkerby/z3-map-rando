//! Read the metadata of the sprite repository, z3-sprites.

use crate::z3_json_data::read_source;
use anyhow::Result;
use serde::Deserialize;
use std::{collections::BTreeMap, path::Path};

/// A sprite's metadata in the sprite repository.
#[derive(Deserialize)]
pub struct SpriteRecord {
    pub name: String,
    pub author: String,
    pub tags: Vec<String>,
}

/// Read the metadata of the sprite repository's sprites, by ID.
pub fn read_records(source: &Path) -> Result<BTreeMap<String, SpriteRecord>> {
    read_source(&source.join("sprites.json"))
}
