//! The status display of a match: names, scores, timer, life meters, disc
//! icons and bonus pictures, drawn as the original draws them.
//!
//! All of it lies in **bit plane 2** of lines 0-39: each routine replaces that
//! plane's bit and leaves the backdrop's other three.
//!
//! | original | what | where (x, y) | from |
//! |---|---|---|---|
//! | `$123be` | labels and meter frames, 320x16 | (0,2) | `$fe6` |
//! | `$9a1a`, `$15214` | names, 8 characters | (0,2), (248,2) | the records `$6d18`, `$6d96` point at |
//! | `$9970`, `$151d4` | scores, 2 digits | (56,2), (304,2) | `$6d12`, `$6d92` |
//! | `$99b8`, `$152b2`, `$1537c` | life meters, 72x3 | (0,13), (248,13) | `$6d16`, `$6d94` |
//! | `$998c` | timer, 2 and 2 digits | (136,11), (168,11) | `$6c7c`, `$6c7e` |
//! | `$99d4`, `$150ae` | disc icons, 16x11 | from (0,20), (304,20) | `$6d0c`, `$6d8c` |
//! | `$9a36`, `$150f0`, `$15158` | bonus picture, 40x16 | (72,2), (208,2) | `$6d1c`, `$6d9a` |
//!
//! The first two are drawn once, at a round's start, the others on every pass
//! of the main loop, in the order of the table (`$96ec`-`$96fc`), after
//! everything else. Glyphs, pictures and the tables that find them are read
//! from the resident image. Checked against
//! `tests/fixtures/hud_frames.ndjson`.

use std::rc::Rc;

use disc_core::GameState;
use disc_core::career::{GameType, character_name, opponent_name};

use crate::frame::{Frame, WIDTH};

/// The plane the display is drawn in, as a bit of a colour index.
const PLANE: u8 = 4;
/// The data segment the pictures lie in: glyphs from `$c00`, meters from
/// `$d20`, the disc icon, the labels and the five bonus pictures.
const DATA: std::ops::Range<usize> = 0xC00..0x1600;
/// 8 bytes a glyph: the ten digits, then the letters from `A`.
const GLYPHS: usize = 0xC00;
/// What `$15214` takes from a character for its glyph: `'A' - 10`.
const NAME_BASE: i16 = 0x37;
/// 16 lines of 20 words.
const LABELS: usize = 0xFE6;
/// 11 words.
const DISC_ICON: usize = 0xED0;
/// One long for each energy 0..=15.
const METER_TABLE: usize = 0x1533C;
/// One long for each code 1..=5.
const BONUS_TABLE: usize = 0x151C0;
/// The most disc icons a row of the screen holds.
const ICONS: i16 = 20;
/// The training opponent's record is at `$67f2` (`$116ca`).
const TRAINING_NAME: &str = "LORI";

/// A name as the records hold it, padded with spaces.
pub type Name = [u8; 8];

/// The names a match shows, player 1's first. `seats` holds the characters
/// chosen (the second counts only between two players), `opponent` is `$6c60`.
#[must_use]
pub fn names(kind: GameType, seats: [u8; 2], opponent: u8) -> [Name; 2] {
    let character = |seat: u8| character_name(usize::from(seat)).unwrap_or_default();
    let other = match kind {
        GameType::Training => TRAINING_NAME,
        GameType::TwoPlayers => character(seats[1]),
        _ => opponent_name(opponent).unwrap_or_default(),
    };
    [character(seats[0]), other].map(name)
}

fn name(text: &str) -> Name {
    let mut out = *b"        ";
    for (to, from) in out.iter_mut().zip(text.bytes()) {
        *to = from;
    }
    out
}

/// What the display is drawn from, each pair player 1's first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Values {
    pub names: [Name; 2],
    /// A tens byte and a ones byte.
    pub score: [u16; 2],
    /// Minutes and seconds, a byte a digit.
    pub clock: [u8; 4],
    pub energy: [i16; 2],
    /// `$6d0c`, `$6d8c`: the discs each player has, held or thrown.
    pub discs: [i16; 2],
    /// The held power's code, 0 for none.
    pub bonus: [u16; 2],
}

impl Values {
    #[must_use]
    pub fn of(state: &GameState, names: [Name; 2]) -> Self {
        Self {
            names,
            score: state.match_record.score,
            clock: state.match_record.clock,
            energy: state.players.map(|p| p.energy),
            discs: state.players.map(|p| p.disc_cap),
            bonus: state.bonus.held.map(|h| h.code),
        }
    }
}

#[derive(Debug)]
struct Data {
    bytes: Vec<u8>,
    meters: [usize; 16],
    bonuses: [usize; 5],
}

/// The display's pictures. Cheap to clone. [`StatusArt::default`] (nothing is
/// drawn) is for `#[cfg(test)]` only.
#[derive(Clone, Debug, Default)]
pub struct StatusArt(Option<Rc<Data>>);

impl StatusArt {
    /// Read the pictures out of `memory`, the image's resident memory.
    pub fn load(memory: &[u8]) -> Result<Self, String> {
        let outside = |at: usize| format!("status display: ${at:X} is outside memory");
        let pointer = |at: usize| -> Result<usize, String> {
            let bytes = memory.get(at..at + 4).ok_or_else(|| outside(at))?;
            let to = bytes.iter().fold(0, |v, &b| v << 8 | usize::from(b));
            if DATA.contains(&to) {
                Ok(to)
            } else {
                Err(format!("status display: ${at:X} points at ${to:X}"))
            }
        };
        let mut meters = [0; 16];
        for (i, meter) in meters.iter_mut().enumerate() {
            *meter = pointer(METER_TABLE + 4 * i)?;
        }
        let mut bonuses = [0; 5];
        for (i, bonus) in bonuses.iter_mut().enumerate() {
            *bonus = pointer(BONUS_TABLE + 4 * i)?;
        }
        let bytes = memory.get(DATA).ok_or_else(|| outside(DATA.end))?.to_vec();
        Ok(Self(Some(Rc::new(Data {
            bytes,
            meters,
            bonuses,
        }))))
    }

    /// The whole display, over `frame`.
    pub fn draw(&self, frame: &mut Frame, values: &Values) {
        let Some(data) = &self.0 else {
            return;
        };
        data.labels(frame);
        data.names(frame, values.names);
        data.scores(frame, values.score);
        data.meters(frame, values.energy);
        data.timer(frame, values.clock);
        data.discs(frame, values.discs);
        data.bonuses(frame, values.bonus);
    }
}

/// Replaces the plane's bits of eight pixels from (`x`, `y`) with `bits`,
/// leftmost in bit 7.
fn put(frame: &mut Frame, x: usize, y: usize, bits: u8) {
    let at = y * WIDTH + x;
    for (i, pixel) in frame.pixels[at..at + 8].iter_mut().enumerate() {
        *pixel = (*pixel & !PLANE) | if bits & (0x80 >> i) != 0 { PLANE } else { 0 };
    }
}

impl Data {
    /// The byte at ST address `at`; 0 outside the segment.
    fn byte(&self, at: usize) -> u8 {
        at.checked_sub(DATA.start)
            .and_then(|i| self.bytes.get(i))
            .copied()
            .unwrap_or(0)
    }

    /// A picture `across` bytes wide and `rows` high, its bytes in reading
    /// order from `at`; `None` clears the place.
    fn picture(
        &self,
        frame: &mut Frame,
        (x, y): (usize, usize),
        (across, rows): (usize, usize),
        at: Option<usize>,
    ) {
        for i in 0..across * rows {
            let bits = at.map_or(0, |at| self.byte(at + i));
            put(frame, x + 8 * (i % across), y + i / across, bits);
        }
    }

    /// The glyph `index`, each row shifted right by `shift`. A negative index
    /// is blank.
    fn glyph(&self, frame: &mut Frame, (x, y): (usize, usize), index: i16, shift: u8) {
        for row in 0..8 {
            let bits =
                usize::try_from(index).map_or(0, |i| self.byte(GLYPHS + 8 * i + row) >> shift);
            put(frame, x, y + row, bits);
        }
    }

    /// The glyph a byte of a score or of the clock names (`$151d4`).
    fn digit(&self, frame: &mut Frame, at: (usize, usize), value: u8) {
        self.glyph(frame, at, i16::from(value.cast_signed()), 0);
    }

    fn labels(&self, frame: &mut Frame) {
        self.picture(frame, (0, 2), (WIDTH / 8, 16), Some(LABELS));
    }

    /// Characters below `7` are blank, and `7`, `8`, `9` show as `0`, `1`,
    /// `2`, as on the ST; no record holds one.
    fn names(&self, frame: &mut Frame, names: [Name; 2]) {
        for (name, x) in names.iter().zip([0, 248]) {
            for (i, &c) in name.iter().enumerate() {
                let index = i16::from(c.cast_signed()) - NAME_BASE;
                self.glyph(frame, (x + 8 * i, 2), index, 1);
            }
        }
    }

    fn scores(&self, frame: &mut Frame, scores: [u16; 2]) {
        for (score, x) in scores.into_iter().zip([56, 304]) {
            let [tens, ones] = score.to_be_bytes();
            self.digit(frame, (x, 2), tens);
            self.digit(frame, (x + 8, 2), ones);
        }
    }

    fn meters(&self, frame: &mut Frame, energy: [i16; 2]) {
        for (energy, x) in energy.into_iter().zip([0, 248]) {
            // The ST keeps energy in 0..=15 (`$111c4`, `$11542`).
            let i = energy.clamp(0, 15).unsigned_abs();
            let picture = self.meters[usize::from(i)];
            self.picture(frame, (x, 13), (9, 3), Some(picture));
        }
    }

    fn timer(&self, frame: &mut Frame, clock: [u8; 4]) {
        for (value, x) in clock.into_iter().zip([136, 144, 168, 176]) {
            self.digit(frame, (x, 11), value);
        }
    }

    /// A row from each side: an icon for each of the player's own discs, then
    /// blanks up to the number both players have, which is what the other's
    /// row may have held. At least one place is written.
    fn discs(&self, frame: &mut Frame, discs: [i16; 2]) {
        let places = discs[0].saturating_add(discs[1]).clamp(1, ICONS);
        for (side, &own) in discs.iter().enumerate() {
            for place in 0..places {
                let step = 16 * usize::from(place.unsigned_abs());
                let x = if side == 0 { step } else { WIDTH - 16 - step };
                self.picture(frame, (x, 20), (2, 11), (place < own).then_some(DISC_ICON));
            }
        }
    }

    fn bonuses(&self, frame: &mut Frame, codes: [u16; 2]) {
        for (code, x) in codes.into_iter().zip([72, 208]) {
            let picture = usize::from(code)
                .checked_sub(1)
                .and_then(|i| self.bonuses.get(i).copied());
            self.picture(frame, (x, 2), (5, 16), picture);
        }
    }
}

#[cfg(test)]
mod tests;
