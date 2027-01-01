//! Build the Logic page data. Bazel runs this with paths relative to the action's directory.

use anyhow::{Result, bail};
use std::{env, path::Path};

fn main() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [logic_catalog, preset_catalog, output] = args.as_slice() else {
        bail!("expected logic catalog, preset catalog and output");
    };
    logic_page_data::build_logic_data(
        Path::new(logic_catalog),
        Path::new(preset_catalog),
        Path::new(output),
    )
}
