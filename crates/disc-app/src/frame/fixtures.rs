//! The original's frames of `tests/fixtures/frames.ndjson`, for tests of
//! anything that draws a [`Frame`].
//!
//! The fixture holds hashes, not pictures. The pictures are regenerated from
//! the local seed by `scripts/capture_frames.py` into `tmp/frames/`
//! (`DISCR_FRAMES` names another place); with them a failed [`Record::check`]
//! says how many pixels differ and where.

use std::io::Write;

use sha2::{Digest, Sha256};

use super::{Frame, HEIGHT, LineColours, SCREEN_BYTES, compare, match_palette};

const FIXTURE: &str = include_str!("../../../../tests/fixtures/frames.ndjson");
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// Write past the test harness's capture, so a passing run still says it.
fn report(message: &str) {
    writeln!(std::io::stderr(), "{message}").expect("stderr");
}

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The SHA-256 of the ST screen memory that shows `pixels`: what the Hatari
/// recordings of whole screens hold.
pub fn screen_sha256(pixels: &[u8]) -> String {
    let mut screen = Vec::with_capacity(pixels.len() / 2);
    for group in pixels.chunks(16) {
        for plane in 0..4 {
            let word = group
                .iter()
                .fold(0u16, |w, &i| w << 1 | u16::from(i >> plane & 1));
            screen.extend(word.to_be_bytes());
        }
    }
    sha256(&screen)
}

/// One reference frame.
pub struct Record {
    line: &'static str,
    pub name: &'static str,
}

impl Record {
    /// The whole line, for keys that hold lists and objects.
    pub fn line(&self) -> &'static str {
        self.line
    }

    /// The text of `key`'s value: a number, or a string without its quotes.
    pub fn field(&self, key: &str) -> &'static str {
        let tag = format!("\"{key}\":");
        let at = self
            .line
            .find(&tag)
            .unwrap_or_else(|| panic!("{key} missing"));
        let rest = &self.line[at + tag.len()..];
        match rest.strip_prefix('"') {
            Some(text) => &text[..text.find('"').expect("closing quote")],
            None => &rest[..rest.find([',', '}']).expect("end of value")],
        }
    }

    /// The two entries of `key`'s array, strings without their quotes.
    pub fn pair(&self, key: &str) -> [&'static str; 2] {
        let tag = format!("\"{key}\":[");
        let at = self
            .line
            .find(&tag)
            .unwrap_or_else(|| panic!("{key} missing"));
        let rest = &self.line[at + tag.len()..];
        let mut entries = rest[..rest.find(']').expect("end of array")]
            .split(',')
            .map(|e| e.trim_matches('"'));
        std::array::from_fn(|_| entries.next().expect("two entries"))
    }

    pub fn number(&self, key: &str) -> u32 {
        self.field(key).parse().expect("a number")
    }

    /// The sixteen colours of each line, from the record's palette sources.
    pub fn palette(&self) -> [LineColours; HEIGHT] {
        let words = self.field("palette_156fc");
        let table = std::array::from_fn(|i| {
            u16::from_str_radix(&words[4 * i..4 * i + 4], 16).expect("hex")
        });
        match_palette(table, self.number("colour15_6c54") as u16)
    }

    /// The original's picture, if the local capture is there.
    pub fn reference(&self) -> Option<Frame> {
        self.original().map(|mut frame| {
            frame.palette = self.palette();
            frame
        })
    }

    /// The same without colours, for a record that holds none.
    pub fn original(&self) -> Option<Frame> {
        let dir = std::env::var("DISCR_FRAMES").unwrap_or_else(|_| format!("{ROOT}/tmp/frames"));
        let path = format!("{dir}/{}.scr", self.name);
        let screen = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) => {
                report(&format!(
                    "SKIPPED: reference picture {path}: {e} \
                     (python3 scripts/capture_frames.py)"
                ));
                return None;
            }
        };
        let screen: &[u8; SCREEN_BYTES] = screen.as_slice().try_into().expect("32000 bytes");
        Some(Frame::from_screen(screen, [[0; 16]; HEIGHT]))
    }

    /// `Ok` if `drawn` is the original's frame, pixel for pixel and colour for
    /// colour.
    pub fn check(&self, drawn: &Frame) -> Result<(), String> {
        let pixels = sha256(&drawn.pixels) == self.field("index_sha256");
        let palette = sha256(&drawn.palette_bytes()) == self.field("palette_sha256");
        if pixels && palette {
            return Ok(());
        }
        let detail = match self.reference() {
            Some(original) => format!("{:?}", compare(drawn, &original)),
            None => format!("pixels equal: {pixels}, palette equal: {palette}"),
        };
        Err(format!("frame {}: {detail}", self.name))
    }
}

pub fn records() -> Vec<Record> {
    records_of(FIXTURE)
}

/// The records of another fixture of the same shape.
pub fn records_of(fixture: &'static str) -> Vec<Record> {
    fixture
        .lines()
        .map(|line| {
            let mut record = Record { line, name: "" };
            // A fixture of several kinds names only its frames.
            if line.contains("\"name\":") {
                record.name = record.field("name");
            }
            record
        })
        .collect()
}

mod tests {
    use super::*;

    const SEED: &str = "seeds/match_challenge.seed";

    fn word(ram: &[u8], at: usize) -> u16 {
        u16::from_be_bytes([ram[at], ram[at + 1]])
    }

    /// The band rule here against the one of the capture script, which
    /// `scripts/check_frames_hatari.py` checks against Hatari.
    #[test]
    fn every_record_has_the_palette_of_its_hash() {
        let records = records();
        assert_eq!(records.len(), 8);
        for r in records {
            let mut frame = Frame::new();
            frame.palette = r.palette();
            assert_eq!(
                sha256(&frame.palette_bytes()),
                r.field("palette_sha256"),
                "{}",
                r.name
            );
        }
    }

    /// The seed holds a finished frame in the buffer at `($6ab0)`.
    #[test]
    fn the_seed_s_own_frame_matches_its_record() {
        let path = std::env::var("DISCR_SEED").unwrap_or_else(|_| format!("{ROOT}/{SEED}"));
        let ram = match std::fs::read(&path) {
            Ok(ram) => ram,
            Err(e) => return report(&format!("SKIPPED: seed frame, {path}: {e}")),
        };
        let records = records();
        let r = records.iter().find(|r| r.name == "seed").expect("record");
        assert_eq!(sha256(&ram), r.field("seed_sha256"), "another seed");
        let table = std::array::from_fn(|i| word(&ram, 0x156FC + 2 * i));
        let at = (usize::from(word(&ram, 0x6AB0)) << 16) | usize::from(word(&ram, 0x6AB2));
        let screen = ram[at..at + SCREEN_BYTES].try_into().expect("a screen");
        let frame = Frame::from_screen(screen, match_palette(table, word(&ram, 0x6C54)));
        r.check(&frame).unwrap();

        let mut wrong = frame.clone();
        wrong.pixels[0] ^= 1;
        assert!(r.check(&wrong).is_err());
    }

    #[test]
    fn every_captured_picture_matches_its_record() {
        for r in records() {
            if let Some(original) = r.reference() {
                r.check(&original).unwrap();
            }
        }
    }
}
