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
use disc_core::effects::{IMPACT_HOLD, IMPACT_SHOWN, Impact, NEAR_HIT_SHOWN, Wall};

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
/// `$12a22`: further right than this, a mark without a layer is not drawn.
/// `$12b2a` (the marks with one) has no right bound.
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
        let shown = usize::from(mark.age / IMPACT_HOLD);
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
/// original bails out: `$12a1e`-`$12a26` (`$12a0c`, no layer: `x` in 0..=300),
/// `$12b3c`-`$12b48` (`$12b2a`, layered: `x` and `y` from 0, nothing on the
/// right, so a picture near the right edge runs on into the next lines).
fn placed(picture: &Mark, at: (i16, i16), layered: bool) -> Option<(i16, i16)> {
    let x = at.0.wrapping_add(picture.dx as i16);
    let y = at.1.wrapping_add(picture.dy as i16);
    let off = if layered {
        y < 0
    } else {
        i32::from(x) > MARK_RIGHT
    };
    (x >= 0 && !off).then_some((x, y))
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

    use super::*;
    use crate::gfx::{Art as Pictures, SpriteAtlas};

    struct Setup {
        sprites: SpriteAtlas,
        pictures: Pictures,
    }

    fn setup() -> Setup {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/disch/DSC");
        let image = DiskImage::open(path).expect("the tracked disk image");
        let pictures = Pictures::decode(&image).unwrap();
        Setup {
            sprites: SpriteAtlas::load(&pictures),
            pictures,
        }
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
                    assert!(
                        (0..=usize::from(age as u8 / IMPACT_HOLD)).all(fits),
                        "{line}"
                    );
                    kept += 1;
                }
            }
        }
        assert!(kept > 300 && cut > 0, "{kept} {cut}");
    }

    /// `disc_core::effects::first_picture_off`, which frees a mark's slot,
    /// against the game's own projection and picture offsets at every place a
    /// mark is made.
    #[test]
    fn the_marks_the_core_cuts_are_the_art_s() {
        let s = setup();
        let art = s.pictures.effects.art.as_ref().expect("art");
        // (wall, x, depth, layer): the side walls at every depth, a disc's
        // x bounds and a walking player's; the near and far walls across.
        let mut marks: Vec<(Wall, i16, i16, i16)> = Vec::new();
        for depth in 0..80 {
            marks.extend([0, 155, 159].map(|x| (Wall::Side, x, depth, depth)));
        }
        for x in 0..160 {
            marks.extend([
                (Wall::Near, x, 0, 0),
                (Wall::Far, x, 79, 79),
                (Wall::Far, x, 79, 0),
            ]);
        }
        for (wall, x, depth, layer) in marks {
            let list = MARK_LISTS.iter().position(|&(w, _)| w == wall).unwrap();
            for height in 60..100 {
                let at = s.sprites.projection.project(x, height, depth).unwrap();
                let off = art.marks[list].iter().position(|p| {
                    let (left, top) = (i32::from(at.0) + p.dx, i32::from(at.1) + p.dy);
                    left < 0 || (layer == 0 && left > MARK_RIGHT) || (layer != 0 && top < 0)
                });
                let mark = Impact {
                    wall,
                    x,
                    height,
                    depth,
                    layer,
                    age: 0,
                };
                assert_eq!(
                    disc_core::effects::first_picture_off(&mark).map(usize::from),
                    off,
                    "{mark:?}"
                );
            }
        }
    }
}
