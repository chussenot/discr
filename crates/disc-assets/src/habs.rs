//! The segment list of `PROGRAM.HA`, the game's program file.
//!
//! All fields big-endian:
//!
//! ```text
//! +0x00  char magic[4]   "HABS"
//! +0x04  u8   [12]       not read
//! +0x10  u32  count      number of segments
//! +0x14  segments, each:
//!        u32  length     bit 31 set: zero fill, no data follows
//!        u32  address    destination in ST memory
//!        u8   data[length]
//! ```
//!
//! The list ends exactly at the end of the file.

use std::fmt;

/// First four bytes of the program file.
pub const MAGIC: &[u8; 4] = b"HABS";
const COUNT_AT: usize = 0x10;
const SEGMENTS_AT: usize = 0x14;
const ZERO_FILL: u32 = 1 << 31;

/// One segment: `len` bytes at `address`.
#[derive(Debug, Clone, Copy)]
pub struct Segment<'a> {
    pub address: u32,
    pub len: u32,
    /// The segment's bytes, or `None` for a zero fill.
    pub data: Option<&'a [u8]>,
}

/// A program file that is not a well-formed segment list.
#[derive(Debug)]
pub enum ProgramError {
    /// No `HABS` magic.
    BadMagic,
    /// The file ends inside the header or inside segment `segment`.
    Truncated { segment: Option<u32> },
    /// Bytes remain after the last segment.
    TrailingBytes { extra: usize },
}

impl fmt::Display for ProgramError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic => write!(f, "no HABS header"),
            Self::Truncated { segment: None } => write!(f, "cut short in the header"),
            Self::Truncated { segment: Some(n) } => write!(f, "cut short in segment {n}"),
            Self::TrailingBytes { extra } => write!(f, "{extra} bytes after the last segment"),
        }
    }
}

impl std::error::Error for ProgramError {}

fn be32(data: &[u8], at: usize) -> Option<u32> {
    let b = data.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes(b.try_into().ok()?))
}

/// Split a program file into its segments, in file order.
pub fn parse_program(data: &[u8]) -> Result<Vec<Segment<'_>>, ProgramError> {
    if !data.starts_with(MAGIC) {
        return Err(ProgramError::BadMagic);
    }
    let count = be32(data, COUNT_AT).ok_or(ProgramError::Truncated { segment: None })?;
    let mut at = SEGMENTS_AT;
    let mut segments = Vec::new();
    for n in 0..count {
        let cut = || ProgramError::Truncated { segment: Some(n) };
        let length = be32(data, at).ok_or_else(cut)?;
        let address = be32(data, at + 4).ok_or_else(cut)?;
        at += 8;
        let len = length & !ZERO_FILL;
        let bytes = if length & ZERO_FILL != 0 {
            None
        } else {
            let end = at.checked_add(len as usize).ok_or_else(cut)?;
            let bytes = data.get(at..end).ok_or_else(cut)?;
            at = end;
            Some(bytes)
        };
        segments.push(Segment {
            address,
            len,
            data: bytes,
        });
    }
    if at != data.len() {
        return Err(ProgramError::TrailingBytes {
            extra: data.len() - at,
        });
    }
    Ok(segments)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up program: two bytes at 0x100, three zeros at 0x200.
    fn program() -> Vec<u8> {
        let mut p = MAGIC.to_vec();
        p.resize(COUNT_AT, 0);
        for word in [2u32, 2, 0x100] {
            p.extend_from_slice(&word.to_be_bytes());
        }
        p.extend_from_slice(&[0xaa, 0xbb]);
        for word in [ZERO_FILL | 3, 0x200] {
            p.extend_from_slice(&word.to_be_bytes());
        }
        p
    }

    #[test]
    fn data_and_zero_fill_segments() {
        let p = program();
        let s = parse_program(&p).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].address, s[0].len), (0x100, 2));
        assert_eq!(s[0].data, Some(&[0xaa, 0xbb][..]));
        assert_eq!((s[1].address, s[1].len, s[1].data), (0x200, 3, None));
    }

    #[test]
    fn the_list_must_consume_the_file_exactly() {
        let mut p = program();
        p.push(0);
        assert!(matches!(
            parse_program(&p),
            Err(ProgramError::TrailingBytes { extra: 1 })
        ));
        for len in MAGIC.len()..program().len() {
            assert!(
                matches!(
                    parse_program(&program()[..len]),
                    Err(ProgramError::Truncated { .. })
                ),
                "cut to {len}"
            );
        }
        assert!(matches!(
            parse_program(b"Ice!"),
            Err(ProgramError::BadMagic)
        ));
    }
}
