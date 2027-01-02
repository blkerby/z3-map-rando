//! Build the Link sprite catalog. Bazel runs this with paths relative to the action's directory.

use anyhow::{Result, bail};
use std::{env, path::Path};

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [source, compression_level, output, directory] = args.as_slice() else {
        bail!("expected z3-sprites, compression level, catalog output and directory output");
    };
    link_sprite_compiler::build_catalog(
        Path::new(source),
        Path::new(output),
        Path::new(directory),
        compression_level.parse()?,
    )
}
