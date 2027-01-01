use anyhow::{Context, Result};
use patch_catalog::Ips;
use patcher::Patcher;
use std::fs;

/// Check all the assembled patches against the ROM map. The seed corpus test checks the writes from Rust.
#[test]
fn check_patches() -> Result<()> {
    let mut count = 0;
    for entry in fs::read_dir("patches")? {
        let path = entry?.path();
        if path.extension().is_none_or(|ext| ext != "ips")
            || path.file_stem().unwrap() == "fastrom_base"
        {
            continue;
        }
        // Optional patches may be mutually exclusive. Check each independently.
        let mut patcher = Patcher::default();
        patcher.use_ips(&Ips {
            name: path.file_name().unwrap().to_string_lossy().into_owned(),
            bytes: fs::read(&path)?,
        })?;
        patcher
            .check_rom_map()
            .with_context(|| format!("checking {}", path.display()))?;
        count += 1;
    }
    assert!(count > 0, "no patches");
    Ok(())
}
