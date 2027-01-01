//! Check writes against the ROM map in `patches/rom_map`. Only tests use this. They read the map when they run.

use crate::{Patcher, PcAddr};
use anyhow::{Result, bail};
use common_types::SnesAddr;
use serde::Deserialize;
use std::{fs, path::Path, sync::LazyLock};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    start: String,
    end: String,
    writers: Vec<String>,
    #[serde(rename = "description")]
    _description: Option<String>,
}

// Half-open PC ranges are contiguous even when a single write crosses LoROM banks.
static RANGES: LazyLock<Vec<(u32, u32, Vec<String>)>> = LazyLock::new(read_ranges);

fn read_ranges() -> Vec<(u32, u32, Vec<String>)> {
    let directory = Path::new("patches/rom_map");
    let mut paths = Vec::new();
    for file in fs::read_dir(directory).unwrap() {
        paths.push(file.unwrap().path());
    }
    paths.sort();

    let mut ranges = Vec::new();
    let mut next = 0;
    for path in paths {
        let entries: Vec<Entry> = serde_json::from_slice(&fs::read(&path).unwrap())
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        for entry in entries {
            let parse = |address: &str| {
                let value = address
                    .strip_prefix('$')
                    .and_then(|s| u32::from_str_radix(s, 16).ok())
                    .unwrap_or_else(|| panic!("{}: invalid address {address}", path.display()));
                let snes = SnesAddr(value);
                assert!(
                    address.len() == 7
                        && value & 0x808000 == 0x808000
                        && path == directory.join(format!("bank_{:02X}.json", snes.get_bank())),
                    "{}: invalid bank or LoROM address {address}",
                    path.display()
                );
                snes.to_pc().0
            };
            let start = parse(&entry.start);
            let end = parse(&entry.end);
            assert!(
                next <= start && start <= end,
                "{}: invalid, overlapping or unsorted range {}-{}",
                path.display(),
                entry.start,
                entry.end
            );
            next = end + 1;
            for writer in &entry.writers {
                if writer.ends_with(".asm") {
                    assert!(
                        Path::new("patches/src").join(writer).is_file(),
                        "{}: unknown patch {writer}",
                        path.display()
                    );
                }
            }
            if !entry.writers.is_empty() {
                ranges.push((start, next, entry.writers));
            }
        }
    }
    ranges
}

impl Patcher {
    /// Check the queued writes before applying them to the FastROM base.
    pub fn check_rom_map(&self) -> Result<()> {
        let mut writers = Vec::new();
        for name in &self.contexts {
            writers.push(if let Some(stem) = name.strip_suffix(".ips") {
                format!("{stem}.asm")
            } else {
                name.clone()
            });
        }
        for (&address, (id, bytes)) in &self.patches {
            check_write(&writers[*id as usize], address, bytes.len())?;
        }
        Ok(())
    }
}

pub(super) fn check_write(writer: &str, address: PcAddr, len: usize) -> Result<()> {
    let mut pos = address.0;
    let end = pos + len as u32;
    let mut index = RANGES.partition_point(|(_, stop, _)| *stop <= pos);
    while pos < end {
        let allowed = match RANGES.get(index) {
            Some((start, stop, writers)) if *start <= pos => {
                if writers.iter().any(|allowed| allowed == writer) {
                    pos = *stop;
                    index += 1;
                    continue;
                }
                writers.as_slice()
            }
            _ => &[],
        };
        bail!(
            "ROM map: {writer} writes ${:06X}-${:06X}, unauthorized at ${:06X} (allowed writers: {allowed:?})",
            address.to_snes().0,
            PcAddr(end - 1).to_snes().0,
            PcAddr(pos).to_snes().0
        );
    }
    Ok(())
}
