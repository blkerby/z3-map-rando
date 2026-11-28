use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign, Sub};

/// Byte offset in an unheadered ROM file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PcAddr(pub u32);

/// SNES bus address of ROM data in the upper half of a LoROM bank.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SnesAddr(pub u32);

impl PcAddr {
    /// Select the high-bank mirror when constructing a SNES pointer.
    pub fn to_snes(self) -> SnesAddr {
        SnesAddr(0x808000 | ((self.0 & 0x3f8000) << 1) | (self.0 & 0x7fff))
    }

    pub fn as_usize(self) -> usize {
        self.0 as usize
    }
}

impl SnesAddr {
    pub fn to_pc(self) -> PcAddr {
        assert!(self.0 & 0x8000 != 0);
        PcAddr(((self.0 & 0x7f0000) >> 1) | (self.0 & 0x7fff))
    }

    pub fn from_bank_offset(bank: u8, offset: u16) -> Self {
        Self(u32::from(bank) << 16 | u32::from(offset))
    }

    pub fn get_bank(self) -> u8 {
        (self.0 >> 16) as u8
    }

    pub fn from_le_bytes([low, high, bank]: [u8; 3]) -> Self {
        Self(u32::from_le_bytes([low, high, bank, 0]))
    }

    pub fn to_le_bytes(self) -> [u8; 3] {
        let [low, high, bank, _] = self.0.to_le_bytes();
        [low, high, bank]
    }
}

impl Add<u32> for PcAddr {
    type Output = Self;

    fn add(self, offset: u32) -> Self {
        Self(self.0 + offset)
    }
}

impl AddAssign<u32> for PcAddr {
    fn add_assign(&mut self, offset: u32) {
        self.0 += offset;
    }
}

impl Sub for PcAddr {
    type Output = u32;

    fn sub(self, base: Self) -> u32 {
        self.0 - base.0
    }
}

/// Add a bus offset within a bank. Use file offsets to span LoROM banks.
impl Add<u32> for SnesAddr {
    type Output = Self;

    fn add(self, offset: u32) -> Self {
        Self(self.0 + offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_lorom_addresses() {
        assert_eq!(SnesAddr(0x008000).to_pc(), PcAddr(0x000000));
        assert_eq!(SnesAddr(0x00ffff).to_pc(), PcAddr(0x007fff));
        assert_eq!(SnesAddr(0x018000).to_pc(), PcAddr(0x008000));
        assert_eq!(SnesAddr(0x7fffff).to_pc(), PcAddr(0x3fffff));

        assert_eq!(PcAddr(0x000000).to_snes(), SnesAddr(0x808000));
        assert_eq!(PcAddr(0x007fff).to_snes(), SnesAddr(0x80ffff));
        assert_eq!(PcAddr(0x008000).to_snes(), SnesAddr(0x818000));
        assert_eq!(PcAddr(0x3fffff).to_snes(), SnesAddr(0xffffff));
    }
}
