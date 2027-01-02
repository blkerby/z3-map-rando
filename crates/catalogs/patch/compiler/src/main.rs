//! Build the patch catalog. Bazel runs this with paths relative to the action's directory.

use anyhow::{Result, bail};
use patch_compiler::PatchInputs;
use std::{
    env,
    path::{Path, PathBuf},
};

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [
        logic_source,
        items,
        paired_keys,
        dungeon_progress,
        dungeon_maps,
        overworld_progress,
        messages,
        symbols,
        ips @ ..,
        compression_level,
        output,
    ] = args.as_slice()
    else {
        bail!(
            "expected z3-json-data, items, paired keys, dungeon progress, dungeon maps, overworld progress, messages, symbols, IPS files, compression level and output"
        );
    };
    patch_compiler::build_catalog(
        &PatchInputs {
            logic_source: logic_source.into(),
            items: items.into(),
            paired_keys: paired_keys.into(),
            dungeon_progress: dungeon_progress.into(),
            dungeon_maps: dungeon_maps.into(),
            overworld_progress: overworld_progress.into(),
            messages: messages.into(),
            symbols: symbols.into(),
            ips: ips.iter().map(PathBuf::from).collect(),
        },
        Path::new(output),
        compression_level.parse()?,
    )
}
