//! The discs, their shadows and their two trails, drawn as the original draws
//! them (`$aa98`, `$12582`, `$12718`, `$12864`, `$12918`).
//!
//! A disc is three lines of 32 pixels, one picture per shift within a 16-pixel
//! group and per quarter of the court's depth. The pictures are read through
//! the game's own table (`$4a46`), not from `DISC.DAT` by offset. Each pixel
//! carries one data bit and one mask bit, and each routine says per bit plane
//! whether the data is ORed in or the mask ANDed in; so the colour of a disc is
//! its owner's, and a trail keeps some of the background's bits.
//!
//! The shadow is the disc picture's data where the floor mask is set, ORed into
//! colour bits 0 and 1, at the floor under the disc.
//!
//! When the players of a series have exchanged sides (`$6c97`) the three
//! routines paint player 2's discs and trails with other planes, so that a
//! disc keeps the colour of the person who threw it.

use std::rc::Rc;

use disc_core::effects::Ghost;
use disc_core::{DiscSlot, GameState, PlayerId};

use crate::frame::{Frame, WIDTH};
use crate::project::Projection;

/// Pointer tables, one block of `$c0` bytes per quarter of the depth
/// (`$a6f8`-`$a70c`).
const TABLES: usize = 0x4A46;
const BAND_BYTES: usize = 0xC0;
/// Depths per block (`$a706`).
const BAND_DEPTH: i16 = 20;
const BANDS: usize = 4;
/// Within a block: the disc, the newer trail, the older one (`$a514`).
const KINDS: usize = 3;
const ROWS: usize = 3;
/// Pixels of a row.
const PIXELS: usize = 32;
/// The floor's height in the projection (`$1271a`).
const FLOOR_HEIGHT: i16 = 99;
/// `$1276a`: a shadow lower on the screen than this is not drawn.
const SHADOW_LIMIT: i16 = 0xC4;
/// The planes the shadow ORs into.
const SHADOW_PLANES: usize = 2;

/// What a routine does to one bit plane.
#[derive(Clone, Copy, Debug)]
enum Plane {
    /// OR the data in.
    Or,
    /// AND the mask in.
    And,
}

use Plane::{And, Or};

/// Planes 0 to 3, for `$12582`, `$12864` and `$12918`, by owner
/// ([`PlayerId::index`]).
const PAINT: [[[Plane; 4]; 2]; KINDS] = [
    [[Or, And, And, And], [And, Or, Or, And]],
    [[And, And, And, Or], [And, Or, And, And]],
    [[Or, And, And, Or], [Or, Or, And, And]],
];

/// Player 2's row of [`PAINT`] with the sides exchanged (`$12686`, `$128f6`,
/// `$129aa`).
const EXCHANGED: [[Plane; 4]; KINDS] =
    [[And, And, Or, And], [Or, And, Or, And], [And, Or, Or, And]];

/// One row: data word and mask word of its two groups.
#[derive(Clone, Copy, Debug, Default)]
struct Row {
    data: u32,
    mask: u32,
}

/// `[band][kind][shift]`.
type Pictures = Vec<[[Row; ROWS]; 16]>;

/// The disc pictures. Cheap to clone. [`DiscArt::default`] (nothing is drawn)
/// is for `#[cfg(test)]` only.
#[derive(Clone, Debug, Default)]
pub struct DiscArt {
    pictures: Rc<Pictures>,
}

impl DiscArt {
    /// Read the pictures out of `memory`, the image's resident memory.
    pub fn load(memory: &[u8]) -> Result<Self, String> {
        let bytes = |at: usize, len: usize| {
            memory
                .get(at..at + len)
                .ok_or_else(|| format!("discs: ${at:X} is outside memory"))
        };
        let long = |at| {
            let b = bytes(at, 4)?;
            Ok::<_, String>(u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
        };
        let mut pictures = Vec::with_capacity(BANDS * KINDS);
        for band in 0..BANDS {
            for kind in 0..KINDS {
                let table = TABLES + BAND_BYTES * band + 0x40 * kind;
                let mut shifts = [[Row::default(); ROWS]; 16];
                for (shift, rows) in shifts.iter_mut().enumerate() {
                    let at = long(table + 4 * shift)?;
                    for (r, row) in rows.iter_mut().enumerate() {
                        // Per group: data word, mask long (the word twice).
                        for group in 0..2 {
                            let b = bytes(at + 12 * r + 6 * group, 6)?;
                            let word = |i| u32::from(u16::from_be_bytes([b[i], b[i + 1]]));
                            row.data |= word(0) << (16 - 16 * group);
                            row.mask |= word(4) << (16 - 16 * group);
                        }
                    }
                }
                pictures.push(shifts);
            }
        }
        Ok(Self {
            pictures: Rc::new(pictures),
        })
    }

    fn picture(&self, depth: i16, kind: usize, x: i16) -> Option<&[Row; ROWS]> {
        let band = (depth / BAND_DEPTH).clamp(0, BANDS as i16 - 1) as usize;
        Some(&self.pictures.get(band * KINDS + kind)?[x as usize & 15])
    }

    fn paint(
        &self,
        frame: &mut Frame,
        rows: &[Row; ROWS],
        base: i32,
        kind: usize,
        owner: PlayerId,
        exchanged: bool,
    ) {
        let planes = if exchanged && owner == PlayerId::Two {
            EXCHANGED[kind]
        } else {
            PAINT[kind][owner.index()]
        };
        for (r, row) in rows.iter().enumerate() {
            for i in 0..PIXELS {
                let data = row.data >> (31 - i) & 1 != 0;
                let keep = row.mask >> (31 - i) & 1 != 0;
                for (p, plane) in planes.iter().enumerate() {
                    let Some((at, to)) = pixel(base, r, i / 16, p, i % 16) else {
                        continue;
                    };
                    match plane {
                        Or if data => frame.pixels[at] |= 1 << to,
                        And if !keep => frame.pixels[at] &= !(1 << to),
                        _ => {}
                    }
                }
            }
        }
    }

    /// `$aa98` for the disc in `slot`: the older trail, the newer, then the
    /// shadow and the disc while it is simulated. `floor` is
    /// [`crate::tiles::TileArt::floor_mask`].
    pub fn draw(
        &self,
        frame: &mut Frame,
        state: &GameState,
        slot: usize,
        projection: &Projection,
        floor: &[bool],
    ) {
        for (age, kind) in [(1, 2), (0, 1)] {
            if let Some(ghost) = state.effects.trail[slot][age] {
                self.ghost(frame, ghost, kind, projection, state.effects.exchanged);
            }
        }
        let disc = &state.discs[slot];
        if disc.simulated() {
            let size_depth = state.effects.size_depth[slot];
            self.disc(
                frame,
                disc,
                size_depth,
                projection,
                floor,
                state.effects.exchanged,
            );
        }
    }

    fn ghost(
        &self,
        frame: &mut Frame,
        ghost: Ghost,
        kind: usize,
        projection: &Projection,
        exchanged: bool,
    ) {
        if let Some(at) = projection.project(ghost.x, ghost.height, ghost.depth)
            && let Some(rows) = self.picture(ghost.size_depth, kind, at.0)
            && let Some(base) = screen_byte(at.0, at.1)
        {
            self.paint(frame, rows, base, kind, ghost.owner, exchanged);
        }
    }

    fn disc(
        &self,
        frame: &mut Frame,
        disc: &DiscSlot,
        size_depth: i16,
        projection: &Projection,
        floor: &[bool],
        exchanged: bool,
    ) {
        let Some(at) = projection.project(disc.world_x, disc.world_y, disc.world_z) else {
            return;
        };
        let Some(rows) = self.picture(size_depth, 0, at.0) else {
            return;
        };
        if let Some((x, y)) = projection.project(disc.world_x, FLOOR_HEIGHT, disc.world_z)
            && y < SHADOW_LIMIT
            && let Some(base) = screen_byte(x, y)
        {
            // $12784-$127b0: both low planes' words get data AND floor.
            for (r, row) in rows.iter().enumerate() {
                for i in 0..PIXELS {
                    if row.data >> (31 - i) & 1 == 0 {
                        continue;
                    }
                    for p in 0..SHADOW_PLANES {
                        if let Some((at, to)) = pixel(base, r, i / 16, p, i % 16)
                            && floor[at]
                        {
                            frame.pixels[at] |= 1 << to;
                        }
                    }
                }
            }
        }
        if let Some(base) = screen_byte(at.0, at.1) {
            self.paint(frame, rows, base, 0, disc.aim, exchanged);
        }
    }
}

/// The lines of the screen, which is what the original's table at `$6aba`
/// holds offsets for.
const SCREEN_LINES: i16 = 200;
/// Bytes of a line of the four-plane screen, and of the screen.
const LINE_BYTES: i32 = 160;
const SCREEN_BYTES: i32 = 32000;

/// The screen byte of the first group of a picture at `(x, y)`: the 16-pixel
/// boundary left of `x`, on line `y`. A row that starts near the right edge
/// runs on into the next line, as the original's writes do.
///
/// `None` for a `y` off the screen. The original indexes `$6aba` with it all
/// the same; no disc or mark in a court projects there.
pub fn screen_byte(x: i16, y: i16) -> Option<i32> {
    (0..SCREEN_LINES)
        .contains(&y)
        .then(|| i32::from(y) * LINE_BYTES + i32::from((x & !15) >> 1))
}

/// The pixel bit `bit` (0 the leftmost) of the screen word `group` groups and
/// `plane` planes past byte `at`, `row` lines further down: its place in the
/// frame and its plane. `None` outside the screen.
pub fn pixel(at: i32, row: usize, group: usize, plane: usize, bit: usize) -> Option<(usize, u8)> {
    let byte = at + LINE_BYTES * row as i32 + 8 * group as i32 + 2 * plane as i32;
    if !(0..SCREEN_BYTES).contains(&byte) {
        return None;
    }
    let byte = byte as usize;
    let frame = byte / 160 * WIDTH + byte % 160 / 8 * 16 + bit;
    Some((frame, (byte % 8 / 2) as u8))
}
