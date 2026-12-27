//! Marks on the walls, the near wall's flash and the bonus icon, drawn as the
//! original draws them.
//!
//! | original | drawn here | from |
//! |---|---|---|
//! | `$12b2a`, slots `$722e` | a mark under the players, not over floor tiles | [`disc_core::effects::Impact`] with a layer |
//! | `$1490c` | the bonus icon on the far wall | `state.bonus` |
//! | `$12a0c`, slots `$722e` | a mark at layer 0, over everything | [`disc_core::effects::Impact`] |
//! | `$14d74`/`$14e1a`, slots `$770e` | the near wall's 80 x 40 flash | [`disc_core::effects::NearHit`] |
//!
//! Every picture, size, offset and screen position comes from the game's own
//! tables in the resident image (`$4eb6`, `$4f00`, `$4f4a`, `$5efc`, `$a472`,
//! `$5028`, `$1d51c`).

use std::rc::Rc;

use disc_core::GameState;
use disc_core::effects::{IMPACT_SHOWN, Impact, NEAR_HIT_SHOWN, Wall};

use crate::discs::{pixel, screen_byte};
use crate::frame::{Frame, HEIGHT, WIDTH};
use crate::gfx::decode_planar;
use crate::project::Projection;

/// The animation lists of the marks, by [`Wall`]: five entries of 14 bytes.
const MARK_LISTS: [(Wall, usize); 3] = [
    (Wall::Side, 0x4F00),
    (Wall::Far, 0x4EB6),
    (Wall::Near, 0x4F4A),
];
const MARK_PICTURES: usize = 5;
const ENTRY_BYTES: usize = 14;
/// Iterations each picture stays (`+$0c` of an entry).
const HOLD: u8 = IMPACT_SHOWN / MARK_PICTURES as u8;
/// `$12a22`: further right than this, a mark is not drawn.
const MARK_RIGHT: i32 = 300;
/// The near flash's list, screen offsets by cell (`$a472`) and size.
const NEAR_LIST: usize = 0x5EFC;
const NEAR_OFFSETS: usize = 0xA472;
const NEAR_GROUPS: usize = 5;
const NEAR_ROWS: usize = 40;
/// Its colour by tile type, 1 and 2 (`$14d9c`, `$14e42`).
const NEAR_COLOURS: [u8; 2] = [5, 8];
/// Per bonus position: picture, screen offset, mask (`$9b08`).
const ICONS: usize = 0x5028;
/// The icon's masks, one per step of its appearing.
const ICON_MASKS: usize = 0x1D51C;
const ICON_MASK_BYTES: usize = 0x40;
const ICON_ROWS: usize = 16;
const ICON_STEPS: usize = 8;

/// One picture of a mark: lines of `groups` 16-pixel words, at each of
/// four shifts, offset from the point by `(dx, dy)`.
#[derive(Debug)]
struct Mark {
    dx: i32,
    dy: i32,
    groups: usize,
    /// Per shift: (data, mask) words.
    shifts: [Vec<(u16, u16)>; 4],
}

#[derive(Debug)]
struct Art {
    /// By [`MARK_LISTS`].
    marks: [Vec<Mark>; 3],
    /// Which pixels the near flash colours, per picture of its list.
    near: Vec<Vec<bool>>,
    near_origins: [(usize, usize); 8],
    /// Colour indices of each position's icon, and its top left corner.
    icons: [(Vec<u8>, (usize, usize)); 8],
    /// Per step: two words a row.
    icon_masks: Vec<[u16; 2 * ICON_ROWS]>,
}

/// The pictures. Cheap to clone. [`EffectArt::default`] (nothing is drawn) is
/// for `#[cfg(test)]` only.
#[derive(Clone, Debug, Default)]
pub struct EffectArt {
    art: Option<Rc<Art>>,
}

impl EffectArt {
    /// Read the pictures out of `memory`, the image's resident memory.
    pub fn load(memory: &[u8]) -> Result<Self, String> {
        let m = Memory(memory);
        let mut marks: [Vec<Mark>; 3] = Default::default();
        for (slot, (_, list)) in MARK_LISTS.into_iter().enumerate() {
            for n in 0..MARK_PICTURES {
                marks[slot].push(m.mark(list + ENTRY_BYTES * n)?);
            }
        }
        let mut near = Vec::new();
        for n in 0..usize::from(NEAR_HIT_SHOWN) {
            let at = m.long(NEAR_LIST + 4 * n)?;
            let mut picture = Vec::with_capacity(16 * NEAR_GROUPS * NEAR_ROWS);
            for i in 0..NEAR_GROUPS * NEAR_ROWS {
                let word = m.word(at + 2 * i)?;
                picture.extend((0..16).map(|bit| word & (0x8000 >> bit) != 0));
            }
            near.push(picture);
        }
        let mut near_origins = [(0, 0); 8];
        for (i, at) in near_origins.iter_mut().enumerate() {
            *at = origin(m.word(NEAR_OFFSETS + 2 * (i + 1))?, NEAR_ROWS)?;
        }
        let mut icons: [(Vec<u8>, (usize, usize)); 8] = Default::default();
        for (i, icon) in icons.iter_mut().enumerate() {
            let entry = m.long(ICONS + 4 * i)?;
            let pixels = m.bytes(m.long(entry)?, 16 * ICON_ROWS)?;
            let indices = decode_planar(pixels, 2, ICON_ROWS, 4)
                .ok_or("effects: a bonus icon does not decode")?;
            *icon = (indices, origin(m.word(entry + 4)?, ICON_ROWS)?);
        }
        let mut icon_masks = Vec::new();
        for step in 0..ICON_STEPS {
            let mut mask = [0; 2 * ICON_ROWS];
            for (i, word) in mask.iter_mut().enumerate() {
                *word = m.word(ICON_MASKS + ICON_MASK_BYTES * step + 2 * i)?;
            }
            icon_masks.push(mask);
        }
        Ok(Self {
            art: Some(Rc::new(Art {
                marks,
                near,
                near_origins,
                icons,
                icon_masks,
            })),
        })
    }

    /// `$ab42` (`over` false: the marks with a layer, drawn under the players
    /// and not over the floor `floor`) or `$ab64` (`over` true: the others).
    pub fn draw_marks(
        &self,
        frame: &mut Frame,
        state: &GameState,
        over: bool,
        projection: &Projection,
        floor: &[bool],
    ) {
        let Some(art) = &self.art else { return };
        for mark in state.effects.impacts.iter().flatten() {
            if (mark.layer == 0) == over {
                art.mark(frame, mark, projection, (!over).then_some(floor));
            }
        }
    }

    /// `$1490c`: the bonus icon while `$6e16` is `$ff`, through the mask of the
    /// step it has appeared to.
    pub fn draw_icon(&self, frame: &mut Frame, state: &GameState) {
        let bonus = &state.bonus;
        let Some(art) = &self.art else { return };
        if bonus.tile != 0xff {
            return;
        }
        let (indices, (left, top)) = &art.icons[usize::from(bonus.pos & 7)];
        let mask = &art.icon_masks[usize::from(bonus.grown).min(ICON_STEPS - 1)];
        for (i, &c) in indices.iter().enumerate() {
            let (x, y) = (i % 32, i / 32);
            if mask[2 * y + x / 16] & (0x8000 >> (x % 16)) != 0 {
                frame.pixels[(top + y) * WIDTH + left + x] = c;
            }
        }
    }

    /// `$a484`: the near wall's flashes.
    pub fn draw_near_hits(&self, frame: &mut Frame, state: &GameState) {
        let Some(art) = &self.art else { return };
        for hit in state.effects.near_hits.iter().flatten() {
            let Some(picture) = art.near.get(usize::from(hit.age)) else {
                continue;
            };
            let cell = usize::from(hit.cell).wrapping_sub(1);
            let kind = usize::from(hit.tile_type).wrapping_sub(1);
            let (Some(&(left, top)), Some(&colour)) =
                (art.near_origins.get(cell), NEAR_COLOURS.get(kind))
            else {
                continue;
            };
            let width = 16 * NEAR_GROUPS;
            for (i, _) in picture.iter().enumerate().filter(|&(_, &set)| set) {
                let (x, y) = (left + i % width, top + i / width);
                if x < WIDTH {
                    frame.pixels[y * WIDTH + x] = colour;
                }
            }
        }
    }
}

impl Art {
    fn mark(&self, frame: &mut Frame, mark: &Impact, to: &Projection, floor: Option<&[bool]>) {
        if mark.age >= IMPACT_SHOWN {
            return;
        }
        let list = MARK_LISTS.iter().position(|&(wall, _)| wall == mark.wall);
        let Some(list) = list.map(|l| &self.marks[l]) else {
            return;
        };
        let Some(at) = to.project(mark.x, mark.height, mark.depth) else {
            return;
        };
        let shown = usize::from(mark.age / HOLD);
        // The first picture off the screen ends the mark: its later pictures
        // are not drawn even where they would fit.
        let Some((picture, (x, y))) = list[..=shown]
            .iter()
            .map(|p| Some((p, placed(p, at, floor.is_some())?)))
            .collect::<Option<Vec<_>>>()
            .and_then(|pictures| pictures.last().copied())
        else {
            return;
        };
        let Some(base) = screen_byte(x, y) else {
            return;
        };
        let shift = &picture.shifts[(x as usize & 0xC) / 4];
        for (i, &(data, keep)) in shift.iter().enumerate() {
            let (group, row) = (i % picture.groups, i / picture.groups);
            for bit in 0..16 {
                for p in 0..4 {
                    let Some((at, to)) = pixel(base, row, group, p, bit) else {
                        continue;
                    };
                    if floor.is_some_and(|f| f[at]) {
                        continue;
                    }
                    let set = |word: u16| word & (0x8000 >> bit) != 0;
                    // And, Or, And, Or: planes 1 and 3 take the data.
                    if p % 2 == 1 {
                        if set(data) {
                            frame.pixels[at] |= 1 << to;
                        }
                    } else if !set(keep) {
                        frame.pixels[at] &= !(1 << to);
                    }
                }
            }
        }
    }
}

/// Where a mark's picture goes, its point projected to `at`; `None` where the
/// original bails out: `$12a1e`-`$12a26`, `$12b3c`-`$12b48`. Only `$12b2a`, the
/// routine of the marks with a layer, looks at `y`.
fn placed(picture: &Mark, at: (i16, i16), layered: bool) -> Option<(i16, i16)> {
    let x = at.0.wrapping_add(picture.dx as i16);
    let y = at.1.wrapping_add(picture.dy as i16);
    ((0..=MARK_RIGHT).contains(&i32::from(x)) && !(layered && y < 0)).then_some((x, y))
}

/// The top left pixel of a screen offset, for a picture of `rows` lines.
fn origin(offset: u16, rows: usize) -> Result<(usize, usize), String> {
    let at = (usize::from(offset % 160) * 2, usize::from(offset / 160));
    if at.1 + rows <= HEIGHT {
        Ok(at)
    } else {
        Err(format!(
            "effects: screen offset ${offset:X} is off the screen"
        ))
    }
}

/// The resident image, read as the 68000 reads it.
struct Memory<'a>(&'a [u8]);

impl Memory<'_> {
    fn bytes(&self, at: usize, len: usize) -> Result<&[u8], String> {
        self.0
            .get(at..at + len)
            .ok_or_else(|| format!("effects: ${at:X} is outside memory"))
    }

    fn word(&self, at: usize) -> Result<u16, String> {
        let b = self.bytes(at, 2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    fn long(&self, at: usize) -> Result<usize, String> {
        let b = self.bytes(at, 4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
    }

    /// An entry of a mark list: shift table, rows, dx, dy, the width flag.
    /// A picture is rows of groups of a data word and a mask long.
    fn mark(&self, entry: usize) -> Result<Mark, String> {
        let table = self.long(entry)?;
        let rows = usize::from(self.word(entry + 4)?);
        let offset = |at| Ok::<_, String>(i32::from(self.word(at)? as i16));
        let groups = if self.bytes(entry + 10, 1)?[0] == 0 {
            2
        } else {
            3
        };
        if rows == 0 || rows > HEIGHT {
            return Err(format!("effects: no mark at ${entry:X}"));
        }
        let mut shifts: [Vec<(u16, u16)>; 4] = Default::default();
        for (i, shift) in shifts.iter_mut().enumerate() {
            let at = self.long(table + 4 * i)?;
            for n in 0..rows * groups {
                shift.push((self.word(at + 6 * n)?, self.word(at + 6 * n + 4)?));
            }
        }
        Ok(Mark {
            dx: offset(entry + 6)?,
            dy: offset(entry + 8)?,
            groups,
            shifts,
        })
    }
}

#[cfg(test)]
mod tests {
    use disc_assets::DiskImage;
    use disc_core::effects::Hook;
    use disc_core::{DiscSlot, PlayerId};

    use super::*;
    use crate::backdrop::Backdrop;
    use crate::compose::match_frame;
    use crate::frame::fixtures::{Record, records_of, sha256};
    use crate::gfx::{Art as Pictures, SpriteAtlas};
    use crate::players::tests::{Cells, unhex};
    use crate::status::names;
    use crate::tiles::WallHits;
    use crate::tiles::tests::state_of;
    use disc_core::career::GameType;

    const FIXTURE: &str = include_str!("../../../tests/fixtures/effect_frames.ndjson");
    /// The status bar, which `match-hud-and-screens` draws: inclusive
    /// rectangles, as `scripts/capture_effect_frames.py` zeroes them.
    const HUD: [(usize, usize, usize, usize); 7] = [
        (70, 20, 75, 30),
        (190, 2, 207, 30),
        (1, 2, 69, 30),
        (136, 2, 181, 17),
        (208, 2, 317, 30),
        (159, 13, 159, 13),
        (159, 17, 159, 17),
    ];
    const OBJECTS: usize = 0x6E00;
    const TILES: usize = 0x7596;

    fn word(bytes: &[u8], at: usize) -> u16 {
        u16::from_be_bytes([bytes[at], bytes[at + 1]])
    }

    fn long(bytes: &[u8], at: usize) -> usize {
        usize::from(word(bytes, at)) << 16 | usize::from(word(bytes, at + 2))
    }

    /// A disc record's first `$1e` bytes.
    fn disc(bytes: &[u8]) -> DiscSlot {
        DiscSlot {
            world_x: word(bytes, 0) as i16,
            world_y: word(bytes, 2) as i16,
            world_z: word(bytes, 4) as i16,
            active: bytes[0x10],
            aim: if bytes[0x11] != 0 {
                PlayerId::One
            } else {
                PlayerId::Two
            },
            ..DiscSlot::default()
        }
    }

    /// The depth band of the table `disc+$1a` points to, as a depth.
    fn size_depth(bytes: &[u8]) -> i16 {
        ((long(bytes, 0x1A).saturating_sub(0x4A46) / 0xC0) * 20) as i16
    }

    /// The `marks` of a record: rows of nine numbers after a wall's name.
    fn marks(line: &str) -> Vec<(Wall, Vec<i32>)> {
        let at = line.find("\"marks\":[").expect("marks") + 9;
        let end = at + line[at..].find(",\"index_sha256\"").expect("a list end");
        line[at..end]
            .split('[')
            .skip(1)
            .map(|row| {
                let mut fields = row.trim_end_matches([']', ',']).split(',');
                let wall = match fields.next() {
                    Some("\"side\"") => Wall::Side,
                    Some("\"far\"") => Wall::Far,
                    Some("\"near\"") => Wall::Near,
                    other => panic!("no wall {other:?}"),
                };
                (wall, fields.map(|n| n.parse().expect("a number")).collect())
            })
            .collect()
    }

    struct Setup {
        backdrop: Backdrop,
        sprites: SpriteAtlas,
        pictures: Pictures,
        memory: Vec<u8>,
        cells: Cells,
    }

    fn setup() -> Setup {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/disch/DSC");
        let image = DiskImage::open(path).expect("the tracked disk image");
        let memory = image.resident_image().unwrap();
        let pictures = Pictures::decode(&image).unwrap();
        Setup {
            backdrop: Backdrop::load(&image, &memory, 15).unwrap(),
            sprites: SpriteAtlas::load(&pictures),
            cells: Cells::new(&memory),
            pictures,
            memory,
        }
    }

    /// The state a frame record holds. What the original keeps as screen
    /// positions is rebuilt by disc-core from the recorded world and checked
    /// against them.
    fn state(s: &Setup, r: &Record, line: &str) -> GameState {
        let objects = unhex(r.field("objects"));
        let tiles = unhex(r.field("state"));
        let players = unhex(r.field("players"));
        let at = |address: usize| usize::from(word(&objects, address - OBJECTS));
        let byte = |address: usize| objects[address - OBJECTS];
        let pointer = |address: usize| long(&objects, address - OBJECTS);
        let projection = &s.sprites.projection;

        let mut state = state_of(r, &s.memory);
        state.players = [0, 1].map(|who| s.cells.recorded(&players, who));

        // The discs, and the trails the last two passes left.
        let (older, newer) = (unhex(r.field("discs_2")), unhex(r.field("discs_1")));
        for slot in 0..8 {
            let record = 0x6E3E + 0x42 * slot - OBJECTS;
            state.discs[slot] = disc(&objects[record..]);
            for pass in [&older, &newer] {
                let bytes = &pass[0x1E * slot..];
                state.effects.size_depth[slot] = size_depth(bytes);
                state.effects.trail_pass(slot, &disc(bytes));
            }
            state.effects.size_depth[slot] = size_depth(&objects[record..]);
            // A free slot's records are stale, and it is not drawn.
            if !state.discs[slot].occupied() {
                state.effects.trail[slot] = [None; 2];
                continue;
            }
            for (age, ghost) in state.effects.trail[slot].iter().enumerate() {
                let trail = 0x704E + 0x3C * slot + 0x1E * age;
                let live = byte(trail + 4) & 0x80 != 0;
                assert_eq!(ghost.is_some(), live, "{} trail {slot}/{age}", r.name);
                let Some(ghost) = ghost else { continue };
                let (x, y) = projection
                    .project(ghost.x, ghost.height, ghost.depth)
                    .unwrap();
                assert_eq!(
                    (x as u16 as usize, y as u16 as usize),
                    (at(trail), at(trail + 2)),
                    "{} trail {slot}/{age}",
                    r.name
                );
                assert_eq!(ghost.owner == PlayerId::One, byte(trail + 8) != 0);
                let table = 0x4A46 + 0xC0 * (ghost.size_depth as usize / 20) + 0x40 * (age + 1);
                assert_eq!(pointer(trail + 0xA), table, "{} trail {slot}/{age}", r.name);
            }
        }

        for (slot, (wall, n)) in marks(line).into_iter().enumerate() {
            let [x, height, depth, layer, sx, sy, busy, k, count] = n[..] else {
                panic!("a mark of {n:?}");
            };
            let (x, height, depth) = (x as i16, height as i16, depth as i16);
            let (px, py) = projection.project(x, height, depth).unwrap();
            assert_eq!((px, py), (sx as i16, sy as i16), "{} mark", r.name);
            let age = match (busy, k) {
                (0xFF, 0) => 0,
                // Past the list's end the count is whatever follows it.
                (0xFF, 5) => 13,
                (0xFF, _) => 3 * k + 1 - count,
                (2, _) => IMPACT_SHOWN as i32 - 1,
                _ => IMPACT_SHOWN.into(),
            };
            state.effects.impacts[slot] = Some(Impact {
                wall,
                x,
                height,
                depth,
                layer: layer as i16,
                age: age as u8,
            });
        }

        for (slot, hit) in state.effects.near_hits.iter_mut().enumerate() {
            let base = 0x770E + 0x14 * slot - TILES;
            let live = tiles[base + 0x12];
            if live == 0 {
                continue;
            }
            let offset = word(&tiles, base);
            let cell = (1..=8u8)
                .find(|&c| word(&s.memory, NEAR_OFFSETS + 2 * usize::from(c)) == offset)
                .expect("a cell's offset");
            let tile_type = match long(&tiles, base + 2) {
                0x14D74 => 1,
                0x14E1A => 2,
                other => panic!("no near routine ${other:X}"),
            };
            let age = match live {
                0xFF => ((long(&tiles, base + 6) - NEAR_LIST) / 4 - 1) as u8,
                2 => NEAR_HIT_SHOWN - 1,
                _ => NEAR_HIT_SHOWN,
            };
            *hit = Some(disc_core::effects::NearHit {
                cell,
                tile_type,
                age,
            });
        }

        state.bonus.tile = byte(0x6E16);
        state.bonus.barrier = byte(0x6E17);
        state.bonus.pos = at(0x6E36) as u16;
        if state.bonus.tile != 0 {
            state.bonus.grown = ((pointer(0x6E20) - ICON_MASKS) / ICON_MASK_BYTES) as u8;
        }
        if state.bonus.barrier != 0 {
            state.bonus.grown = ((pointer(0x6E20) - 0xEE6) / 32) as u8;
            // `$6e18` names the entry the next draw shows.
            let next = (pointer(0x6E18) - 0x4F94) / 4;
            state.effects.barrier_draws = if next == 0 { 32 } else { next as u32 };
        }
        state
    }

    /// Every recorded frame, the reference frames of `frames.ndjson` among
    /// them, is the original's at every pixel outside the status bar.
    #[test]
    fn the_frames_equal_the_original_s() {
        let s = setup();
        let (mut frames, mut references, mut wrong) = (0, 0, Vec::new());
        let mut seen = [0; 6];
        for (r, line) in records_of(FIXTURE).into_iter().zip(FIXTURE.lines()) {
            if r.field("kind") != "frame" {
                continue;
            }
            // A surviving hit's flash is followed from tick to tick, not kept
            // in the state: `tile_frames.ndjson` covers it.
            let tiles = unhex(r.field("state"));
            if (0..4).any(|i| tiles[0x769E + 16 * i + 12 - TILES] != 0) {
                continue;
            }
            let state = state(&s, &r, line);
            for (n, shown) in seen.iter_mut().zip([
                state.effects.trail.iter().any(|t| t[1].is_some()),
                state.effects.impacts.iter().flatten().any(|i| i.layer != 0),
                state.effects.impacts.iter().flatten().any(|i| i.layer == 0),
                state.effects.near_hits[0].is_some(),
                state.bonus.tile == 0xff,
                state.bonus.barrier == 0xff,
            ]) {
                *n += u32::from(shown);
            }
            // The atlas remembers the last picture: none carries over.
            let sprites = SpriteAtlas::load(&s.pictures);
            let mut frame = match_frame(
                &state,
                &s.backdrop,
                &sprites,
                &s.pictures.tiles,
                &WallHits::default(),
                None,
                (&s.pictures.status, names(GameType::Challenge, [0, 0], 15)),
            );
            for (left, top, right, bottom) in HUD {
                for y in top..=bottom {
                    frame.pixels[y * WIDTH + left..=y * WIDTH + right].fill(0);
                }
            }
            if sha256(&frame.pixels) != r.field("index_sha256") {
                let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tmp/effects");
                std::fs::write(format!("{dir}/{}.mine", r.name), &frame.pixels).ok();
                wrong.push(r.name);
            }
            frames += 1;
            references += usize::from(r.name.starts_with("ref_"));
        }
        assert!(wrong.is_empty(), "{} of {frames}: {wrong:?}", wrong.len());
        assert_eq!(references, 7);
        assert!(frames > 75, "{frames}");
        assert!(seen.iter().all(|&n| n > 5), "{seen:?}");
    }

    /// `tests/fixtures/effect_runs.ndjson`: the original ends a mark at its
    /// first picture that falls off the screen (age `-1 - picture`), and no
    /// mark it keeps has had such a picture.
    #[test]
    fn a_mark_is_over_where_the_original_ends_it() {
        const RUNS: &str = include_str!("../../../tests/fixtures/effect_runs.ndjson");
        let s = setup();
        let art = s.pictures.effects.art.as_ref().expect("art");
        let (mut kept, mut cut) = (0, 0);
        for line in RUNS.lines() {
            let Some(from) = line.find("\"marks\":[") else {
                continue;
            };
            let end = line.find(",\"near\":").expect("a list end");
            // [slot, wall, x, height, depth, layer, age] each.
            for row in line[from + 9..end - 1].split('[').skip(1) {
                let fields: Vec<&str> = row.trim_end_matches([']', ',']).split(',').collect();
                let n = |i: usize| fields[i].parse::<i16>().expect("a number");
                let wall = match fields[1] {
                    "\"side\"" => Wall::Side,
                    "\"far\"" => Wall::Far,
                    _ => Wall::Near,
                };
                let list = MARK_LISTS.iter().position(|&(w, _)| w == wall).unwrap();
                let at = s.sprites.projection.project(n(2), n(3), n(4)).unwrap();
                let fits = |p: usize| placed(&art.marks[list][p], at, n(5) != 0).is_some();
                let age = n(6);
                if age < 0 {
                    let last = usize::try_from(-1 - age).unwrap();
                    assert!((0..last).all(fits) && !fits(last), "{line}");
                    cut += 1;
                } else if age < i16::from(IMPACT_SHOWN) {
                    assert!((0..=usize::from(age as u8 / HOLD)).all(fits), "{line}");
                    kept += 1;
                }
            }
        }
        assert!(kept > 300 && cut > 0, "{kept} {cut}");
    }

    /// `tests/fixtures/body_frames.ndjson`: a player struck walking and a
    /// faller, whole frames. The record holds each player's hook and counter as
    /// that iteration's draw found them; the draw is the simulation's.
    #[test]
    fn struck_and_falling_players_equal_the_original_s() {
        const BODIES: &str = include_str!("../../../tests/fixtures/body_frames.ndjson");
        let s = setup();
        let (mut frames, mut wrong, mut seen) = (0, Vec::new(), [0; 3]);
        for (r, line) in records_of(BODIES).into_iter().zip(BODIES.lines()) {
            let mut state = state(&s, &r, line);
            let at = line.find("\"bodies\":[").expect("bodies") + 10;
            let fields: Vec<&str> = line[at..]
                .split(['[', ']', ','])
                .filter(|f| !f.is_empty())
                .take(4)
                .collect();
            for (who, pair) in fields.as_chunks::<2>().0.iter().enumerate() {
                let hook = match pair[0] {
                    "\"stand\"" => Hook::Standing,
                    "\"silhouette\"" => Hook::Silhouette,
                    "\"behind\"" => Hook::Sinking { behind_floor: true },
                    "\"front\"" => Hook::Sinking {
                        behind_floor: false,
                    },
                    other => panic!("no hook {other}"),
                };
                seen[0] += u32::from(hook == Hook::Silhouette);
                seen[1] += u32::from(hook == Hook::Sinking { behind_floor: true });
                seen[2] += u32::from(
                    hook == Hook::Sinking {
                        behind_floor: false,
                    },
                );
                state.effects.bodies[who].hook = hook;
                state.effects.bodies[who].counter = pair[1].parse().expect("a counter");
            }
            // The draw: a player already gone was not stepped.
            state.effects.draw_bodies(&state.players.clone());
            let sprites = SpriteAtlas::load(&s.pictures);
            let mut frame = match_frame(
                &state,
                &s.backdrop,
                &sprites,
                &s.pictures.tiles,
                &WallHits::default(),
                None,
                (&s.pictures.status, names(GameType::Challenge, [0, 0], 15)),
            );
            for (left, top, right, bottom) in HUD {
                for y in top..=bottom {
                    frame.pixels[y * WIDTH + left..=y * WIDTH + right].fill(0);
                }
            }
            if sha256(&frame.pixels) != r.field("index_sha256") {
                let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tmp/bodies");
                std::fs::write(format!("{dir}/{}.mine", r.name), &frame.pixels).ok();
                wrong.push(r.name);
            }
            frames += 1;
        }
        assert!(wrong.is_empty(), "{} of {frames}: {wrong:?}", wrong.len());
        assert!(seen.iter().all(|&n| n > 5), "{seen:?}");
    }

    /// `tests/fixtures/exchanged_frames.ndjson`: two players, sides exchanged.
    #[test]
    fn exchanged_discs_equal_the_original_s() {
        const EXCHANGED: &str = include_str!("../../../tests/fixtures/exchanged_frames.ndjson");
        let s = setup();
        let (mut frames, mut wrong, mut twos) = (0, Vec::new(), [0; 2]);
        for (r, line) in records_of(EXCHANGED).into_iter().zip(EXCHANGED.lines()) {
            let mut state = state(&s, &r, line);
            state.effects.exchanged = true;
            let theirs = |owner| owner == PlayerId::Two;
            twos[0] += u32::from(state.discs.iter().any(|d| d.occupied() && theirs(d.aim)));
            twos[1] += u32::from(
                state
                    .effects
                    .trail
                    .iter()
                    .flatten()
                    .flatten()
                    .any(|g| theirs(g.owner)),
            );
            let sprites = SpriteAtlas::load(&s.pictures);
            let mut frame = match_frame(
                &state,
                &s.backdrop,
                &sprites,
                &s.pictures.tiles,
                &WallHits::default(),
                None,
                (&s.pictures.status, names(GameType::Challenge, [0, 0], 15)),
            );
            for (left, top, right, bottom) in HUD {
                for y in top..=bottom {
                    frame.pixels[y * WIDTH + left..=y * WIDTH + right].fill(0);
                }
            }
            if sha256(&frame.pixels) != r.field("index_sha256") {
                let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tmp/exchanged");
                std::fs::write(format!("{dir}/{}.mine", r.name), &frame.pixels).ok();
                wrong.push(r.name);
            }
            frames += 1;
        }
        assert!(wrong.is_empty(), "{} of {frames}: {wrong:?}", wrong.len());
        assert!(twos.iter().all(|&n| n > 5), "{twos:?}");
    }
}
