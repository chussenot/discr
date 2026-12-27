//! The disk's directory.
//!
//! 32-byte big-endian records from byte offset `0x200` (track 0, sector 2),
//! one per file, ended by the first record whose first byte is not
//! ASCII-graphic (there is no entry count on disk):
//!
//! ```text
//! +0x00  char name[14]   ASCII, NUL-padded (8.3 names)
//! +0x0E  u8   pad
//! +0x0F  u8   flag        0 = LAUNCHER.HA, DISC.ALL, *.NSQ; 1 = everything else
//! +0x10  u16  start_track
//! +0x12  u16  start_sector   (1-based)
//! +0x14  u16  sector_count
//! +0x16  u32  byte_size
//! +0x1A  u8   pad[6]
//! ```
//!
//! Declared offset of a file: `((start_track * 10) + (start_sector - 1)) * 512`.
//!
//! Files are not disjoint: `DISC.ALL`'s declared span contains `PROGRAM.HA`'s
//! (`docs/loriciel-formats.md` §6). That is not an error.

use std::fmt;

/// Byte offset of the directory's first record.
pub const DIR_OFFSET: usize = 0x200;
/// Size of one directory record.
pub const RECORD_SIZE: usize = 32;
/// Bytes per sector.
pub const SECTOR_SIZE: usize = 512;
/// Sectors per logical track.
const SECTORS_PER_TRACK: usize = 10;
/// Distance from a flag-1 file's declared offset to its true contents: 790
/// sectors (`reports/part14-containers.md`). Specific to the `DSC` image.
pub const TRUE_OFFSET_DELTA: usize = 790 * SECTOR_SIZE;

/// One directory record.
#[derive(Debug, Clone)]
pub struct DirEntry {
    pub name: String,
    pub flag: u8,
    pub start_track: u16,
    pub start_sector: u16,
    pub sector_count: u16,
    pub byte_size: u32,
}

impl DirEntry {
    /// The position the record declares. For a flag-1 file these are not the
    /// bytes the game loads; see [`Self::true_offset`].
    pub fn declared_offset(&self) -> usize {
        (usize::from(self.start_track) * SECTORS_PER_TRACK + usize::from(self.start_sector) - 1)
            * SECTOR_SIZE
    }

    /// Exclusive end of the declared span.
    pub fn declared_end(&self) -> usize {
        self.declared_offset() + self.byte_size as usize
    }

    /// Where the file's contents are: the declared offset for flag 0,
    /// [`TRUE_OFFSET_DELTA`] further for flag 1, unknown for any other flag.
    pub fn true_offset(&self) -> Option<usize> {
        match self.flag {
            0 => Some(self.declared_offset()),
            1 => Some(self.declared_offset() + TRUE_OFFSET_DELTA),
            _ => None,
        }
    }
}

/// A malformed directory record, with its index.
#[derive(Debug)]
pub enum DirError {
    /// `byte_size` exceeds what `sector_count * 512` allocates.
    OversizedByteSize {
        index: usize,
        name: String,
        byte_size: u32,
        allocated: u32,
    },
    /// The declared span runs past the end of the image.
    SpanBeyondFile {
        index: usize,
        name: String,
        start: usize,
        end: usize,
        file_len: usize,
    },
    /// `start_sector` is 0, but sectors are 1-based.
    ZeroStartSector { index: usize, name: String },
    /// The name field has non-zero bytes after its first NUL.
    DirtyNamePadding { index: usize, raw: [u8; 14] },
}

impl fmt::Display for DirError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DirError::OversizedByteSize {
                index,
                name,
                byte_size,
                allocated,
            } => write!(
                f,
                "record {index} ({name:?}): byte_size {byte_size} exceeds its \
                 sector allocation of {allocated} bytes"
            ),
            DirError::SpanBeyondFile {
                index,
                name,
                start,
                end,
                file_len,
            } => write!(
                f,
                "record {index} ({name:?}): span 0x{start:x}..0x{end:x} runs past \
                 the end of the image (0x{file_len:x} bytes)"
            ),
            DirError::ZeroStartSector { index, name } => write!(
                f,
                "record {index} ({name:?}): start_sector is 0, but sectors are 1-based"
            ),
            DirError::DirtyNamePadding { index, raw } => write!(
                f,
                "record {index}: name field {raw:02x?} has non-zero bytes after its \
                 NUL terminator"
            ),
        }
    }
}

impl std::error::Error for DirError {}

/// Parse the directory at [`DIR_OFFSET`], stopping at the first record whose
/// first byte is not ASCII-graphic. Returns the first [`DirError`] found.
pub fn parse_directory(data: &[u8]) -> Result<Vec<DirEntry>, DirError> {
    let mut entries = Vec::new();
    let records = data.get(DIR_OFFSET..).unwrap_or_default();
    for (index, raw) in records.as_chunks::<RECORD_SIZE>().0.iter().enumerate() {
        if !raw[0].is_ascii_graphic() {
            break;
        }

        let name_bytes: [u8; 14] = raw[0..14].try_into().expect("slice of len 14");
        let name_end = name_bytes.iter().position(|&b| b == 0).unwrap_or(14);
        if name_bytes[name_end..].iter().any(|&b| b != 0) {
            return Err(DirError::DirtyNamePadding {
                index,
                raw: name_bytes,
            });
        }
        let name = String::from_utf8_lossy(&name_bytes[..name_end]).into_owned();

        let entry = DirEntry {
            name,
            flag: raw[15],
            start_track: u16::from_be_bytes([raw[16], raw[17]]),
            start_sector: u16::from_be_bytes([raw[18], raw[19]]),
            sector_count: u16::from_be_bytes([raw[20], raw[21]]),
            byte_size: u32::from_be_bytes([raw[22], raw[23], raw[24], raw[25]]),
        };

        if entry.start_sector == 0 {
            return Err(DirError::ZeroStartSector {
                index,
                name: entry.name,
            });
        }

        let allocated = u32::from(entry.sector_count) * SECTOR_SIZE as u32;
        if entry.byte_size > allocated {
            return Err(DirError::OversizedByteSize {
                index,
                name: entry.name,
                byte_size: entry.byte_size,
                allocated,
            });
        }

        if entry.declared_end() > data.len() {
            return Err(DirError::SpanBeyondFile {
                index,
                start: entry.declared_offset(),
                end: entry.declared_end(),
                name: entry.name,
                file_len: data.len(),
            });
        }

        entries.push(entry);
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(sector_count: u16, byte_size: u32) -> Vec<u8> {
        let mut data = vec![0u8; DIR_OFFSET + RECORD_SIZE];
        let rec = &mut data[DIR_OFFSET..];
        rec[0..7].copy_from_slice(b"BAD.DAT");
        rec[16..18].copy_from_slice(&1u16.to_be_bytes()); // start_track
        rec[18..20].copy_from_slice(&1u16.to_be_bytes()); // start_sector
        rec[20..22].copy_from_slice(&sector_count.to_be_bytes());
        rec[22..26].copy_from_slice(&byte_size.to_be_bytes());
        data
    }

    #[test]
    fn oversized_byte_size_is_an_error() {
        match parse_directory(&record(1, 1000)) {
            Err(DirError::OversizedByteSize { index: 0, .. }) => {}
            other => panic!("expected OversizedByteSize at index 0, got {other:?}"),
        }
    }

    #[test]
    fn span_beyond_file_is_an_error() {
        match parse_directory(&record(2, 900)) {
            Err(DirError::SpanBeyondFile { index: 0, .. }) => {}
            other => panic!("expected SpanBeyondFile at index 0, got {other:?}"),
        }
    }
}
