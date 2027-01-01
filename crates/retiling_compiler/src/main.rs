//! Build the retiling catalog. Bazel runs this with paths relative to the action's directory.

use anyhow::{Result, bail};
use std::{env, path::Path};

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [project, tile_fingerprints, compression_level, output] = args.as_slice() else {
        bail!("expected a retiling project, tile fingerprints, compression level and output");
    };
    retiling_compiler::catalog::build_catalog(
        Path::new(project),
        Path::new(output),
        Path::new(tile_fingerprints),
        compression_level.parse()?,
    )
}
