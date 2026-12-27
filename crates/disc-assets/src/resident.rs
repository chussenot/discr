//! The game's memory as it is once loaded: the program's segments and every
//! asset the original holds whole during a match, at its ST address. Decoders
//! that address by ST address (frame blocks, animation cells, pixel pointers)
//! read this buffer.
//!
//! The addresses are a fixed table of where each file was found, byte for
//! byte, in the RAM of a running match (`seeds/match_challenge.seed`); this is
//! not an emulation of the original loader.
//!
//! This is the memory **as loaded**, before the game runs. The running game
//! writes into it. In particular the match setup code (`$cd54`, `$ce3c`)
//! copies the eight hit-box bytes (`+$0C..+$13`) of each of player 1's frame
//! blocks (from `$161e`) over the opponent's (`$3032..$42EE`), so the
//! opponent's hit boxes here are the file's, not the ones a match plays with.

use crate::{AssetError, DiskImage, parse_program};

/// Size of the buffer: the 1 MB of the machine the game runs on.
pub const RESIDENT_SIZE: usize = 1 << 20;

/// The program file.
pub const PROGRAM: &str = "PROGRAM.HA";

/// Each asset the original holds whole during a match, and its ST address.
pub const ASSET_ADDRESSES: [(&str, u32); 19] = [
    ("DALLES01.DAT", 0x1D41C),
    ("PLAYER01.DAT", 0x24FCC),
    ("ENEMY01.DAT", 0x4A2F4),
    ("CONVERTX.DAT", 0x59952),
    ("CONVERTY.DAT", 0x5B252),
    ("DISC01.DAT", 0x5BED2),
    ("IMPACT01.DAT", 0x5D9D2),
    ("BONUS01.DAT", 0x61692),
    ("CHUTE.SPL", 0x63312),
    ("DESDALLE.SPL", 0x64D08),
    ("IMPACT.SPL", 0x6664C),
    ("LAUNCH.SPL", 0x66F16),
    ("PARADE.SPL", 0x68272),
    ("VICTOIRE.SPL", 0x689CA),
    ("MORT.SPL", 0x80000),
    ("GONG.SPL", 0x82710),
    ("TOUCHDEF.SPL", 0x861A8),
    ("DIC13.SPL", 0x87530),
    ("VITRE15K.SPL", 0x89C40),
];

/// The ST address of `name`, if it is one of [`ASSET_ADDRESSES`].
pub fn asset_address(name: &str) -> Option<u32> {
    ASSET_ADDRESSES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|&(_, a)| a)
}

fn region<'a>(
    memory: &'a mut [u8],
    name: &str,
    address: u32,
    len: usize,
) -> Result<&'a mut [u8], AssetError> {
    let start = address as usize;
    start
        .checked_add(len)
        .and_then(|end| memory.get_mut(start..end))
        .ok_or_else(|| AssetError::OutsideMemory {
            name: name.into(),
            address,
            len,
        })
}

impl DiskImage {
    /// Build [`RESIDENT_SIZE`] bytes of ST memory from address 0: the
    /// segments of [`PROGRAM`] in file order, then the assets over them (the
    /// sprite and tile files land inside the program's zero-filled area).
    /// Everything else is zero.
    pub fn resident_image(&self) -> Result<Vec<u8>, AssetError> {
        let mut memory = vec![0; RESIDENT_SIZE];
        let program = self.file(PROGRAM)?;
        let segments = parse_program(&program).map_err(|source| AssetError::Program {
            name: PROGRAM.into(),
            source,
        })?;
        for s in segments {
            let dest = region(&mut memory, PROGRAM, s.address, s.len as usize)?;
            match s.data {
                Some(data) => dest.copy_from_slice(data),
                None => dest.fill(0),
            }
        }
        for (name, address) in ASSET_ADDRESSES {
            let data = self.file(name)?;
            region(&mut memory, name, address, data.len())?.copy_from_slice(&data);
        }
        Ok(memory)
    }
}
