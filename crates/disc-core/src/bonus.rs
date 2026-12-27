//! Bonus tiles and the powers they give. OpenSpec change `bonus-system`.
//!
//! Everything here is measured in `tests/fixtures/bonus_probes.ndjson`
//! (oracle-only); `tests/bonus.rs` replays it.
//!
//! ```text
//! $9c52  the gate, once per pass after the players: barrier, else tile,
//!        else the 20-pass countdown and the roll ($9d24)
//! $9d8a  training's gate: a target mark in stage 1, nothing in stages 2 and 3
//! $9aea  mark the chosen position (bit 7 of the hit points) on both walls
//! $9ca8  an unclaimed tile: marks off, then retract
//! $1490c the removal draw, once per outer iteration: 2 -> 1 -> 0
//! $9fa6 / $a298  claim at the far / near wall
//! $8230  the frame countdown of the timed powers, in the VBL handler
//! $9a52  match setup
//! $9b3e  the barrier turns a disc back, after that disc's hit tests
//! ```
//!
//! What a held power *does* is in [`crate::powers`]. The mid-court barrier is
//! all here: its lifetime (the countdown stops while one is out) and
//! [`Bonus::deflect`].

use crate::match_setup::{MatchRecord, Mode};
use crate::tile::{self, Collapse};
use crate::{COLLAPSE_SLOTS, Cue, DiscSlot, Event, PlayerId, TILE_CELLS, Tile, powers};

/// Bit 7 of a tile's hit-point word: the bonus is on this position. The claim
/// and the expiry keep only the low four bits.
pub const MARK: i16 = 0x80;

/// `$6d9a` / `$6d1c` codes. 0 is no power.
pub const DOUBLE_DAMAGE: u16 = 1;
/// Throws travel at depth speed 5.
pub const FAST_THROW: u16 = 2;
/// Indestructible tiles take damage.
pub const TILE_BREAKER: u16 = 3;
/// A body strike costs no energy.
pub const SHIELD: u16 = 4;
/// Reacts to a disc from 50 deep.
pub const LONG_REACH: u16 = 5;
/// Training's target mark (`$9d8a`). It gives no power: player 1 takes only the
/// point from a claim (`$9fba`).
pub const TARGET: u16 = 10;

/// `$9aa2`: (uses, video frames) of codes 1..=5.
const TABLE: [(u16, u16); 5] = [(5, 0), (0, 500), (3, 0), (0, 1000), (0, 1000)];

/// What `$9aa2` reads for code 0: the four bytes before it, the end of
/// `move.w #$1388,$6d1e; rts`. **ST bug**: a second claim of one object gets
/// code 0 and these; nothing reads them but the countdown.
const TABLE_CODE_0: (u16, u16) = (0x6d1e, 0x4e75);

/// What it reads for [`TARGET`], 36 bytes past the table: `move.b $6c5d.w,d0`.
/// **ST bug**, reachable only by a disc of player 2 on a mark, which no
/// training stage has.
const TABLE_TARGET: (u16, u16) = (0x1038, 0x6c5d);

/// `$9b1c`, `$9ada`: the life of a tile or a barrier, in gate calls.
const LIFE: u16 = 250;
/// `$9d1e`: passes between rolls.
const COUNTDOWN: u16 = 20;
/// The steps of the appearing animation (`$1d51c`..`$1d6dc`, `$ee6`..`$fc6`).
/// The object leaves only once it has run back down.
const GROWN: u8 = 7;
/// The `$6e16`/`$6e17` byte of an object that is out.
const OUT: u8 = 0xff;
/// `$9b52`: the depth of the barrier.
const BARRIER_DEPTH: i16 = 40;
/// `$9b78`: a lower disc passes under it.
const BARRIER_HEIGHT: i16 = 70;
/// Both fighters' shield in training, `$9a88`.
const TRAINING_SHIELD: u16 = 5000;

/// One fighter's power: `$6d1c`/`$6d20`/`$6d1e` or `$6d9a`/`$6d9e`/`$6d9c`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Held {
    /// 0 none, else one of the codes above.
    pub code: u16,
    /// Uses left of [`DOUBLE_DAMAGE`] and [`TILE_BREAKER`].
    pub uses: u16,
    /// Video frames left of the timed powers.
    pub frames: u16,
}

impl Held {
    /// One use: a disc of the holder damaged a tile or struck the opponent.
    /// `$a036`, `$a04c`, `$a320`, `$a336`, `$1119c`, `$111b2`, `$c9d4`, `$c9ea`.
    pub fn spend(&mut self) {
        if self.code != DOUBLE_DAMAGE && self.code != TILE_BREAKER {
            return;
        }
        self.uses = self.uses.wrapping_sub(1);
        if self.uses == 0 {
            self.code = 0;
        }
    }
}

/// The tile or barrier in play and both held powers.
///
/// All zero, as [`Default`], means nothing is out and the countdown is 65536
/// passes away. [`Bonus::new_match`] is the state a match starts with.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Bonus {
    /// `$6e3c`: passes to the next roll, counted only while nothing is out.
    pub countdown: u16,
    /// `$6e3a`: the code on offer. It survives an expiry.
    pub code: u16,
    /// `$6e38`: gate calls the object still has.
    pub life: u16,
    /// `$6e36`: the tile's position 0..=7, or the barrier's x.
    pub pos: u16,
    /// `$6e16`: `$ff` while a tile is out, then the removal draws left.
    pub tile: u8,
    /// `$6e17`: the same for the barrier.
    pub barrier: u8,
    /// How far the object has appeared, 0..=7. The ST keeps it as the sprite
    /// pointer `$6e20`.
    pub grown: u8,
    /// Indexed by [`PlayerId::index`].
    pub held: [Held; 2],
    /// Not the original's: the countdown runs but no roll places anything. For
    /// a replay that cannot know `$6c5d`, or of a run with the marks patched
    /// out.
    pub no_placement: bool,
}

impl Bonus {
    /// `$9a52`: nothing out, no power, except training's shields.
    #[must_use]
    pub fn new_match(mode: Mode) -> Self {
        let held = if mode == Mode::Training {
            Held {
                code: SHIELD,
                uses: 0,
                frames: TRAINING_SHIELD,
            }
        } else {
            Held::default()
        };
        Bonus {
            countdown: COUNTDOWN,
            held: [held; 2],
            ..Bonus::default()
        }
    }

    /// The position of the tile bonus, while `$6e16` is set.
    #[must_use]
    pub fn tile_cell(&self) -> Option<i16> {
        (self.tile != 0).then_some(self.pos as i16)
    }

    /// `$9b3e`, at the end of a disc's step (`$a65a`): a disc that crosses
    /// depth 40 this pass, at height 70 or more and from 8 left to 16 right of
    /// the barrier, is sent back one deeper on the side it came to, at depth
    /// speed 1, and the barrier starts to leave. `z_before` is the depth the
    /// disc had before this step. It still turns discs while it retracts,
    /// because `$6e17` is `$ff` until it has.
    pub fn deflect(&mut self, disc: &mut DiscSlot, z_before: i16) {
        if self.barrier != OUT {
            return;
        }
        let z = disc.world_z;
        // $9b4a: the sign of the depth speed picks the test.
        let deeper = disc.dir_kind >= 0;
        let crossed = if deeper {
            z_before < BARRIER_DEPTH && z >= BARRIER_DEPTH
        } else {
            z_before > BARRIER_DEPTH && z <= BARRIER_DEPTH
        };
        let left = self.pos as i16 - 8;
        if !crossed
            || !(left..=left + 0x18).contains(&disc.world_x)
            || disc.world_y < BARRIER_HEIGHT
        {
            return;
        }
        self.life = 0;
        (disc.dir_kind, disc.world_z) = if deeper { (-1, z - 1) } else { (1, z + 1) };
    }

    /// `$9c52`, once per pass. `rng` is `$6c5d` and `stride` `$6ab5`.
    /// `training` is [`MatchRecord::training_stage`]: training has no
    /// countdown and no roll (`$9d0c`), and in its first stage a target mark
    /// goes out as soon as nothing else is showing (`$9d8a`).
    pub fn gate(
        &mut self,
        rng: &mut u8,
        stride: u8,
        training: Option<u8>,
        tiles: &mut [Tile; TILE_CELLS],
        tiles_far: &mut [Tile; TILE_CELLS],
    ) {
        if self.barrier != 0 {
            if self.barrier == OUT {
                if self.life != 0 {
                    self.life -= 1;
                    self.grown = (self.grown + 1).min(GROWN);
                } else {
                    Self::retract(&mut self.grown, &mut self.barrier);
                }
            }
        } else if self.tile != 0 {
            if self.tile == OUT {
                if self.life != 0 {
                    self.life -= 1;
                    self.grown = (self.grown + 1).min(GROWN);
                } else {
                    // $9ca8-$9cbe: every call while it retracts.
                    let cell = usize::from(self.pos & 7) + 1;
                    tiles[cell].hp &= 0x0f;
                    tiles_far[cell].hp &= 0x0f;
                    Self::retract(&mut self.grown, &mut self.tile);
                }
            }
        } else if self.life != 0 {
            self.life -= 1;
        } else if let Some(stage) = training {
            // $9d8a: the code is written in every stage, the mark only in the
            // first ($9d90 tst $6c9e).
            self.code = TARGET;
            if stage == 0 && !self.no_placement {
                self.place(rng, stride, tiles, tiles_far);
            }
        } else {
            self.countdown = self.countdown.wrapping_sub(1);
            if self.countdown == 0 {
                self.countdown = COUNTDOWN;
                self.roll(rng, stride, tiles, tiles_far);
            }
        }
    }

    /// `$9cc4`-`$9cdc` and `$9c60`-`$9c78`.
    fn retract(grown: &mut u8, state: &mut u8) {
        if *grown == 0 {
            *state = state.wrapping_add(3);
        } else {
            *grown -= 1;
        }
    }

    /// `$9d24`-`$9d84`, then `$9ab6` or `$9aea`.
    fn roll(
        &mut self,
        rng: &mut u8,
        stride: u8,
        tiles: &mut [Tile; TILE_CELLS],
        tiles_far: &mut [Tile; TILE_CELLS],
    ) {
        *rng = rng.wrapping_add(stride);
        let code = match *rng & 0x7f {
            0..=3 => None,
            4..=7 => Some(FAST_THROW),
            8..=9 => Some(DOUBLE_DAMAGE),
            10..=11 => Some(SHIELD),
            12..=13 => Some(LONG_REACH),
            14 => Some(TILE_BREAKER),
            _ => return,
        };
        if self.no_placement {
            return;
        }
        let Some(code) = code else {
            *rng = rng.wrapping_add(stride);
            self.life = LIFE;
            self.grown = 0;
            self.barrier = OUT;
            self.pos = u16::from(*rng & 0x70);
            return;
        };
        self.code = code;
        self.place(rng, stride, tiles, tiles_far);
    }

    /// `$9aea`: draw a position and put the tile there.
    fn place(
        &mut self,
        rng: &mut u8,
        stride: u8,
        tiles: &mut [Tile; TILE_CELLS],
        tiles_far: &mut [Tile; TILE_CELLS],
    ) {
        *rng = rng.wrapping_add(stride);
        self.life = LIFE;
        self.grown = 0;
        self.tile = OUT;
        self.pos = u16::from(*rng & 7);
        let cell = usize::from(self.pos) + 1;
        tiles[cell].hp |= MARK;
        tiles_far[cell].hp |= MARK;
    }

    /// `$1490c` and `$12438`, once per outer iteration: a removed object's byte
    /// counts down to 0, and the gate's countdown resumes.
    pub fn removal_draw(&mut self) {
        for state in [&mut self.tile, &mut self.barrier] {
            if *state != 0 && *state & 0x80 == 0 {
                *state -= 1;
            }
        }
    }

    /// `$8230`-`$824c`, every video frame while the match clock runs. The ST
    /// also skips the one frame in which the clock finds itself at 0000
    /// (`$81ee`); no clock is counted here yet.
    pub fn frame_tick(&mut self, clock_running: bool) {
        if !clock_running {
            return;
        }
        for held in &mut self.held {
            if held.frames != 0 {
                held.frames -= 1;
                if held.frames == 0 {
                    held.code = 0;
                }
            }
        }
    }

    /// `$9fb2`-`$a018`, `$a2a4`-`$a2fc`: `who`'s disc struck the marked
    /// position. The mark on the other wall goes on the next gate call.
    fn claim(&mut self, who: PlayerId, record: &mut MatchRecord) {
        record.award_point(who);
        // $9fba: training gives player 1 the point only.
        if !(record.mode == Mode::Training && who == PlayerId::One) {
            let (uses, frames) = match self.code {
                TARGET => TABLE_TARGET,
                code => code
                    .checked_sub(1)
                    .and_then(|i| TABLE.get(usize::from(i)).copied())
                    .unwrap_or(TABLE_CODE_0),
            };
            self.held[who.index()] = Held {
                code: self.code,
                uses,
                frames,
            };
        }
        self.code = 0;
        self.life = 0;
        // **ST bug**: claimed on the pass after the roll, before it has begun to
        // appear, the object goes at once and the other wall keeps its mark.
        Self::retract(&mut self.grown, &mut self.tile);
    }
}

/// `who`'s disc reaches a wall: `$9f5e` (far wall, player 1) or `$a24c` (near
/// wall, player 2). A marked position is claimed, destroyed or not; otherwise
/// the tile takes the disc's damage, which scores a point if it destroys it.
#[allow(clippy::too_many_arguments)]
pub fn wall_strike(
    bonus: &mut Bonus,
    who: PlayerId,
    disc: &DiscSlot,
    cell: usize,
    tiles: &mut [Tile; TILE_CELLS],
    collapse: &mut [Option<Collapse>; COLLAPSE_SLOTS],
    record: &mut MatchRecord,
    events: &mut Vec<Event>,
) -> bool {
    let tile = tiles[cell];
    if tile.hp & MARK != 0 {
        tiles[cell].hp &= 0x0f;
        bonus.claim(who, record);
        if tile.walkable() {
            events.push(Event::Sound(Cue::TileHit));
        }
        return tile.walkable();
    }
    // $a2ec: a destroyed cell is past all of this.
    let power = bonus.held[who.index()];
    let mut destroyed = false;
    if tile.walkable() && powers::damages(power, tile.hp) {
        let amount = powers::tile_damage(power, disc.damage);
        destroyed = tile::damage_any(tiles, cell, amount, collapse, events);
        bonus.held[who.index()].spend();
    }
    if destroyed {
        record.award_point(who);
        events.push(Event::Sound(Cue::TileDestroyed));
    }
    // $a0c0 is past the far wall's destroy path; the near wall's falls into
    // $a3ba (**ST bug**, inaudible).
    if tile.walkable() && !(destroyed && who == PlayerId::One) {
        events.push(Event::Sound(Cue::TileHit));
    }
    tile.walkable()
}
