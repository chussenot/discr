//! The animations of the opening, `LORI.NSQ` and `50.NSQ`, as `LAUNCHER.HA`
//! plays them (its routine `$1048`; `docs/loriciel-formats.md` §4,
//! `reports/part14-nsq.md`). Ported from `nsq_decode_frame` of
//! `scripts/loriciel_depack.py`.
//!
//! A file is a header and a table of frames. A frame changes a bank of 8x8
//! tiles and then places tiles on the screen; bank and screen carry over from
//! one frame to the next, so frames are decoded in order. Words in the file
//! are little endian, unlike the rest of the game's data.
//!
//! The original draws into two screens and decodes every frame into both, so
//! one screen here gives what it shows.

use std::fmt;

/// First four bytes of an animation file.
pub const MAGIC: &[u8; 4] = b"NSEQ";
/// Bytes of an ST low-resolution screen.
pub const SCREEN_BYTES: usize = 32_000;

const COUNT_AT: usize = 4;
const TABLE_AT: usize = 8;
const PALETTE_BYTES: usize = 32;
const TILE_BYTES: usize = 32;
/// Every 11-bit tile index, and the tail of a 16-tile block at the last one.
const BANK_BYTES: usize = (0x800 + 16) * TILE_BYTES;
/// The screen is 40 by 25 cells of 8x8 pixels.
const COLUMNS: usize = 40;
const ROWS: usize = 25;
/// Ends a frame's list of tile placements.
const END: u16 = 0xFFFF;
/// A placement word with these bits set gives the cell to go on from.
const POSITION: u16 = 0xF800;

/// The sixteen ST colour words (`0RGB`) of a picture.
pub type Palette = [u16; 16];

/// One frame as it is shown.
#[derive(Clone, PartialEq, Eq)]
pub struct Frame {
    /// The screen: [`SCREEN_BYTES`] bytes, four interleaved bit planes.
    pub screen: Vec<u8>,
    /// The colours this frame sets, if it sets any.
    pub palette: Option<Palette>,
}

/// A file that is not a well-formed animation.
#[derive(Debug, PartialEq, Eq)]
pub enum NsqError {
    /// No `NSEQ` magic.
    BadMagic,
    /// The file ends inside frame `frame`, or inside the header.
    Truncated { frame: Option<u8> },
    /// Frame `frame` has a run of no words, or one longer than its block.
    BadRun { frame: u8 },
    /// Frame `frame` places a tile off the screen, or before giving a cell.
    BadPlacement { frame: u8 },
}

impl fmt::Display for NsqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadMagic => write!(f, "no NSEQ header"),
            Self::Truncated { frame: None } => write!(f, "cut short in the header"),
            Self::Truncated { frame: Some(n) } => write!(f, "cut short in frame {n}"),
            Self::BadRun { frame } => write!(f, "frame {frame}: a run that does not fit"),
            Self::BadPlacement { frame } => write!(f, "frame {frame}: a tile off the screen"),
        }
    }
}

impl std::error::Error for NsqError {}

/// A position in one frame's data. Running out of file is that frame's error.
struct Reader<'a> {
    data: &'a [u8],
    at: usize,
    frame: u8,
}

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], NsqError> {
        let bytes = self
            .at
            .checked_add(len)
            .and_then(|end| self.data.get(self.at..end))
            .ok_or(NsqError::Truncated {
                frame: Some(self.frame),
            })?;
        self.at += len;
        Ok(bytes)
    }

    fn word(&mut self) -> Result<u16, NsqError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
}

/// Every frame of an animation file, in order.
pub fn decode(data: &[u8]) -> Result<Vec<Frame>, NsqError> {
    if !data.starts_with(MAGIC) {
        return Err(NsqError::BadMagic);
    }
    let cut = NsqError::Truncated { frame: None };
    let count = *data.get(COUNT_AT).ok_or(cut)?;
    let mut bank = vec![0; BANK_BYTES];
    let mut screen = vec![0; SCREEN_BYTES];
    let mut frames = Vec::with_capacity(usize::from(count));
    for frame in 0..count {
        // Three bytes an entry: the high byte, then the low word reversed.
        let at = TABLE_AT + 3 * usize::from(frame);
        let entry = data
            .get(at..at + 3)
            .ok_or(NsqError::Truncated { frame: None })?;
        let offset = u32::from_be_bytes([0, entry[0], entry[2], entry[1]]) as usize;
        let palette = decode_frame(data, offset, frame, &mut bank, &mut screen)?;
        frames.push(Frame {
            screen: screen.clone(),
            palette,
        });
    }
    Ok(frames)
}

/// One call of `$1048`: the frame at `offset`, over `bank` and `screen`.
fn decode_frame(
    data: &[u8],
    offset: usize,
    frame: u8,
    bank: &mut [u8],
    screen: &mut [u8],
) -> Result<Option<Palette>, NsqError> {
    let mut list = Reader {
        data,
        at: offset,
        frame,
    };
    // A frame starting with a position word has no palette record.
    let first = list.word()?;
    list.at = offset;
    let palette = if first & POSITION == POSITION {
        None
    } else {
        Some(palette(list.take(PALETTE_BYTES)?))
    };
    // The first frame starts from a black screen (`$10a0`).
    if frame == 0 {
        screen.fill(0);
    }
    // The tiles follow the list of placements, and are loaded first.
    let mut tiles = Reader {
        data,
        at: list.at,
        frame,
    };
    let mut word = tiles.word()?;
    if word == END {
        return Ok(palette);
    }
    while word != END {
        word = tiles.word()?;
    }
    load_tiles(&mut tiles, bank)?;
    place_tiles(&mut list, bank, screen)?;
    Ok(palette)
}

/// `$10c4`-`$116c`: blocks of 1 to 16 tiles into the bank, literal or run
/// length coded, up to a zero word.
fn load_tiles(data: &mut Reader<'_>, bank: &mut [u8]) -> Result<(), NsqError> {
    let frame = data.frame;
    loop {
        let header = data.word()?;
        if header == 0 {
            return Ok(());
        }
        let tiles = usize::from(header & 0xF) + 1;
        let start = usize::from(header & 0x7FF0) * 2;
        // At most $FFE0 + 16 tiles, inside the bank.
        let block = &mut bank[start..start + tiles * TILE_BYTES];
        if header & 0x8000 == 0 {
            block.copy_from_slice(data.take(block.len())?);
            continue;
        }
        let mut at = 0;
        while at < block.len() {
            let control = data.take(1)?[0];
            let words = usize::from(control & 0x7F);
            let end = at + 2 * words;
            if words == 0 || end > block.len() {
                return Err(NsqError::BadRun { frame });
            }
            if control & 0x80 == 0 {
                let fill = data.take(2)?;
                for pair in block[at..end].as_chunks_mut::<2>().0 {
                    pair.copy_from_slice(fill);
                }
            } else {
                block[at..end].copy_from_slice(data.take(end - at)?);
            }
            at = end;
        }
    }
}

/// `$1170`-`$125c`: runs of cells, each of one tile or of consecutive tiles.
fn place_tiles(list: &mut Reader<'_>, bank: &[u8], screen: &mut [u8]) -> Result<(), NsqError> {
    let frame = list.frame;
    let bad = NsqError::BadPlacement { frame };
    let mut cell = None;
    loop {
        let mut word = list.word()?;
        if word == END {
            return Ok(());
        }
        if word & POSITION == POSITION {
            cell = Some(usize::from(word ^ POSITION));
            word = list.word()?;
        }
        let mut at = cell.ok_or(NsqError::BadPlacement { frame })?;
        let first = usize::from(word & 0x7FF);
        for n in 0..usize::from((word >> 11) & 0xF) + 1 {
            if at >= COLUMNS * ROWS {
                return Err(bad);
            }
            let tile = first + if word & 0x8000 != 0 { n } else { 0 };
            let start = tile * TILE_BYTES;
            blit(screen, at, &bank[start..start + TILE_BYTES]);
            at += 1;
        }
        cell = Some(at);
    }
}

/// `$11ca`-`$1228`: a tile is eight words of planes 0 and 1, then eight of
/// planes 2 and 3, a byte a plane and row.
fn blit(screen: &mut [u8], cell: usize, tile: &[u8]) {
    let (row, column) = (cell / COLUMNS, cell % COLUMNS);
    let corner = row * 8 * 160 + (column & !1) * 4 + (column & 1);
    for y in 0..8 {
        let at = corner + y * 160;
        screen[at] = tile[2 * y];
        screen[at + 2] = tile[2 * y + 1];
        screen[at + 4] = tile[16 + 2 * y];
        screen[at + 6] = tile[16 + 2 * y + 1];
    }
}

/// `$126a`: a 32 byte record to sixteen colour words.
fn palette(record: &[u8]) -> Palette {
    std::array::from_fn(|i| {
        let (first, second) = (record[2 * i], record[2 * i + 1]);
        // `roxr.b #2` with the second byte's low bit in X.
        let nine = u16::from(second & 1) << 8 | u16::from(first);
        let turned = (nine >> 2 | (nine & 3) << 7) & 0x1FF;
        let high = u16::from((first >> 3) & 7);
        high << 8 | (turned & 0x70) | u16::from(first & 7)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file of one frame with the placements and tile data given.
    fn file(frame: &[u8]) -> Vec<u8> {
        let mut data = b"NSEQ\x01\0\0\0".to_vec();
        data.extend([0, 11, 0]);
        data.extend(frame);
        data
    }

    #[test]
    fn a_damaged_file_is_an_error_and_never_a_panic() {
        assert_eq!(decode(b"NSQ").err(), Some(NsqError::BadMagic));
        assert_eq!(
            decode(b"NSEQ").err(),
            Some(NsqError::Truncated { frame: None })
        );
        assert_eq!(
            decode(b"NSEQ\x01\0\0\0").err(),
            Some(NsqError::Truncated { frame: None })
        );
        assert_eq!(
            decode(&file(&[0x00, 0xF8])).err(),
            Some(NsqError::Truncated { frame: Some(0) })
        );
        // Position 0, tile 0 once; then a tile block with a run of no words.
        let run = [0x00, 0xF8, 0, 0, 0xFF, 0xFF, 0x00, 0x80, 0x00];
        assert_eq!(
            decode(&file(&run)).err(),
            Some(NsqError::BadRun { frame: 0 })
        );
        // Cell 1000 is past the last.
        let off = [0xE8, 0xFB, 0, 0, 0xFF, 0xFF, 0, 0];
        assert_eq!(
            decode(&file(&off)).err(),
            Some(NsqError::BadPlacement { frame: 0 })
        );
        for end in 0..run.len() {
            assert!(decode(&file(&run[..end])).is_err());
        }
    }

    #[test]
    fn a_frame_places_its_tiles() {
        // Position 41, tile 0 twice; one run coded tile of $FF00 words.
        let frame = [
            0x29, 0xF8, 0x00, 0x08, 0xFF, 0xFF, 0x00, 0x80, 16, 0xFF, 0x00, 0, 0,
        ];
        let frames = decode(&file(&frame)).unwrap();
        assert_eq!(frames[0].palette, None);
        let lit: Vec<usize> = (0..SCREEN_BYTES)
            .filter(|&i| frames[0].screen[i] != 0)
            .collect();
        // Row 1: cell 41 is the second byte of the first plane word group,
        // cell 42 the first byte of the next. Planes 0 and 2 are $FF.
        assert_eq!(lit[..4], [1281, 1285, 1288, 1292]);
        assert_eq!(lit.len(), 8 * 4);
    }
}
