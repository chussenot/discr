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
/// VBLs from the loop's exit to the wipe's first step, and from one step to the
/// next; one more each when a sample is playing, because its interrupts push a
/// step's work over one more frame (`wipe_hatari.ndjson`). So does one report
/// of the keyboard processor, a key or a joystick going down or up: with no
/// sample the drawing of each step but the first ends some 120 cycles before
/// its frame does (`wipe_keys_st.ndjson`).
const WIPE_FIRST: u8 = 3;
const WIPE_STEP_VBLS: u8 = 2;
/// VBLs from the last step to the colours being cleared, sample or not: the
/// program copies the screen back and waits for one more frame.
const WIPE_LAST_VBLS: u8 = 3;

/// The wipe that takes the court away once the match loop is left (`$97ea` to
/// `$11782`): eight steps, then the colours cleared. 20 VBLs with no sample
/// playing, up to 28 with one playing all through; with none, up to 27 when
/// controls move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wipe {
    /// VBLs since the exit.
    vbls: u8,
    /// The VBL of the next step, or of the end after the last.
    due: u8,
    step: Option<u8>,
    /// A sample made the step waited for three VBLs long.
    sampled: bool,
    /// A report has already pushed the step waited for over one more VBL.
    pushed: bool,
}

impl Wipe {
    /// At the loop's exit, `sample` still playing or not.
    #[must_use]
    pub fn new(sample: bool) -> Self {
        Self {
            vbls: 0,
            due: WIPE_FIRST + u8::from(sample),
            step: None,
            sampled: false,
            pushed: false,
        }
    }

    /// One VBL, `sample` playing or not, `report` whether a key or a joystick
    /// went down or up in the frame it ends. True once the colours are cleared
    /// and the result is to be applied.
    pub fn vbl(&mut self, sample: bool, report: bool) -> bool {
        self.vbls = self.vbls.saturating_add(1);
        // Steps 1 to 7 are the ones with no time to spare. A step that a
        // sample already makes long has it (`sample` set its `due`).
        let tight = self.step.is_some_and(|step| step + 1 < STEPS);
        if report && tight && !self.pushed && !self.sampled {
            self.due += 1;
            self.pushed = true;
        }
        if self.vbls < self.due {
            return false;
        }
        let step = self.step.map_or(0, |step| step + 1);
        if step == STEPS {
            return true;
        }
        self.step = Some(step);
        self.pushed = false;
        self.sampled = sample;
        self.due += if step + 1 == STEPS {
            WIPE_LAST_VBLS
        } else {
            WIPE_STEP_VBLS + u8::from(sample)
        };
        false
    }

    /// The step on screen, `None` while the match's last frame still stands.
    /// The last step is black.
    #[must_use]
    pub fn step(&self) -> Option<u8> {
        self.step
    }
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
            // The flag is set 3 or 4 VBLs before the first step is swapped in,
            // and the handler's first step is 3 VBLs after the flag: with the
            // counter run down, that is this dissolve's first VBL
            // (`dissolve_hatari.ndjson`).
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
    /// 20 after it, when no sample plays.
    #[test]
    fn the_wipe_keeps_the_original_s_time() {
        let mut at = 0;
        let mut shown = Vec::new();
        for step in 0..STEPS {
            at += vbls(&format!("out_step{step}"));
            shown.push((at, step));
        }
        let mut wipe = Wipe::new(false);
        let mut vbl = 0;
        for (due, step) in shown {
            while vbl < due {
                assert_ne!(wipe.step(), Some(step), "{vbl}");
                assert!(!wipe.vbl(false, false));
                vbl += 1;
            }
            assert_eq!(wipe.step(), Some(step), "{vbl}");
        }
        while !wipe.vbl(false, false) {
            vbl += 1;
        }
        assert_eq!(at + vbls("after0"), vbl + 1);
        assert_eq!(vbl + 1, u64::from(crate::flow::WIPE_VBLS));
    }

    /// Every ending measured: time up, knock-out, falls, Escape, and Escape as
    /// a sample starts. A sample plays in an interval exactly when its
    /// interrupts were counted in it.
    #[test]
    fn the_wipe_is_longer_while_a_sample_plays() {
        let records = include_str!("../../../tests/fixtures/wipe_hatari.ndjson");
        let mut lengths = std::collections::BTreeSet::new();
        for line in records.lines() {
            let record: serde_json::Value = serde_json::from_str(line).expect("json");
            let numbers = |key: &str| -> Vec<u64> {
                let list = record[key].as_array().expect(key);
                list.iter().map(|v| v.as_u64().expect(key)).collect()
            };
            // The one record off the rule: a step pushed over a frame with no
            // sample, the keyboard's interrupt as Escape went up
            // (`wipe_hatari.provenance.md`).
            if record["tag"] == "escape" && record["run"] == 1 {
                assert_eq!(record["next"], 21);
                continue;
            }
            let (steps, samples) = (numbers("steps"), numbers("samples"));
            let playing = |interval: usize| samples[interval] != 0;
            let mut wipe = Wipe::new(playing(0));
            let mut got = Vec::new();
            let mut vbls = 0;
            loop {
                // The interval that starts if this VBL makes a step.
                let next = wipe.step().map_or(1, |step| usize::from(step) + 2);
                let before = wipe.step();
                let done = wipe.vbl(playing(next.min(8)), false);
                vbls += 1;
                if done {
                    break;
                }
                if wipe.step() != before {
                    got.push(vbls);
                }
            }
            assert_eq!(got, steps, "{line}");
            assert_eq!(Some(vbls), record["next"].as_u64(), "{line}");
            lengths.insert(vbls);
        }
        assert!(
            lengths.contains(&20) && lengths.contains(&28),
            "{lengths:?}"
        );
    }

    /// Escape going up, another key or the joystick, in the wipe
    /// (`wipe_keys_st.ndjson`, Hatari): the frames the keyboard processor sent
    /// bytes in are given to the wipe, and its steps and length are the
    /// original's.
    #[test]
    fn the_wipe_is_longer_when_controls_move() {
        let records = include_str!("../../../tests/fixtures/wipe_keys_st.ndjson");
        let mut lengths = std::collections::BTreeSet::new();
        for line in records.lines() {
            let record: serde_json::Value = serde_json::from_str(line).expect("json");
            let numbers = |key: &str| -> Vec<u64> {
                let list = record[key].as_array().expect(key);
                list.iter().map(|v| v.as_u64().expect(key)).collect()
            };
            // Each is [steps swapped before, frame since the exit].
            let frames: std::collections::BTreeSet<u64> = ["keys", "joy"]
                .iter()
                .flat_map(|key| record[*key].as_array().expect("reports"))
                .map(|r| r[1].as_u64().expect("a frame"))
                .collect();
            let (steps, samples) = (numbers("steps"), numbers("samples"));
            let playing = |interval: usize| samples[interval] != 0;
            let mut wipe = Wipe::new(playing(0));
            let mut got = Vec::new();
            let mut vbls = 0;
            loop {
                let next = wipe.step().map_or(1, |step| usize::from(step) + 2);
                let before = wipe.step();
                vbls += 1;
                // The VBL that ends frame `vbls - 1`.
                let done = wipe.vbl(playing(next.min(8)), frames.contains(&(vbls - 1)));
                if done {
                    break;
                }
                if wipe.step() != before {
                    got.push(vbls);
                }
            }
            assert_eq!(got, steps, "{line}");
            assert_eq!(Some(vbls), record["next"].as_u64(), "{line}");
            lengths.insert(vbls);
        }
        // Silent: 21 when Escape goes up in a step, 27 with a key all through.
        assert!(
            lengths.contains(&21) && lengths.contains(&27),
            "{lengths:?}"
        );
    }

    /// The colours of the opening dissolve, VBL by VBL: the run whose first
    /// step is swapped 3 VBLs after the flag, as in `screens_transitions`. In
    /// the runs where it takes 4 the colours are one VBL further on.
    #[test]
    fn the_opening_fade_keeps_the_original_s_time() {
        let runs = include_str!("../../../tests/fixtures/dissolve_hatari.ndjson");
        let run = runs
            .lines()
            .map(|l| serde_json::from_str::<serde_json::Value>(l).expect("json"))
            .find(|r| {
                let events = r["events"].as_array().expect("events");
                events.iter().any(|e| e["swap"] == 0 && e["vbl"] == 3)
            })
            .expect("a run with the first swap at 3");
        let events = run["events"].as_array().expect("events");
        let (court, masks) = court();
        let table = court.palette[HEIGHT - 1];
        let mut dissolve = Dissolve::new();
        let mut colour = String::from("0000");
        // The app's first VBL is the one the first step is swapped in.
        for vbl in 1..=u64::from(IN_VBLS) {
            let seeds = dissolve.vbl(&table);
            assert_eq!(seeds, vbl == u64::from(IN_VBLS));
            for event in events.iter().filter(|e| e["vbl"] == vbl + 2) {
                if let Some(value) = event["colour7"].as_str() {
                    value.clone_into(&mut colour);
                }
                if let Some(step) = event["swap"].as_u64() {
                    assert_eq!(vbl, 1 + 4 * step);
                }
                if event["seed"] == true {
                    assert!(seeds);
                }
            }
            let drawn = dissolve.draw(&masks, court.clone());
            assert_eq!(format!("{:04x}", drawn.palette[0][7]), colour, "{vbl}");
        }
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
