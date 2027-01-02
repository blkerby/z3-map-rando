//! Build the preset catalog and settings data. Bazel runs this with paths relative to the action's directory.

use anyhow::{Result, bail};
use preset_compiler::PresetInputs;
use std::{env, path::Path};

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [
        logic_source,
        link_sprite_source,
        presets,
        tech_data,
        notable_data,
        items,
        logic_catalog,
        compression_level,
        output,
        settings_data,
    ] = args.as_slice()
    else {
        bail!(
            "expected z3-json-data, z3-sprites, presets, tech data, notable data, items, logic catalog, compression level, catalog output and settings data output"
        );
    };
    preset_compiler::build_catalog(
        &PresetInputs {
            logic_source: logic_source.into(),
            link_sprite_source: link_sprite_source.into(),
            presets: presets.into(),
            tech_data: tech_data.into(),
            notable_data: notable_data.into(),
            items: items.into(),
            logic_catalog: logic_catalog.into(),
        },
        Path::new(output),
        Path::new(settings_data),
        compression_level.parse()?,
    )
}
