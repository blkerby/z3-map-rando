use anyhow::Result;
use catalog_builder::{cache::CatalogCache, config::BuildConfig, version::write_version};
use clap::{Parser, Subcommand};
use std::path::Path;

#[derive(Parser)]
#[command(about = "Build randomizer catalogs from source data")]
struct Args {
    /// Fail the logic catalog build if any strat is missing an ID.
    #[arg(long, global = true)]
    strict_strat_ids: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Write only the project version.
    Version,
    /// Build the logic catalog from z3-json-data.
    Logic,
    /// Build a retiling catalog from ALTTPRetiling.
    Retiling,
    /// Build the Link sprite catalog and the frontend's sprite files from z3-sprites.
    LinkSprites,
    /// Build the patch catalog from ASM and z3-json-data.
    Patches,
    /// Build the preset catalog from the preset files and difficulty data.
    Presets,
    /// Update all five catalogs and the Logic page data, reusing unchanged outputs.
    All,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let mut config = BuildConfig::read_config(root)?;
    config.resolve_paths(root);
    let output_directory = config.output_directory.clone();
    let mut cache = CatalogCache::open_cache(config)?;
    cache.strict_strat_ids = args.strict_strat_ids;
    write_version(root, &output_directory)?;
    match args.command {
        Command::Version => {}
        Command::Logic => cache.update_logic()?,
        Command::Retiling => cache.update_retiling()?,
        Command::LinkSprites => cache.update_link_sprites()?,
        Command::Patches => cache.update_patches()?,
        Command::Presets => cache.update_presets()?,
        Command::All => cache.update_all()?,
    }
    Ok(())
}
