//! The dot dissolves around a match: the one that brings the court in from
//! black before the loop starts (`$12126`) and the wipe that takes it away once
//! the loop is left (`$12092`).
//!
//! Both work on the court alone, the backdrop with its tiles (the restore
//! buffer `$1571c`), so players, discs and the status display are gone at the
//! first step. A step is a mask of sixteen words at `$ee6`, one for a row,
//! denser from the first step to the last. The dissolve draws into the buffer
//! not shown, so a step adds to the one two before it. Every step is compared with the
//! original's screen memory (`tests/fixtures/screens_transitions.ndjson`,
//! Hatari), as are the VBLs it stays.

use crate::frame::{Fade, Frame, HEIGHT, LineColours, WIDTH};

/// The masks in the resident image.
const MASKS: usize = 0xEE6;
/// Steps of a dissolve.
pub const STEPS: u8 = 8;
/// VBLs a step of the opening dissolve stays, the first on screen after one.
const IN_STEP_VBLS: u8 = 4;
/// VBLs from the dissolve's start to the loop's first iteration, which seeds
/// the match (`$968a`).
pub const IN_VBLS: u8 = 31;
/// VBLs from the loop's exit to the wipe's first step on screen.
const WIPE_FIRST: u8 = 3;
/// VBLs a step of the wipe stays.
const WIPE_STEP_VBLS: u8 = 2;

/// The step of the wipe on screen `vbls` after the match loop was left, `None`
/// while the match's last frame still stands. The last step is black, and
/// stays until [`crate::flow::WIPE_VBLS`].
#[must_use]
pub fn wipe_step(vbls: u8) -> Option<u8> {
    let into = vbls.checked_sub(WIPE_FIRST)?;
    Some((into / WIPE_STEP_VBLS).min(STEPS - 1))
}

/// The dissolve that opens a match: its colours fade in by the handler while
/// the dots arrive (`$12142`).
#[derive(Clone, Copy, Debug)]
pub struct Dissolve {
    fade: Fade,
    vbls: u8,
}

impl Dissolve {
    /// Black, about to start.
    #[must_use]
    pub fn new() -> Self {
        Self {
            fade: Fade::from_black(),
            vbls: 0,
        }
    }

    /// One VBL towards the court in `table`'s colours. True once the match
    /// is to be set up and played.
    pub fn vbl(&mut self, table: &LineColours) -> bool {
        self.vbls = self.vbls.saturating_add(1);
        self.fade.vbl(table);
        self.vbls >= IN_VBLS
    }

    /// The step on screen, `None` while it is still black.
    fn step(&self) -> Option<u8> {
        let into = self.vbls.checked_sub(1)?;
        Some((into / IN_STEP_VBLS).min(STEPS - 1))
    }

    /// `court` as far as it has arrived, in one set of colours for every line:
    /// the split palette starts after it (`$9658`).
    #[must_use]
    pub fn draw(&self, masks: &Masks, mut court: Frame) -> Frame {
        match self.step() {
            Some(step) => masks.dissolve(&mut court, step),
            None => court.pixels.fill(0),
        }
        court.palette = [self.fade.colours; HEIGHT];
        court
    }
}

/// The eight masks.
#[derive(Clone)]
pub struct Masks {
    words: [[u16; 16]; STEPS as usize],
    /// The word each screen row takes.
    rows: [usize; HEIGHT],
}

impl Masks {
    /// From ST memory, the program loaded.
    pub fn load(memory: &[u8]) -> Result<Self, String> {
        let bytes = memory
            .get(MASKS..MASKS + 32 * usize::from(STEPS))
            .ok_or("no dissolve masks in memory")?;
        let words = std::array::from_fn(|step| {
            std::array::from_fn(|row| {
                let at = 32 * step + 2 * row;
                u16::from_be_bytes([bytes[at], bytes[at + 1]])
            })
        });
        // The loop counts rows to sixteen and only then starts the mask again,
        // having read one word too many: the sixteenth row takes the first word
        // and the next fifteen start from the second (`$120c0`).
        let (mut next, mut count) = (0, 0);
        let rows = std::array::from_fn(|_| {
            let mut word = next;
            next += 1;
            count = (count + 1) % 16;
            if count == 0 {
                (word, next) = (0, 1);
            }
            word
        });
        Ok(Self { words, rows })
    }

    /// Whether step `step`'s mask has the pixel.
    fn has(&self, step: u8, x: usize, y: usize) -> bool {
        self.words[usize::from(step)][self.rows[y]] >> (15 - x % 16) & 1 != 0
    }

    /// Keep the pixels of `frame` that `keep` says; the rest are colour 0.
    fn mask(frame: &mut Frame, keep: impl Fn(usize, usize) -> bool) {
        for (at, pixel) in frame.pixels.iter_mut().enumerate() {
            if !keep(at % WIDTH, at / WIDTH) {
                *pixel = 0;
            }
        }
    }

    /// `court` at step `step` of the opening dissolve: the pixels of this
    /// step's mask and of those two, four, .. before it.
    pub fn dissolve(&self, court: &mut Frame, step: u8) {
        Self::mask(court, |x, y| {
            (step % 2..=step).step_by(2).any(|k| self.has(k, x, y))
        });
    }

    /// `court` at step `step` of the wipe: the mask's pixels are cleared, so
    /// the last step, whose mask is all ones, is black (`$12092`).
    pub fn wipe(&self, court: &mut Frame, step: u8) {
        Self::mask(court, |x, y| !self.has(step, x, y));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::backdrop::Backdrop;
    use crate::compose;
    use crate::frame::fixtures::{screen_sha256, sha256};
    use crate::gfx::Art;
    use disc_assets::DiskImage;
    use disc_core::GameState;
    use disc_core::career::Career;

    const RECORDS: &str = include_str!("../../../tests/fixtures/screens_transitions.ndjson");

    fn record(tag: &str) -> serde_json::Value {
        RECORDS
            .lines()
            .map(|l| serde_json::from_str::<serde_json::Value>(l).expect("json"))
            .find(|r| r["tag"] == tag)
            .unwrap_or_else(|| panic!("no record {tag}"))
    }

    /// The court the recording's match opens on: a challenge against DOUGH.
    fn court() -> (Frame, Masks) {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/disch/DSC");
        let image = DiskImage::open(path).expect("the tracked disk image");
        let memory = image.resident_image().expect("the program");
        let tiles = Art::decode(&image).expect("the pictures").tiles;
        let config = Career::default()
            .start_challenge(0, 7)
            .expect("a challenge");
        let state = GameState::new_match(config, 0);
        let backdrop = Backdrop::load(&image, &memory, 7).expect("DOUGH's");
        let frame = compose::court(&state, &backdrop, &tiles);
        (frame, Masks::load(&memory).expect("the masks"))
    }

    #[track_caller]
    fn is(frame: &Frame, tag: &str) {
        let recorded = record(tag);
        assert_eq!(recorded["screen"], screen_sha256(&frame.pixels), "{tag}");
    }

    /// VBLs between the records `from` and `to`, as both runs measured.
    fn vbls(tag: &str) -> u64 {
        let runs = record(tag)["vbls"].clone();
        assert_eq!(runs[0], runs[1], "{tag}");
        runs[0].as_u64().expect("a count")
    }

    #[test]
    fn the_wipe_is_the_original_s_step_for_step() {
        let (court, masks) = court();
        for step in 0..STEPS {
            let mut frame = court.clone();
            masks.wipe(&mut frame, step);
            is(&frame, &format!("out_step{step}"));
        }
        // Colour 0 everywhere at the last step, and again when the palette is
        // cleared.
        let black = sha256(&[0; 32000]);
        assert_eq!(record("out_step7")["screen"], black);
        assert_eq!(record("after0")["shown"], "0000".repeat(16));
    }

    /// The first step 3 VBLs after the exit, a step every 2, the colours gone
    /// 20 after it.
    #[test]
    fn the_wipe_keeps_the_original_s_time() {
        let mut at = 0;
        let mut shown = Vec::new();
        for step in 0..STEPS {
            at += vbls(&format!("out_step{step}"));
            shown.push((at, step));
        }
        for (vbl, step) in shown {
            let vbl = u8::try_from(vbl).expect("a few VBLs");
            assert_eq!(wipe_step(vbl), Some(step), "{vbl}");
            assert_ne!(wipe_step(vbl - 1), Some(step), "{vbl}");
        }
        assert_eq!(wipe_step(2), None);
        assert_eq!(at + vbls("after0"), u64::from(crate::flow::WIPE_VBLS));
    }

    /// The court's dots and colours, step for step, each at the VBL the
    /// recreation shows it.
    #[test]
    fn the_opening_dissolve_is_the_original_s_step_for_step() {
        let (court, masks) = court();
        let table = court.palette[HEIGHT - 1];
        let mut dissolve = Dissolve::new();
        assert!(
            dissolve
                .draw(&masks, court.clone())
                .pixels
                .iter()
                .all(|&p| p == 0)
        );
        for step in 0..STEPS {
            // The first step a VBL in, then one every 4, as measured.
            let wait = if step == 0 {
                1
            } else {
                vbls(&format!("in_step{step}"))
            };
            for _ in 0..wait {
                assert!(!dissolve.vbl(&table));
            }
            let frame = dissolve.draw(&masks, court.clone());
            let tag = format!("in_step{step}");
            is(&frame, &tag);
            let colours: String = frame.palette[0]
                .iter()
                .map(|c| format!("{c:04x}"))
                .collect();
            assert_eq!(record(&tag)["shown"], colours, "{tag}");
        }
        // The match is seeded 2 VBLs after the last step.
        assert_eq!(vbls("seeded0"), 2);
        assert!(!dissolve.vbl(&table));
        assert!(dissolve.vbl(&table));
    }

    /// The rows the loop's counter gives.
    #[test]
    fn a_mask_starts_again_a_word_late() {
        let (_, masks) = court();
        assert_eq!(
            masks.rows[..18],
            [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 0, 1, 2]
        );
        assert_eq!(masks.rows[30..34], [15, 0, 1, 2]);
    }
}
