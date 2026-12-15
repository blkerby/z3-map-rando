use anyhow::{Context, Result};
use retiling_catalog::graphics::TileFingerprintIndex;
use retiling_catalog::{RetilingCatalog, TileGraphic, encode_catalog};
use std::{
    fs,
    io::{BufWriter, Write},
    path::Path,
};

/// Compile ALTTPRetiling using the vanilla fingerprint index and write the catalog.
pub fn build_catalog(
    retiling_project: &Path,
    output_catalog: &Path,
    tile_fingerprints: &Path,
    compression_level: i32,
) -> Result<()> {
    let fingerprint_bytes = fs::read(tile_fingerprints)
        .with_context(|| format!("failed to read {}", tile_fingerprints.display()))?;
    let index: TileFingerprintIndex = serde_json::from_slice(&fingerprint_bytes)
        .with_context(|| format!("failed to parse {}", tile_fingerprints.display()))?;
    let catalog = retiling_compiler::compile_project(retiling_project, index)?;
    write_catalog(&catalog, output_catalog, compression_level)
}

fn write_catalog(
    catalog: &RetilingCatalog,
    output_catalog: &Path,
    compression_level: i32,
) -> Result<()> {
    let mut output = BufWriter::new(fs::File::create(output_catalog)?);
    encode_catalog(catalog, &mut output, compression_level)?;
    output.flush()?;
    let bytes_len = output.get_ref().metadata()?.len();
    let mut vanilla_graphics = 0;
    let mut custom_graphics = 0;
    for palette in catalog.palettes.values() {
        for tile in &palette.tiles {
            match tile.graphic {
                TileGraphic::Vanilla(_) => vanilla_graphics += 1,
                TileGraphic::Custom { .. } => custom_graphics += 1,
            }
        }
        for group in &palette.animated_tile_groups {
            for frame in &group.frames {
                for graphic in frame {
                    match graphic {
                        TileGraphic::Vanilla(_) => vanilla_graphics += 1,
                        TileGraphic::Custom { .. } => custom_graphics += 1,
                    }
                }
            }
        }
    }
    let mut theme_count = 0;
    for area in catalog.areas.values() {
        theme_count += area.themes.len();
    }
    eprintln!(
        "Wrote retiling catalog to {} ({} bytes)\n  {} palettes, {} areas, {theme_count} area themes, {vanilla_graphics} vanilla references, {custom_graphics} custom graphics",
        output_catalog.display(),
        bytes_len,
        catalog.palettes.len(),
        catalog.areas.len(),
    );
    Ok(())
}
