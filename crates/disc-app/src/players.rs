//! The two players, placed and drawn as the original's draw hooks do it
//! (`$12d30` player 1, `$14072` player 2): a shadow on the floor, then the
//! frame of the animation cell, at offsets from the player's projected point.
//!
//! The shadow (`$13f34`, `$14868`) ORs colour bits 0 and 1 into the screen,
//! only where the floor mask at `$6ae80` is set. Player 1's is three lines of
//! 48 pixels, player 2's one line of 32, each a picture per shift within a
//! 16-pixel group (tables `$4d46`, `$4d86`).
//!
//! Which hook a player is drawn by, and how far a faller has sunk, are
//! [`disc_core::effects::Body`]:
//!
//! * Struck while walking (`$130da`, `$141f6`): the shadow, then the
//!   picture's shape in colour 4.
//! * Falling (`$1334a`, `$138e4`, `$14324`, `$1455c`): no shadow; the picture
//!   moved down, cut at line 200 (player 1) or 26 lines under the projected
//!   point (player 2). `$1334a` and `$14324` draw it behind the floor, from
//!   line 143 and 111 on.

use std::rc::Rc;

use disc_core::effects::Shown;
use disc_core::{GameState, Player};

use crate::frame::{Frame, HEIGHT, WIDTH};
use crate::gfx::{Picture, SPRITE_OR, SPRITE_TRANSPARENT, SpriteAtlas};

/// A player's height above the floor's origin, `player+$04`: 99 for both, set
/// once (`$11482`, `$ccbe`) and never moved.
const HEIGHT_ABOVE: i16 = 99;
/// Pointers to player 1's shadow, one per shift 0..16.
const NEAR_SHADOWS: usize = 0x4D46;
/// Player 2's.
const FAR_SHADOWS: usize = 0x4D86;
/// The bits the shadow ORs in: it writes planes 0 and 1.
const SHADOW_BITS: u8 = 3;

/// The colour of a struck walker's shape: the hook sets plane 2 alone.
const SILHOUETTE: u8 = 4;
/// `$6cd8`: player 1's faller is cut at this line.
const NEAR_CUT: i32 = 200;
/// `$6d58`: player 2's, this far under the projected point.
const FAR_CUT: i32 = 26;
/// The first line on which the floor hides a faller behind it, per player
/// (`$6ae80 + $1658`, `+ $1158`).
const FLOOR_HIDES_FROM: [usize; 2] = [143, 111];

/// A shadow: rows of 16-pixel words, for each of the sixteen shifts.
#[derive(Debug, Default)]
struct Shadow {
    words_per_row: usize,
    shifts: Vec<Vec<u16>>,
}

/// Both players' shadows. Cheap to clone. [`Shadows::default`] (nothing is
/// drawn) is for `#[cfg(test)]` only.
#[derive(Clone, Debug, Default)]
pub struct Shadows {
    by_player: Rc<[Shadow; 2]>,
}

impl Shadows {
    /// Read the tables out of `memory`, the image's resident memory.
    pub fn load(memory: &[u8]) -> Result<Self, String> {
        let bytes = |at: usize, len: usize| {
            memory
                .get(at..at + len)
                .ok_or_else(|| format!("shadows: ${at:X} is outside memory"))
        };
        let read = |table: usize, words_per_row: usize, rows: usize| {
            let shifts = (0..16)
                .map(|shift| {
                    let p = bytes(table + 4 * shift, 4)?;
                    let at = u32::from_be_bytes([p[0], p[1], p[2], p[3]]) as usize;
                    Ok(bytes(at, 2 * words_per_row * rows)?
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|&w| u16::from_be_bytes(w))
                        .collect())
                })
                .collect::<Result<_, String>>()?;
            Ok::<_, String>(Shadow {
                words_per_row,
                shifts,
            })
        };
        Ok(Self {
            by_player: Rc::new([read(NEAR_SHADOWS, 3, 3)?, read(FAR_SHADOWS, 2, 1)?]),
        })
    }

    /// OR player `who`'s shadow into `frame` where `floor` is set. `(x, y)`
    /// is the projected point and `dx` the frame's horizontal offset.
    fn draw(&self, frame: &mut Frame, floor: &[bool], who: usize, (x, y): (i16, i16), dx: i16) {
        let shadow = &self.by_player[who];
        let at = i32::from(x) + i32::from(dx);
        // `$13f3e` keeps player 1's on the screen; player 2's has no such test.
        let (left, top) = match who {
            0 => ((at - 4).max(0), i32::from(y) - 1),
            _ => (at - 2, i32::from(y)),
        };
        if left < 0 {
            return;
        }
        let left = left as usize;
        let Some(words) = shadow.shifts.get(left % 16) else {
            return;
        };
        for (row, words) in words.chunks_exact(shadow.words_per_row).enumerate() {
            let Ok(line) = usize::try_from(top + row as i32) else {
                continue;
            };
            for (group, word) in words.iter().enumerate() {
                for bit in 0..16 {
                    let px = (left & !15) + 16 * group + bit;
                    if word & (0x8000 >> bit) == 0 || px >= WIDTH || line >= HEIGHT {
                        continue;
                    }
                    if floor[line * WIDTH + px] {
                        frame.pixels[line * WIDTH + px] |= SHADOW_BITS;
                    }
                }
            }
        }
    }
}

/// Draw player `who` (0 or 1) with `picture` at (`x`, `height`, `depth`) from
/// `player`, over the floor `floor`, the way `shown` says.
fn draw_one(
    frame: &mut Frame,
    who: usize,
    player: &Player,
    shown: Shown,
    picture: &Picture,
    sprites: &SpriteAtlas,
    floor: &[bool],
) {
    let Some((x, y)) = sprites
        .projection
        .project(player.world_x, HEIGHT_ABOVE, player.world_y)
    else {
        return;
    };
    let left = i32::from(x) + i32::from(picture.dx);
    let top = i32::from(y) + i32::from(picture.dy);
    // `$12dec`-`$13094`.
    match shown {
        Shown::Standing => {
            sprites.shadows.draw(frame, floor, who, (x, y), picture.dx);
            frame.blit(left, top, picture.width, &picture.indices);
        }
        Shown::Silhouette => {
            sprites.shadows.draw(frame, floor, who, (x, y), picture.dx);
            // The mask alone: the bits ORed in under it are not read.
            let shape: Vec<u8> = picture
                .indices
                .iter()
                .map(|&i| {
                    if i < SPRITE_OR {
                        SILHOUETTE
                    } else {
                        SPRITE_TRANSPARENT
                    }
                })
                .collect();
            frame.blit(left, top, picture.width, &shape);
        }
        Shown::Sinking { drop, behind_floor } => {
            let top = top + i32::from(drop);
            let cut = if who == 0 {
                NEAR_CUT
            } else {
                i32::from(y) + FAR_CUT
            };
            let width = usize::from(picture.width.max(1));
            let rows = usize::try_from(cut - top).unwrap_or(0);
            let mut cells: Vec<u8> = picture
                .indices
                .iter()
                .copied()
                .take(rows.saturating_mul(width))
                .collect();
            if behind_floor {
                for (i, cell) in cells.iter_mut().enumerate() {
                    let column = left + (i % width) as i32;
                    let line = top + (i / width) as i32;
                    if let (Ok(column), Ok(line)) = (usize::try_from(column), usize::try_from(line))
                        && column < WIDTH
                        && (FLOOR_HIDES_FROM[who]..HEIGHT).contains(&line)
                        && floor[line * WIDTH + column]
                    {
                        *cell = SPRITE_TRANSPARENT;
                    }
                }
            }
            frame.blit(left, top, picture.width, &cells);
        }
    }
}

/// Draw player `who` of `state`, unless its end sequence is over (`$6cab` no
/// longer negative: the hook draws nothing). `floor` is
/// [`crate::tiles::TileArt::floor_mask`].
pub fn draw(
    frame: &mut Frame,
    state: &GameState,
    who: usize,
    sprites: &SpriteAtlas,
    floor: &[bool],
) {
    let player = &state.players[who];
    if player.end_done {
        return;
    }
    if let Some(picture) = sprites.picture(who, player) {
        let shown = state.effects.bodies[who].shown;
        draw_one(frame, who, player, shown, picture, sprites, floor);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use disc_assets::DiskImage;
    use disc_core::player::{all_anims, idle_anim};
    use disc_core::{Player, PlayerId, Tile};

    use super::*;
    use crate::backdrop::Backdrop;
    use crate::compose::court;
    use crate::frame::fixtures::{Record, records_of, sha256};
    use crate::gfx::Art;
    use crate::tiles::WallHits;
    use crate::tiles::tests::state_of;

    const FIXTURE: &str = include_str!("../../../tests/fixtures/players.ndjson");

    pub(crate) fn unhex(text: &str) -> Vec<u8> {
        (0..text.len() / 2)
            .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).expect("hex"))
            .collect()
    }

    fn image() -> DiskImage {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/disch/DSC");
        DiskImage::open(path).expect("the tracked disk image")
    }

    /// The numbers of a JSON list, nested or not.
    fn numbers(record: &str) -> Vec<i32> {
        record
            .split(['[', ']', ','])
            .filter(|s| !s.is_empty())
            .map(|s| s.parse().expect("a number"))
            .collect()
    }

    /// The bracketed value of `key`: [`Record::field`] stops at a comma.
    fn list(line: &str, key: &str) -> Vec<i32> {
        let at = line.find(&format!("\"{key}\":[")).expect("a list") + key.len() + 3;
        let mut depth = 0;
        let end = line[at..]
            .find(|c| {
                depth += i32::from(c == '[') - i32::from(c == ']');
                depth == 0
            })
            .expect("closed");
        numbers(&line[at..=at + end])
    }

    /// Where the frame block of a blit record lies among the atlas' pictures:
    /// the original's `$6ce4` names its pixels, which are decoded at every cell
    /// that shows them.
    pub(crate) struct Cells {
        /// (cell, sequence start, cell number, frame block fields).
        all: Vec<(u32, u32, u8, [i64; 6])>,
    }

    impl Cells {
        pub(crate) fn new(memory: &[u8]) -> Self {
            let long = |at: u32| {
                let at = at as usize;
                u32::from_be_bytes(memory[at..at + 4].try_into().unwrap())
            };
            let word = |at: u32| {
                let at = at as usize;
                i64::from(i16::from_be_bytes(memory[at..at + 2].try_into().unwrap()))
            };
            let mut all = Vec::new();
            for anim in all_anims() {
                for n in 0..anim.holds.len() as u8 {
                    let cell = anim.start + 6 * u32::from(n);
                    let block = long(cell);
                    all.push((
                        cell,
                        anim.start,
                        n,
                        [
                            i64::from(long(block)),
                            word(block + 4),
                            word(block + 6),
                            word(block + 8),
                            i64::from(memory[block as usize + 20]),
                            i64::from(memory[block as usize + 21]),
                        ],
                    ));
                }
            }
            Self { all }
        }

        /// A player showing the block with `fields` (pixels, rows, dx, dy,
        /// width byte, plane byte).
        fn player(&self, fields: [i64; 6], x: i16, depth: i16) -> Option<Player> {
            let &(cell, base, n, _) = self.all.iter().find(|c| c.3 == fields)?;
            Some(Player {
                world_x: x,
                world_y: depth,
                anim_base: base,
                anim_cell: n,
                anim_shown: n,
                anim_cursor: cell,
                ..Player::default()
            })
        }

        /// Player `who` of the record's `players` bytes (`$6ca0..$6d90`).
        pub(crate) fn recorded(&self, ram: &[u8], who: usize) -> Player {
            let at = |address: usize, len: usize| {
                let i = address + 0x80 * who - 0x6CA0;
                ram[i..i + len]
                    .iter()
                    .fold(0i64, |v, &b| v << 8 | i64::from(b))
            };
            let signed = |v: i64| i64::from(v as u16 as i16);
            let fields = [
                at(0x6CE4, 4),
                at(0x6CD6, 2),
                signed(at(0x6CB6, 2)),
                signed(at(0x6CB8, 2)),
                at(0x6CB4, 1),
                at(0x6CB5, 1),
            ];
            let mut player = self
                .player(fields, at(0x6CA2, 2) as i16, at(0x6CA6, 2) as i16)
                .unwrap_or_else(|| panic!("no cell has the frame block {fields:?}"));
            player.end_done = at(0x6CAB, 1) < 0x80;
            player
        }
    }

    struct Setup {
        backdrop: Backdrop,
        sprites: SpriteAtlas,
        art: Art,
        memory: Vec<u8>,
        cells: Cells,
    }

    fn setup() -> Setup {
        let image = image();
        let memory = image.resident_image().unwrap();
        let art = Art::decode(&image).unwrap();
        Setup {
            // The seed's opponent has the third picture.
            backdrop: Backdrop::load(&image, &memory, 15).unwrap(),
            sprites: SpriteAtlas::load(&art),
            cells: Cells::new(&memory),
            art,
            memory,
        }
    }

    fn records() -> impl Iterator<Item = (Record, &'static str)> {
        records_of_kind("frame").into_iter()
    }

    fn records_of_kind(kind: &str) -> Vec<(Record, &'static str)> {
        let tag = format!("\"kind\":\"{kind}\"");
        records_of(FIXTURE)
            .into_iter()
            .zip(FIXTURE.lines())
            .filter(|(_, line)| line.contains(&tag))
            .collect()
    }

    /// Every picture the original put on the screen, where it put it.
    #[test]
    fn every_recorded_blit_is_where_the_projection_puts_it() {
        let s = setup();
        let mut seen = 0;
        for (r, _) in records_of_kind("blit") {
            let n = |key| r.field(key).parse::<i64>().expect("a number");
            let who = usize::from(r.field("of") == "p2");
            let fields = ["ptr", "h", "dx", "dy", "cb4", "cb5"].map(n);
            let player = s
                .cells
                .player(fields, n("x") as i16, n("z") as i16)
                .unwrap_or_else(|| panic!("no cell has the frame block {fields:?}"));
            let picture = s.sprites.picture(who, &player).expect("a picture");
            let (x, y) = s
                .art
                .projection
                .project(player.world_x, HEIGHT_ABOVE, player.world_y)
                .expect("on the court");
            assert_eq!(
                (i64::from(x + picture.dx), i64::from(y + picture.dy)),
                (n("left"), n("top")),
                "{} at {}, {}",
                r.field("of"),
                n("x"),
                n("z")
            );
            seen += 1;
        }
        assert!(seen > 500, "{seen}");
    }

    /// The pictures' rectangles, shadows included, in the original's finished
    /// frames: the same pixels. Frames with discs and effects in them are
    /// compared whole in [`crate::effects`].
    #[test]
    fn the_player_areas_equal_the_original_s() {
        let s = setup();
        let (mut frames, mut wrong) = (0, Vec::new());
        for (r, line) in records() {
            let ram = unhex(r.field("players"));
            let mut state = state_of(&r, &s.memory);
            state.players = [0, 1].map(|who| s.cells.recorded(&ram, who));
            let mut frame = court(
                &state,
                &s.backdrop,
                &s.art.tiles,
                &WallHits::default(),
                None,
            );
            // The bonus icon, under the players (`$9c36` before `$9d9c`).
            let bonus = unhex(r.field("bonus_6e00"));
            let long = |at: usize| {
                u32::from_be_bytes(bonus[at - 0x6E00..][..4].try_into().unwrap()) as usize
            };
            state.bonus.tile = bonus[0x16];
            state.bonus.pos = u16::from(bonus[0x37]);
            if state.bonus.tile == 0xff {
                state.bonus.grown = ((long(0x6E20) - 0x1D51C) / 0x40) as u8;
            }
            // The atlas remembers the last picture: none carries over.
            let sprites = SpriteAtlas::load(&s.art);
            sprites.effects.draw_icon(&mut frame, &state);
            let floor = s.art.tiles.floor_mask(&state);
            // The farther first, player 2 first at one depth (`$9e44`).
            let order = if state.players[0].world_y > state.players[1].world_y {
                [0, 1]
            } else {
                [1, 0]
            };
            for who in order {
                draw(&mut frame, &state, who, &sprites, &floor);
            }
            let mut inside = std::collections::BTreeSet::new();
            for &[left, top, width, height] in list(line, "rects").as_chunks::<4>().0 {
                for y in top.max(0)..(top + height).min(HEIGHT as i32) {
                    for x in left.max(0)..(left + width).min(WIDTH as i32) {
                        inside.insert(y * WIDTH as i32 + x);
                    }
                }
            }
            let pixels: Vec<u8> = inside.iter().map(|&i| frame.pixels[i as usize]).collect();
            if sha256(&pixels) != r.field("sha256") {
                let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tmp/players");
                std::fs::write(format!("{dir}/{}.mine", r.name), &frame.pixels).ok();
                wrong.push(r.name);
            }
            frames += 1;
        }
        assert!(frames > 70, "{frames}");
        assert!(wrong.is_empty(), "{} of {frames}: {wrong:?}", wrong.len());
    }

    /// While a new sequence has copied no frame block, the old one stays up,
    /// as `$6ce4` does.
    #[test]
    fn a_new_sequence_keeps_the_last_picture_until_it_has_one() {
        let s = setup();
        let idle = idle_anim(PlayerId::One);
        let other = all_anims().find(|a| a.start != idle.start).unwrap();
        let mut player = Player::default();
        disc_core::player::enter_anim(&mut player, idle);
        disc_core::player::anim_tick(&mut player);
        let before = s.sprites.picture(0, &player).unwrap().clone();
        disc_core::player::enter_anim(&mut player, *other);
        assert_eq!(s.sprites.picture(0, &player), Some(&before));
    }

    /// The floor mask against the original's own at `$6ae80`, one bit per
    /// pixel, from the line under the wall down. Needs the seed; says
    /// `SKIPPED` without.
    #[test]
    fn the_floor_mask_is_the_original_s() {
        use std::io::Write;
        let path = std::env::var("DISCR_SEED").unwrap_or_else(|_| {
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../seeds/match_challenge.seed"
            )
            .into()
        });
        let ram = match std::fs::read(&path) {
            Ok(ram) => ram,
            Err(e) => {
                writeln!(std::io::stderr(), "SKIPPED: floor mask, {path}: {e}").expect("stderr");
                return;
            }
        };
        let s = setup();
        let word = |at: usize| u16::from_be_bytes([ram[at], ram[at + 1]]);
        let bank = |base: usize| {
            std::array::from_fn(|i| Tile {
                tile_type: word(base + 8 * i),
                hp: word(base + 8 * i + 2) as i16,
            })
        };
        let state = GameState {
            tiles: bank(0x7616),
            tiles_far: bank(0x7596),
            ..GameState::default()
        };
        let mask = s.art.tiles.floor_mask(&state);
        for i in 108 * WIDTH..WIDTH * HEIGHT {
            let bit = ram[0x6AE80 + i / 8] & (0x80 >> (i % 8)) != 0;
            assert_eq!(mask[i], bit, "pixel {}, {}", i % WIDTH, i / WIDTH);
        }
    }
}
