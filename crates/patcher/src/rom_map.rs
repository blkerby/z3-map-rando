use crate::{Patcher, PcAddr};
use anyhow::{Result, bail};

// Half-open PC ranges are contiguous even when a single write crosses LoROM banks.
static RANGES: &[(u32, u32, &[&str])] = include!(concat!(env!("OUT_DIR"), "/rom_map.rs"));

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
    let mut index = RANGES.partition_point(|&(_, stop, _)| stop <= pos);
    while pos < end {
        let allowed = match RANGES.get(index) {
            Some(&(start, stop, writers)) if start <= pos => {
                if writers.contains(&writer) {
                    pos = stop;
                    index += 1;
                    continue;
                }
                writers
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
