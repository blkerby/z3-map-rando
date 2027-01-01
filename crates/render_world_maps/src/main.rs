use anyhow::{Context, Result};
use clap::Parser;
use generator::map::{MapPool, build_vanilla_rooms, select_borders};
use patcher::{import::Importer, retiling::compile_world_map};
use rand::{SeedableRng, rngs::StdRng};
use retiling_catalog::RetilingCatalog;
use seed_data::WorldLayout;
use std::{
    env,
    fs::{self, File},
    path::{Path, PathBuf},
};

#[derive(Parser)]
#[command(about = "Render vanilla and randomized overworld maps")]
struct Args {
    /// Unheadered Japanese 1.0 vanilla ROM, used only to read graphics.
    #[arg(long)]
    rom: PathBuf,
    #[arg(long, default_value = "desert")]
    theme: String,
    /// Number of random layouts, in addition to the vanilla layout; 0 renders only vanilla.
    #[arg(long, default_value_t = 10)]
    count: usize,
    /// Render both Light and Dark World maps. By default, render only Light World maps.
    #[arg(long)]
    both_worlds: bool,
    /// Numeric RNG seed; chooses randomly when omitted.
    #[arg(long)]
    rng: Option<u64>,
    #[arg(long, default_value = "build/world-maps")]
    output_dir: PathBuf,
    #[arg(long)]
    retiling_catalog: Option<PathBuf>,
    #[arg(long)]
    logic_catalog: Option<PathBuf>,
    #[arg(long)]
    map_pool: Option<PathBuf>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    // Bazel puts the default inputs beside the binary.
    let inputs = env::current_exe()?.with_extension("runfiles").join("_main");
    let retiling_path = args
        .retiling_catalog
        .unwrap_or_else(|| inputs.join("tools/catalogs/retiling_catalog.bin"));
    let logic_path = args
        .logic_catalog
        .unwrap_or_else(|| inputs.join("tools/catalogs/logic_catalog.bin"));
    let map_pool_path = args
        .map_pool
        .unwrap_or_else(|| inputs.join("maps/map_pool.bin"));
    let rom = fs::read(&args.rom).with_context(|| format!("reading ROM {}", args.rom.display()))?;
    patcher::verify_vanilla_rom(&rom)?;
    let importer = Importer::new(rom)?;
    let catalog = retiling_catalog::decode_catalog(
        File::open(&retiling_path)
            .with_context(|| format!("opening {}", retiling_path.display()))?,
    )?;
    let logic = logic_catalog::decode_catalog(
        File::open(&logic_path).with_context(|| format!("opening {}", logic_path.display()))?,
    )?;
    let mut layout = WorldLayout {
        vanilla: true,
        rooms: build_vanilla_rooms(&logic, &args.theme),
        borders: Vec::new(),
    };
    fs::create_dir_all(&args.output_dir)?;
    write_maps(
        &catalog,
        &importer,
        &layout,
        &args.output_dir,
        "vanilla",
        args.both_worlds,
    )?;
    if args.count == 0 {
        return Ok(());
    }

    let pool_bytes = fs::read(&map_pool_path)
        .with_context(|| format!("reading map pool {}", map_pool_path.display()))?;
    let pool = MapPool::decode(&pool_bytes, &logic)?;
    let numeric_seed = args.rng.unwrap_or_else(rand::random);
    eprintln!("RNG seed: {numeric_seed}");
    let mut rng = StdRng::seed_from_u64(numeric_seed);
    layout.vanilla = false;
    for index in 1..=args.count {
        layout.rooms = pool.select_rooms(&logic, &args.theme, &mut rng)?;
        select_borders(&logic, &mut layout, &mut rng)?;
        write_maps(
            &catalog,
            &importer,
            &layout,
            &args.output_dir,
            &format!("random-{index:04}"),
            args.both_worlds,
        )?;
    }
    Ok(())
}

fn write_maps(
    catalog: &RetilingCatalog,
    importer: &Importer,
    layout: &WorldLayout,
    output_dir: &Path,
    name: &str,
    both_worlds: bool,
) -> Result<()> {
    let map = compile_world_map(catalog, importer, layout, both_worlds)?;
    for (png, suffix) in map.encode_pngs(0)?.iter().zip(["light", "dark"]) {
        let path = output_dir.join(format!("{name}-{suffix}.png"));
        fs::write(&path, png)?;
        eprintln!("Wrote {}", path.display());
    }
    Ok(())
}
