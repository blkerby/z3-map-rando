use anyhow::{Context, Result};
use link_sprite::{
    LinkSprite, PREVIEW_HEIGHT, PREVIEW_WIDTH,
    catalog::{LinkSpriteCatalog, encode_catalog},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufWriter, Write},
    path::Path,
};

/// Previews in each row of the atlas.
const ATLAS_COLUMNS: usize = 4;

/// A sprite's metadata in the sprite repository.
#[derive(Deserialize)]
pub struct SpriteRecord {
    pub name: String,
    pub author: String,
    pub tags: Vec<String>,
}

/// What the frontend shows about the sprites, written as `index.json`.
#[derive(Serialize)]
struct SpriteIndex {
    atlas_columns: usize,
    /// In the order of their previews in the atlas, by row.
    sprites: Vec<SpriteEntry>,
}

#[derive(Serialize)]
struct SpriteEntry {
    id: String,
    name: String,
    author: String,
    tags: Vec<String>,
}

/// Read the metadata of the sprite repository's sprites, by ID.
pub fn read_records(source: &Path) -> Result<BTreeMap<String, SpriteRecord>> {
    let path = source.join("sprites.json");
    serde_json::from_slice(
        &fs::read(&path).with_context(|| format!("failed to read {}", path.display()))?,
    )
    .with_context(|| format!("failed to parse {}", path.display()))
}

/// Write the catalog of all sprites, and a `link_sprites` directory beside it for the frontend:
/// `index.json`, `previews.png` with every sprite's preview, and each sprite as `<id>.zspr.zst`.
pub fn build_catalog(source: &Path, output_catalog: &Path, compression_level: i32) -> Result<()> {
    let directory = output_catalog.with_file_name("link_sprites");
    // Leave no files of sprites that are no longer in the repository.
    if directory.exists() {
        fs::remove_dir_all(&directory)?;
    }
    fs::create_dir(&directory)?;

    let records = read_records(source)?;
    let atlas_width = ATLAS_COLUMNS * PREVIEW_WIDTH;
    let atlas_height = records.len().div_ceil(ATLAS_COLUMNS) * PREVIEW_HEIGHT;
    let mut atlas = vec![0; atlas_width * atlas_height * 4];
    let mut catalog = LinkSpriteCatalog::new();
    let mut entries = Vec::new();
    for (index, (id, record)) in records.into_iter().enumerate() {
        let path = source.join("sprites").join(format!("{id}.zspr"));
        let data = fs::read(&path).with_context(|| format!("failed to read {}", path.display()))?;
        let mut sprite = LinkSprite::read_zspr(&data)
            .with_context(|| format!("failed to parse {}", path.display()))?;
        fs::write(
            directory.join(format!("{id}.zspr.zst")),
            zstd::encode_all(data.as_slice(), compression_level)?,
        )?;

        let left = index % ATLAS_COLUMNS * PREVIEW_WIDTH;
        let top = index / ATLAS_COLUMNS * PREVIEW_HEIGHT;
        for (y, row) in sprite
            .render_preview()
            .chunks(PREVIEW_WIDTH * 4)
            .enumerate()
        {
            let start = ((top + y) * atlas_width + left) * 4;
            atlas[start..start + row.len()].copy_from_slice(row);
        }

        // The repository's metadata takes precedence over the text embedded in the file.
        sprite.name = record.name.clone();
        sprite.author = record.author.clone();
        catalog.insert(id.clone(), sprite);
        entries.push(SpriteEntry {
            id,
            name: record.name,
            author: record.author,
            tags: record.tags,
        });
    }

    let sprite_count = entries.len();
    fs::write(
        directory.join("index.json"),
        serde_json::to_vec(&SpriteIndex {
            atlas_columns: ATLAS_COLUMNS,
            sprites: entries,
        })?,
    )?;
    let mut encoder = png::Encoder::new(
        BufWriter::new(fs::File::create(directory.join("previews.png"))?),
        atlas_width as u32,
        atlas_height as u32,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_compression(png::Compression::High);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&atlas)?;
    writer.finish()?;

    let mut output = BufWriter::new(fs::File::create(output_catalog)?);
    encode_catalog(&catalog, &mut output, compression_level)?;
    output.flush()?;
    eprintln!(
        "Wrote Link sprite catalog to {} ({} bytes)\n  {sprite_count} sprites",
        output_catalog.display(),
        output.get_ref().metadata()?.len(),
    );
    Ok(())
}
