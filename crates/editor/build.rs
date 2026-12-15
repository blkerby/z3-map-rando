use catalog_builder::{cache::CatalogCache, config::BuildConfig};
use std::path::Path;

/// Update the catalogs that the editor bundles for launching the game, from the same
/// `catalog-build.toml` as the CLI.
fn main() -> anyhow::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let mut config = BuildConfig::read_config(root)?;
    config.resolve_paths(root);
    println!(
        "cargo:rerun-if-changed={}",
        root.join("catalog-build.toml").display()
    );
    println!(
        "cargo:rustc-env=Z3_TILE_FINGERPRINTS={}",
        config.tile_fingerprints.display()
    );
    let output_directory = config.output_directory.clone();
    let cache = CatalogCache::open_cache(config)?;
    for path in cache.collect_input_paths()? {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    cache.update_patches()?;
    cache.update_presets()?;
    for (name, filename) in [
        ("Z3_PATCH_CATALOG", "patch_catalog.bin"),
        ("Z3_PRESET_CATALOG", "preset_catalog.bin"),
    ] {
        println!(
            "cargo:rustc-env={name}={}",
            output_directory.join(filename).display()
        );
    }
    Ok(())
}
