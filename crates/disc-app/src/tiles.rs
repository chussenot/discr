//! The floors and the far wall, drawn as the original draws them.
//!
//! The original keeps the backdrop with the tiles in it in a restore buffer
//! (`$1571c`, built by `$121d0` at a round's start) and changes it only where
//! a tile changes. Here the same picture is built from the tile banks every
//! frame, and the three effects are drawn over it in the main loop's order:
//!
//! | original | effect | what it is drawn from |
//! |---|---|---|
//! | `$14f38`, slots `$76de` | a far wall tile breaks: 5 pictures of 8 iterations | the far collapse |
//! | `$14980`, slots `$775e` | the far floor tile dissolves over 48 iterations | the far collapse |
//! | `$14eb6`, slots `$769e` | a far wall tile is hit and survives: 4 iterations of a flash | [`WallHits`] |
//! | `$14ba4`, slots `$779e` | the near floor tile dissolves | the near collapse |
//! | `$12438` | the mid-court barrier: 8 pictures, dithered in and out | `state.bonus` |
//!
//! Every picture, position and mask comes from the game's own tables in the
//! resident image. The near player's wall is behind the viewer and has no
//! tiles on screen; what a hit on it shows (`$a484`) is an impact effect.

use std::rc::Rc;

use disc_core::tile::{COLLAPSE_FRAMES, Collapse, WALK_COPY_OFFSET};
use disc_core::{GameState, TILE_CELLS, TILE_TYPE_DESTROYED, Tile};

use crate::frame::{Frame, HEIGHT, WIDTH};
use crate::gfx::decode_planar;

/// Wall tiles of a bank and floor tiles of a bank: cells 1..8 and their walk
/// copies 9..16.
const TILES: usize = WALK_COPY_OFFSET;
/// Table of the wall pictures, one list per tile type, by hit points (`$121f2`).
const WALL_PICTURES: usize = 0x501C;
/// Table of the lists a surviving hit flashes, one per tile type (`$9f0a`).
const FLASH_LISTS: usize = 0x5088;
/// The pictures of a wall tile breaking (`$a128`).
const BREAK_LIST: usize = 0x5E58;
/// Screen offsets of the wall tiles: one long per cell (`$9efe`).
const WALL_OFFSETS: usize = 0x9F3A;
/// Per cell, the far floor tile's geometry and its dissolve masks (`$a144`).
const FAR_FLOOR: usize = 0xA18C;
/// The same for the near floor (`$a392`).
const NEAR_FLOOR: usize = 0xA3EC;
/// The barrier's animation list, `$6e18`: 32 entries, then a loop.
const BARRIER_LIST: usize = 0x4F94;
/// Its appearing dither, `$6e20`: 16 words per step, 8 steps (`$ee6`..`$fc6`).
const BARRIER_DITHER: usize = 0xEE6;
/// Its rows (`$124da`).
const BARRIER_ROWS: usize = 38;
/// The x projection (`$59952`) at depth 40 (`$7abe[40]` = 3200).
const BARRIER_X: usize = 0x59952 + 3200;
/// The screen line at depth 40 and height 70: `$5b252 + $7b5e[40] + 70 - 60`.
const BARRIER_Y: usize = 0x5B252 + 1600 + 10;
/// The hit points `$121fe` draws at most.
const TOP_HP: i16 = 7;
/// Tile types that have wall pictures.
const TYPES: [u16; 2] = [1, 2];
/// Bit 7 of the hit-point word: a bonus sits on the tile (`$9f76`).
const BONUS_FLAG: i16 = 0x80;
/// Iterations a surviving hit flashes (`$5e30`/`$5e44` hold four entries).
const FLASH_PASSES: u16 = 4;
/// Iterations the flash's slot writes the new picture (`$14ebe`, `$ff + 3`).
const SETTLE_PASSES: u16 = 2;
/// The slots of `$769e`.
const FLASH_SLOTS: usize = 4;

/// Colour indices of a rectangle, row by row.
#[derive(Debug)]
struct Pixels {
    width: usize,
    indices: Vec<u8>,
}

impl Pixels {
    /// (`x`, `y`, index) of each pixel, from (`left`, `top`).
    fn at(&self, (left, top): (usize, usize)) -> impl Iterator<Item = (usize, usize, u8)> + '_ {
        self.indices
            .iter()
            .enumerate()
            .map(move |(i, &c)| (left + i % self.width, top + i / self.width, c))
    }
}

/// One floor tile: where it lies, its picture (index 0 is transparent) and the
/// pixels each step of its collapse gives back to the backdrop.
#[derive(Debug)]
struct FloorTile {
    origin: (usize, usize),
    picture: Pixels,
    masks: Vec<Pixels>,
}

#[derive(Debug)]
struct Art {
    /// Top left of each wall tile, cells 1..8.
    walls: [(usize, usize); TILES],
    /// Per type of [`TYPES`], per hit points 1..=7.
    pictures: [Vec<Pixels>; 2],
    /// Per type of [`TYPES`].
    flashes: [Vec<Pixels>; 2],
    breaks: Vec<Pixels>,
    barrier: Barrier,
    far: Vec<FloorTile>,
    near: Vec<FloorTile>,
}

/// The barrier's pictures and where the game's projection puts them.
#[derive(Debug)]
struct Barrier {
    /// One per entry of the animation list: colour indices of 32 x 38, `None`
    /// where the mask keeps the background.
    pictures: Vec<Vec<Option<u8>>>,
    dither: [[u16; 16]; 8],
    /// Left edge for each barrier x, in steps of 16.
    left: [usize; 8],
    top: usize,
}

/// The tiles' pictures. Cheap to clone. [`TileArt::default`] (nothing is
/// drawn) is for `#[cfg(test)]` only.
#[derive(Clone, Debug, Default)]
pub struct TileArt {
    art: Option<Rc<Art>>,
}

impl TileArt {
    /// Read the pictures out of `memory`, the image's resident memory.
    pub fn load(memory: &[u8]) -> Result<Self, String> {
        let m = Memory(memory);
        let wall = |address| m.picture(address, 2, 16, 4);
        let mut walls = [(0, 0); TILES];
        for (i, at) in walls.iter_mut().enumerate() {
            *at = origin(usize::from(m.word(WALL_OFFSETS + 4 * (i + 1) + 2)?))?;
        }
        let mut pictures = [Vec::new(), Vec::new()];
        let mut flashes = [Vec::new(), Vec::new()];
        for (slot, tile_type) in TYPES.into_iter().enumerate() {
            let table = m.pointer(WALL_PICTURES + 4 * usize::from(tile_type))?;
            for hp in 1..=TOP_HP as usize {
                pictures[slot].push(wall(m.pointer(table + 4 * hp)?)?);
            }
            for address in m.list(m.pointer(FLASH_LISTS + 4 * usize::from(tile_type))?)? {
                flashes[slot].push(wall(address)?);
            }
        }
        let breaks = m
            .list(BREAK_LIST)?
            .into_iter()
            .map(wall)
            .collect::<Result<_, _>>()?;
        let floor = |table: usize| -> Result<Vec<FloorTile>, String> {
            (1..=TILES)
                .map(|cell| m.floor_tile(table + 8 * cell))
                .collect()
        };
        Ok(Self {
            art: Some(Rc::new(Art {
                barrier: m.barrier()?,
                walls,
                pictures,
                flashes,
                breaks,
                far: floor(FAR_FLOOR)?,
                near: floor(NEAR_FLOOR)?,
            })),
        })
    }

    /// Where the far wall's tile `cell` (1..=8) has its top left corner.
    #[must_use]
    pub fn wall_origin(&self, cell: usize) -> Option<(usize, usize)> {
        self.art.as_ref()?.walls.get(cell.checked_sub(1)?).copied()
    }

    /// Draw the barrier while `$6e17` is `$ff` (`$12438`).
    ///
    /// Which picture of the animation is up is not the original's: the ST steps
    /// the list once per draw, and here it follows the barrier's life.
    pub fn draw_barrier(&self, frame: &mut Frame, state: &GameState) {
        let bonus = &state.bonus;
        let Some(art) = &self.art else { return };
        if bonus.barrier != 0xff {
            return;
        }
        let barrier = &art.barrier;
        let age = usize::from(250u16.saturating_sub(bonus.life));
        let picture = &barrier.pictures[age % barrier.pictures.len()];
        let dither = &barrier.dither[usize::from(bonus.grown.min(7))];
        let left = barrier.left[usize::from(bonus.pos >> 4 & 7)];
        for (i, pixel) in picture.iter().enumerate() {
            let (x, y) = (i % 32, i / 32);
            if let Some(c) = *pixel
                && dither[y % 16] & (0x8000 >> (x % 16)) != 0
            {
                set(frame, left + x, barrier.top + y, c);
            }
        }
    }

    /// Draw `state`'s tiles on `frame`, which holds the bare backdrop.
    pub fn draw(&self, frame: &mut Frame, state: &GameState, hits: &WallHits) {
        let Some(art) = &self.art else { return };
        let backdrop = frame.pixels.clone();

        // The restore buffer, in `$121d0`'s order.
        for (i, &origin) in art.walls.iter().enumerate() {
            if let Some(picture) = art.wall(state.tiles_far[i + 1]) {
                put(frame, origin, picture);
            }
        }
        for (tiles, bank) in [(&art.far, &state.tiles_far), (&art.near, &state.tiles)] {
            for (i, tile) in tiles.iter().enumerate() {
                if bank[i + 1 + WALK_COPY_OFFSET].tile_type != TILE_TYPE_DESTROYED {
                    for (x, y, c) in tile.picture.at(tile.origin) {
                        if c != 0 {
                            set(frame, x, y, c);
                        }
                    }
                }
            }
        }

        // `$a1d4`: the breaking wall tiles, then the far floor's collapses.
        for (cell, step) in steps(&state.collapse_far) {
            if let Some(picture) = art.breaks.get(step) {
                put(frame, art.walls[cell], picture);
            }
        }
        for (cell, step) in steps(&state.collapse_far) {
            dissolve(frame, &backdrop, &art.far[cell], step);
        }
        // `$a0f2`: the hits.
        for hit in hits.slots.iter().flatten().chain(&hits.broken) {
            let picture = match hit.passes {
                0 => art.wall(hit.before),
                1..=FLASH_PASSES => art.of_type(&art.flashes, hit.after.tile_type, hit.passes - 1),
                _ => art.wall(hit.after),
            };
            if let Some(picture) = picture {
                put(frame, art.walls[hit.cell - 1], picture);
            }
        }
        // `$a4bc`: the near floor's collapses.
        for (cell, step) in steps(&state.collapse) {
            dissolve(frame, &backdrop, &art.near[cell], step);
        }
    }

    /// The floor mask at `$6ae80`, one flag per pixel: where a floor tile's
    /// picture lies and has not dissolved yet. The shadows are drawn on it.
    /// (`$121d0` sets the wall tiles in it too; no shadow reaches them.)
    #[must_use]
    pub fn floor_mask(&self, state: &GameState) -> Vec<bool> {
        let mut mask = vec![false; WIDTH * HEIGHT];
        let Some(art) = &self.art else { return mask };
        for (tiles, bank, collapse) in [
            (&art.far, &state.tiles_far, &state.collapse_far),
            (&art.near, &state.tiles, &state.collapse),
        ] {
            for (i, tile) in tiles.iter().enumerate() {
                if bank[i + 1 + WALK_COPY_OFFSET].tile_type != TILE_TYPE_DESTROYED {
                    for (x, y, c) in tile.picture.at(tile.origin) {
                        mask[y * WIDTH + x] |= c != 0;
                    }
                }
            }
            for (cell, step) in steps(collapse) {
                let tile = &tiles[cell];
                if let Some(gone) = tile.masks.get(step) {
                    for (x, y, bit) in gone.at(tile.origin) {
                        mask[y * WIDTH + x] &= bit == 0;
                    }
                }
            }
        }
        mask
    }
}

impl Art {
    /// Entry `n` of the list of `tile_type`.
    fn of_type<'a>(
        &self,
        lists: &'a [Vec<Pixels>; 2],
        tile_type: u16,
        n: u16,
    ) -> Option<&'a Pixels> {
        let slot = TYPES.iter().position(|&t| t == tile_type)?;
        lists[slot].get(usize::from(n))
    }

    /// The picture of a wall tile; `None` for one that is gone.
    fn wall(&self, tile: Tile) -> Option<&Pixels> {
        let hp = (tile.hp & !BONUS_FLAG).min(TOP_HP);
        let n = u16::try_from(hp.checked_sub(1)?).ok()?;
        self.of_type(&self.pictures, tile.tile_type, n)
    }
}

fn set(frame: &mut Frame, x: usize, y: usize, c: u8) {
    frame.pixels[y * WIDTH + x] = c;
}

/// An opaque picture.
fn put(frame: &mut Frame, origin: (usize, usize), picture: &Pixels) {
    for (x, y, c) in picture.at(origin) {
        set(frame, x, y, c);
    }
}

/// Give the backdrop back where the mask of `step` is set (`$14c4a`).
fn dissolve(frame: &mut Frame, backdrop: &[u8], tile: &FloorTile, step: usize) {
    if let Some(mask) = tile.masks.get(step) {
        for (x, y, bit) in mask.at(tile.origin) {
            if bit != 0 {
                set(frame, x, y, backdrop[y * WIDTH + x]);
            }
        }
    }
}

/// (tile 0..8, entry of the mask list last drawn) of each collapse under way.
fn steps(slots: &[Option<Collapse>]) -> impl Iterator<Item = (usize, usize)> + '_ {
    slots.iter().flatten().filter_map(|c| {
        let tile = c.cell.checked_sub(1 + WALK_COPY_OFFSET)?;
        Some((tile, usize::from(drawn_step(c)?))).filter(|&(t, _)| t < TILES)
    })
}

/// Which entry of its 48 a collapse has on screen; `None` on the tick that
/// claimed it. disc-core counts its first step on that tick, where the
/// original draws from the next iteration on, hence the one.
fn drawn_step(c: &Collapse) -> Option<u16> {
    if c.busy & 0x80 == 0 {
        // The list ran out.
        Some(COLLAPSE_FRAMES - 1)
    } else {
        (COLLAPSE_FRAMES - 1).checked_sub(c.frames_left + 1)
    }
}

/// A wall tile's hit that the picture is still showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Hit {
    /// 1..=8.
    cell: usize,
    before: Tile,
    after: Tile,
    /// Iterations since the one that hit.
    passes: u16,
}

/// The far wall's recent hits: the original's `$769e` slots. They are
/// presentation only and not part of [`GameState`], so they are followed here
/// from one tick's banks to the next. A hit that changes nothing, on an
/// indestructible tile, cannot be seen this way and does not flash.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WallHits {
    slots: [Option<Hit>; FLASH_SLOTS],
    /// Tiles destroyed on the last tick: their old picture is still up.
    broken: Vec<Hit>,
}

impl WallHits {
    /// Take in one tick: the far bank before and after it, and the outer
    /// iterations it ran (one in untimed play).
    pub fn observe(
        &mut self,
        before: &[Tile; TILE_CELLS],
        after: &[Tile; TILE_CELLS],
        iterations: usize,
    ) {
        for _ in 0..iterations {
            self.broken.clear();
            for slot in &mut self.slots {
                if let Some(hit) = slot {
                    hit.passes += 1;
                    if hit.passes > FLASH_PASSES + SETTLE_PASSES {
                        *slot = None;
                    }
                }
            }
        }
        for cell in 1..=TILES {
            let (before, after) = (before[cell], after[cell]);
            let lost_hp = after.hp & !BONUS_FLAG < before.hp & !BONUS_FLAG;
            let lost_bonus = before.hp & !after.hp & BONUS_FLAG != 0;
            if before.tile_type == TILE_TYPE_DESTROYED || !(lost_hp || lost_bonus) {
                continue;
            }
            let hit = Hit {
                cell,
                before,
                after,
                passes: 0,
            };
            if after.tile_type == TILE_TYPE_DESTROYED {
                self.broken.push(hit);
            } else if let Some(slot) = self.slots.iter_mut().find(|s| s.is_none()) {
                *slot = Some(hit);
            }
        }
    }
}

/// The top left pixel of a screen offset (160 bytes a line, 8 bytes per 16
/// pixels).
fn origin(offset: usize) -> Result<(usize, usize), String> {
    let at = (offset % 160 * 2, offset / 160);
    if at.1 < HEIGHT {
        Ok(at)
    } else {
        Err(format!("screen offset ${offset:X} is off the screen"))
    }
}

/// The resident image, read as the 68000 reads it.
struct Memory<'a>(&'a [u8]);

impl Memory<'_> {
    fn bytes(&self, at: usize, len: usize) -> Result<&[u8], String> {
        self.0
            .get(at..at + len)
            .ok_or_else(|| format!("tiles: ${at:X} is outside memory"))
    }

    fn word(&self, at: usize) -> Result<u16, String> {
        let b = self.bytes(at, 2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    fn pointer(&self, at: usize) -> Result<usize, String> {
        let b = self.bytes(at, 4)?;
        match u32::from_be_bytes([b[0], b[1], b[2], b[3]]) {
            0 => Err(format!("tiles: null pointer at ${at:X}")),
            p => Ok(p as usize),
        }
    }

    /// The longs at `at` up to the zero that ends them.
    fn list(&self, at: usize) -> Result<Vec<usize>, String> {
        let mut list = Vec::new();
        loop {
            let entry = at + 4 * list.len();
            if self.bytes(entry, 4)? == [0; 4] {
                return Ok(list);
            }
            list.push(self.pointer(entry)?);
        }
    }

    /// Per row two groups of 16 pixels, each `planes 0-1`, `planes 2-3` and
    /// the mask twice (`$124e6`).
    fn barrier(&self) -> Result<Barrier, String> {
        let mut pictures = Vec::new();
        for address in self.list(BARRIER_LIST)? {
            let mut picture = Vec::with_capacity(32 * BARRIER_ROWS);
            for group in 0..2 * BARRIER_ROWS {
                let at = address + 12 * group;
                let mut words = [0u16; 5];
                for (n, w) in words.iter_mut().enumerate() {
                    *w = self.word(at + 2 * n)?;
                }
                for bit in (0..16).rev() {
                    let index = (0..4).fold(0u8, |c, p| c | ((words[p] >> bit & 1) as u8) << p);
                    picture.push((words[4] >> bit & 1 == 0).then_some(index));
                }
            }
            pictures.push(picture);
        }
        let mut dither = [[0; 16]; 8];
        for (step, rows) in dither.iter_mut().enumerate() {
            for (row, word) in rows.iter_mut().enumerate() {
                *word = self.word(BARRIER_DITHER + 32 * step + 2 * row)?;
            }
        }
        // `$12460`-`$12482`: the projected x, from the screen's centre, cut to
        // a multiple of 16.
        let mut left = [0; 8];
        for (i, at) in left.iter_mut().enumerate() {
            let x = 16 * i;
            let sx = if x < 80 {
                160 - usize::from(self.bytes(BARRIER_X + 79 - x, 1)?[0])
            } else {
                160 + usize::from(self.bytes(BARRIER_X + x - 80, 1)?[0])
            };
            *at = sx & !15;
        }
        let top = usize::from(self.bytes(BARRIER_Y, 1)?[0]);
        if pictures.is_empty() || top + BARRIER_ROWS > HEIGHT {
            return Err("tiles: the barrier's tables do not decode".into());
        }
        Ok(Barrier {
            pictures,
            dither,
            left,
            top,
        })
    }

    fn picture(
        &self,
        at: usize,
        groups: usize,
        height: usize,
        planes: usize,
    ) -> Result<Pixels, String> {
        let bytes = self.bytes(at, groups * planes * 2 * height)?;
        let indices = decode_planar(bytes, groups, height, planes)
            .ok_or_else(|| format!("tiles: no picture at ${at:X}"))?;
        Ok(Pixels {
            width: 16 * groups,
            indices,
        })
    }

    /// `entry` holds the geometry record and the mask list. The record: picture,
    /// groups - 1, rows - 1, screen offset.
    fn floor_tile(&self, entry: usize) -> Result<FloorTile, String> {
        let geometry = self.pointer(entry)?;
        let groups = usize::from(self.word(geometry + 4)?) + 1;
        let height = usize::from(self.word(geometry + 6)?) + 1;
        let origin = origin(usize::from(self.word(geometry + 8)?))?;
        if origin.0 + 16 * groups > WIDTH || origin.1 + height > HEIGHT {
            return Err(format!(
                "tiles: the tile at ${geometry:X} leaves the screen"
            ));
        }
        let masks = self
            .list(self.pointer(entry + 4)?)?
            .into_iter()
            .map(|at| self.picture(at, groups, height, 1))
            .collect::<Result<_, _>>()?;
        Ok(FloorTile {
            origin,
            picture: self.picture(self.pointer(geometry)?, groups, height, 4)?,
            masks,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write;

    use disc_assets::DiskImage;
    use disc_core::tile::{COLLAPSE_SLOTS, collapse_step, damage};

    use super::*;
    use crate::backdrop::Backdrop;
    use crate::compose::court;
    use crate::frame::fixtures::{Record, records, records_of, sha256};
    use crate::frame::{SCREEN_BYTES, compare};

    const RESTORE: &str = include_str!("../../../tests/fixtures/tile_restore.ndjson");
    const FRAMES: &str = include_str!("../../../tests/fixtures/tile_frames.ndjson");
    /// The status bar, which `match-hud-and-screens` owns: inclusive.
    const HUD: [(usize, usize, usize, usize); 5] = [
        (1, 2, 69, 30),
        (136, 2, 181, 17),
        (208, 2, 317, 30),
        (159, 13, 159, 13),
        (159, 17, 159, 17),
    ];

    fn image() -> DiskImage {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/disch/DSC");
        DiskImage::open(path).expect("the tracked disk image")
    }

    fn memory() -> Vec<u8> {
        image().resident_image().unwrap()
    }

    fn assets() -> (Backdrop, TileArt) {
        let image = image();
        let memory = memory();
        let backdrop = Backdrop::load(&image, &memory, 15).unwrap();
        (backdrop, TileArt::load(&memory).unwrap())
    }

    fn unhex(text: &str) -> Vec<u8> {
        (0..text.len() / 2)
            .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).expect("hex"))
            .collect()
    }

    /// RAM from `lo` on, read at ST addresses.
    struct Ram {
        lo: usize,
        bytes: Vec<u8>,
    }

    impl Ram {
        fn word(&self, at: usize) -> u16 {
            let i = at - self.lo;
            u16::from_be_bytes([self.bytes[i], self.bytes[i + 1]])
        }

        fn long(&self, at: usize) -> usize {
            usize::from(self.word(at)) << 16 | usize::from(self.word(at + 2))
        }

        /// A tile bank; entry 0 of `$7616` is left as disc-core has it.
        fn bank(&self, base: usize) -> [Tile; TILE_CELLS] {
            std::array::from_fn(|i| Tile {
                tile_type: self.word(base + 8 * i),
                hp: self.word(base + 8 * i + 2) as i16,
            })
        }

        /// The collapse slots at `base`, as disc-core holds them: its own
        /// destroy and as many steps as the original's mask cursor shows.
        fn collapses(
            &self,
            memory: &[u8],
            base: usize,
            bank: usize,
            table: usize,
        ) -> [Option<Collapse>; COLLAPSE_SLOTS] {
            let rom = |at: usize| u32::from_be_bytes(memory[at..at + 4].try_into().unwrap());
            std::array::from_fn(|i| {
                let slot = base + 16 * i;
                let busy = (self.word(slot) >> 8) as u8;
                if busy == 0 {
                    return None;
                }
                let walk = (self.long(slot + 4) - bank) / 8;
                let list = rom(table + 8 * (walk - WALK_COPY_OFFSET) + 4) as usize;
                // $14c72: the cursor stops at the last entry.
                let passes = (self.long(slot + 12) - list) / 4 + usize::from(busy == 1);
                let mut slots = Default::default();
                let mut tiles = [Tile {
                    tile_type: 1,
                    hp: 1,
                }; TILE_CELLS];
                let mut events = Vec::new();
                damage(
                    &mut tiles,
                    walk - WALK_COPY_OFFSET,
                    1,
                    &mut slots,
                    &mut events,
                );
                for _ in 0..=passes {
                    collapse_step(&mut slots, &mut tiles, &mut events);
                }
                slots[0]
            })
        }
    }

    pub(crate) fn state_of(record: &Record, memory: &[u8]) -> GameState {
        let ram = Ram {
            lo: record.number("state_lo") as usize,
            bytes: unhex(record.field("state")),
        };
        GameState {
            tiles: ram.bank(0x7616),
            tiles_far: ram.bank(0x7596),
            collapse: ram.collapses(memory, 0x779E, 0x7616, NEAR_FLOOR),
            collapse_far: ram.collapses(memory, 0x775E, 0x7596, FAR_FLOOR),
            ..GameState::default()
        }
    }

    /// The barrier at x 16, compared once by hand with the screen the original
    /// draws (disc-oracle's `$78300` at frame 155 of
    /// `barrier_match.ndjson`'s run): every one of its 420 opaque pixels lies
    /// in 32 x 38 from (80, 101) and has the same colour index.
    #[test]
    fn the_barrier_is_drawn_where_the_original_draws_it() {
        let (_, art) = assets();
        let mut state = GameState::default();
        state.bonus.barrier = 0xff;
        state.bonus.pos = 16;
        state.bonus.grown = 7;
        state.bonus.life = 250;
        let drawn = |state: &GameState| {
            let mut frame = Frame::new();
            frame.pixels.fill(0xff);
            art.draw_barrier(&mut frame, state);
            (0..WIDTH * HEIGHT)
                .filter(|&i| frame.pixels[i] != 0xff)
                .map(|i| (i % WIDTH, i / WIDTH))
                .collect::<Vec<_>>()
        };
        let full = drawn(&state);
        assert_eq!(full.len(), 420);
        assert!(
            full.iter()
                .all(|&(x, y)| (80..112).contains(&x) && (101..139).contains(&y))
        );
        state.bonus.grown = 0;
        assert!(drawn(&state).len() < full.len(), "it appears dithered");
        state.bonus.barrier = 2;
        assert!(drawn(&state).is_empty(), "removed");
    }

    #[test]
    fn a_hit_shows_the_old_picture_then_flashes_then_the_new_one() {
        let tile = |tile_type, hp| {
            let mut bank = [Tile::default(); TILE_CELLS];
            bank[3] = Tile { tile_type, hp };
            bank
        };
        let (whole, struck) = (tile(1, 5), tile(1, 2));
        let mut hits = WallHits::default();
        hits.observe(&whole, &struck, 1);
        for passes in 0..=FLASH_PASSES + SETTLE_PASSES {
            let hit = hits.slots[0].expect("still shown");
            assert_eq!((hit.cell, hit.passes), (3, passes));
            assert_eq!((hit.before.hp, hit.after.hp), (5, 2));
            hits.observe(&struck, &struck, 1);
        }
        assert_eq!(hits, WallHits::default());
    }

    /// A round's new banks are no hit; a bonus taken off a tile is one.
    #[test]
    fn only_a_loss_is_a_hit() {
        let bank = |hp| [Tile { tile_type: 1, hp }; TILE_CELLS];
        let mut hits = WallHits::default();
        hits.observe(&bank(2), &bank(5), 1);
        hits.observe(&bank(5), &bank(5 | BONUS_FLAG), 1);
        assert_eq!(hits, WallHits::default());
        hits.observe(&bank(5 | BONUS_FLAG), &bank(5), 1);
        assert_eq!(hits.slots.iter().flatten().count(), FLASH_SLOTS);
    }

    /// Every type and hit points, drawn by the original's `$121d0` on an empty
    /// buffer.
    #[test]
    fn a_round_s_tiles_equal_the_original_s() {
        let (_, tiles) = assets();
        let records = records_of(RESTORE);
        assert_eq!(records.len(), 7);
        for r in records {
            let ram = Ram {
                lo: 0x7596,
                bytes: unhex(r.field("banks_7596")),
            };
            let state = GameState {
                tiles: ram.bank(0x7616),
                tiles_far: ram.bank(0x7596),
                ..GameState::default()
            };
            let mut frame = Frame::new();
            tiles.draw(&mut frame, &state, &WallHits::default());
            assert_eq!(sha256(&frame.pixels), r.field("index_sha256"), "{}", r.name);
        }
    }

    fn without_hud(mut frame: Frame) -> Frame {
        for (left, top, right, bottom) in HUD {
            frame.fill(
                left as i32,
                top as i32,
                (right - left + 1) as i32,
                (bottom - top + 1) as i32,
                0,
            );
        }
        frame
    }

    /// Hits, breaking walls and collapses, two at once, on both floors: every
    /// pixel outside the status bar is the original's.
    #[test]
    fn the_court_equals_the_original_s_while_tiles_are_hit() {
        let (backdrop, tiles) = assets();
        let memory = memory();
        let mut hits = WallHits::default();
        let (mut last, mut failures) = (None::<(String, u32, GameState)>, Vec::new());
        let records = records_of(FRAMES);
        assert_eq!(records.len(), 55);
        for r in records {
            let state = state_of(&r, &memory);
            let (programme, _) = r.name.rsplit_once('_').expect("name");
            let frame = r.number("frame");
            match &last {
                // Untimed: one iteration a frame.
                Some((p, at, before)) if p == programme => {
                    hits.observe(&before.tiles_far, &state.tiles_far, (frame - at) as usize);
                }
                // The first record of a programme: from the poked seed's banks.
                _ => {
                    hits = WallHits::default();
                    let seed = Ram {
                        lo: 0x7596,
                        bytes: unhex(r.field("banks_before")),
                    };
                    hits.observe(&seed.bank(0x7596), &state.tiles_far, frame as usize);
                }
            }
            let drawn = without_hud(court(&state, &backdrop, &tiles, &hits, None));
            // The indestructible tile's flash is not in the game state.
            let unseen = programme == "hit7" && (2..=5).contains(&frame);
            if (sha256(&drawn.pixels) == r.field("index_sha256")) == unseen {
                let theirs = r.original().map(|original| {
                    let mut original = without_hud(original);
                    original.palette = drawn.palette;
                    compare(&drawn, &original)
                });
                failures.push(format!("{}: {theirs:?}", r.name));
            }
            last = Some((programme.to_string(), frame, state));
        }
        assert!(failures.is_empty(), "{failures:#?}");
    }

    /// The reference frames of `frames.ndjson`, natural play: without the
    /// collapses, which the original draws on the screen only, the court is
    /// its restore buffer of that moment, all 64000 pixels of it.
    #[test]
    fn the_court_of_every_reference_frame_is_the_original_s() {
        let (backdrop, tiles) = assets();
        let memory = memory();
        for r in records() {
            let mut state = state_of(&r, &memory);
            state.collapse = Default::default();
            state.collapse_far = Default::default();
            let drawn = court(&state, &backdrop, &tiles, &WallHits::default(), None);
            assert_eq!(
                sha256(&drawn.pixels),
                r.field("restore_sha256"),
                "{}",
                r.name
            );
        }
    }

    /// The seed's restore buffer (`$1571c`) is the court of the seed's banks:
    /// backdrop and tiles, with no player or disc over them.
    #[test]
    fn the_court_is_the_seed_s_restore_buffer() {
        let path = std::env::var("DISCR_SEED").unwrap_or_else(|_| {
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../seeds/match_challenge.seed"
            )
            .into()
        });
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) => {
                writeln!(std::io::stderr(), "SKIPPED: seed court, {path}: {e}").expect("stderr");
                return;
            }
        };
        let (backdrop, tiles) = assets();
        let buffer = bytes[0x1571C..0x1571C + SCREEN_BYTES]
            .try_into()
            .expect("a screen");
        let theirs = Frame::from_screen(buffer, [[0; 16]; HEIGHT]);
        let ram = Ram { lo: 0, bytes };
        let state = GameState {
            tiles: ram.bank(0x7616),
            tiles_far: ram.bank(0x7596),
            ..GameState::default()
        };
        let drawn = court(&state, &backdrop, &tiles, &WallHits::default(), None);
        assert_eq!(drawn.pixels, theirs.pixels);
    }
}
