//! The catalog of curated Link sprites.

use crate::LinkSprite;
use anyhow::{Result, ensure};
use std::collections::BTreeMap;
use std::io::{BufReader, BufWriter, Read, Write};

const CATALOG_MAGIC: [u8; 8] = *b"Z3SPRITE";
const CATALOG_CONFIG: bincode_next::config::Configuration = bincode_next::config::standard();

/// Curated sprites by ID.
pub type LinkSpriteCatalog = BTreeMap<String, LinkSprite>;

/// Write the uncompressed envelope followed by a Zstd-compressed bincode payload.
pub fn encode_catalog(
    catalog: &LinkSpriteCatalog,
    mut writer: impl Write,
    compression_level: i32,
) -> Result<()> {
    writer.write_all(&CATALOG_MAGIC)?;
    let mut encoder = zstd::stream::write::Encoder::new(writer, compression_level)?;
    {
        let mut buffered = BufWriter::new(&mut encoder);
        bincode_next::serde::encode_into_std_write(catalog, &mut buffered, CATALOG_CONFIG)?;
        buffered.flush()?;
    }
    encoder.finish()?;
    Ok(())
}

/// Check the envelope, then stream the compressed payload into the catalog.
pub fn decode_catalog(mut reader: impl Read) -> Result<LinkSpriteCatalog> {
    let mut magic = [0; 8];
    reader.read_exact(&mut magic)?;
    ensure!(
        magic == CATALOG_MAGIC,
        "invalid Link sprite catalog magic bytes"
    );
    let decoder = zstd::stream::read::Decoder::new(reader)?;
    let mut buffered = BufReader::new(decoder);
    let catalog = bincode_next::serde::decode_from_std_read(&mut buffered, CATALOG_CONFIG)?;
    Ok(catalog)
}
