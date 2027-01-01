//! Build the logic catalog. Bazel runs this with paths relative to the action's directory.

use anyhow::{Result, bail};
use std::{env, path::Path};

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [
        source,
        items,
        paired_keys,
        strict_strat_ids,
        compression_level,
        output,
    ] = args.as_slice()
    else {
        bail!(
            "expected z3-json-data, items, paired keys, strict strat IDs, compression level and output"
        );
    };
    logic_compiler::build_catalog(
        Path::new(source),
        Path::new(items),
        Path::new(paired_keys),
        Path::new(output),
        compression_level.parse()?,
        strict_strat_ids.parse()?,
    )
}
