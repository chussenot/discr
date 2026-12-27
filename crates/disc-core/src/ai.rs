//! Player 2's AI policy -- ST `$d2cc`, the whole routine.
//!
//! In play [`GameState`] calls it itself, once per game pass, when it holds an
//! [`Opponent`]; a replay that supplies player 2's joystick holds none.
//!
//! Once per main-loop pass `$d2cc` walks the opponent's rule table and leaves
//! a synthetic joystick byte in `$6da1`, which `$abb2` consumes exactly where
//! a human's `$6c59` would go. A rule is `(priority, threshold, test, action,
//! identity)`:
//!
//! 1. a rule outranking the one in progress rolls the shared PRNG
//!    (`$6c5d += $6ab5`) and drops out if the roll exceeds its threshold;
//! 2. its **test** ([`Test`]) decides whether it applies, and where to go;
//! 3. its **action** ([`Action`]) compiles that into a plan, a few [`Step`]s;
//! 4. its **identity** ([`Latch`]) is latched, and executes the plan one step
//!    per pass until it runs out or the latch's own condition fails.
//!
//! There are 18 tables ([`tables::TABLES`]), one per opponent, sharing the 23
//! tests, 9 actions and 4 identities implemented here.
//!
//! # How this is checked
//!
//! `tests/ai_calls.rs` replays complete recorded calls of the original
//! routine -- entry state in, output byte, latch, plan and PRNG out -- over
//! every table. `reports/part15-ai.md` has the numbers and the disassembly
//! notes; `scripts/ai_calls.py` mints the records.
//!
//! Several things below look like mistakes and are the ST's own, kept because
//! the opponent plays by them. Each is marked **ST bug**.

pub mod tables;

use core::cmp::Ordering;

use crate::disc::PLAYER_HEIGHT_REF;
use crate::{COLUMN_TABLE_LEN, COLUMN_WIDTH, DiscSlot, GameState, Player, PlayerId};

/// A rule's condition. Named for what it looks for; the address is the ST's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Test {
    /// `$e0d8`: standing on a destroyed cell.
    Escape,
    /// `$e158`: a disc is about to hit; step aside.
    Avoid,
    /// `$d4ea`: a returnable disc is inside the hit box right now.
    Strike,
    /// `$d554`: a returnable disc will come down on this very cell.
    Intercept,
    /// `$d598`: a returnable disc within 50 of depth; get beside it.
    Reach,
    /// `$d5fe`: as `Reach`, but prefers a stroke that banks off a side wall.
    Bank,
    /// `$d6b4`: player 2's own disc is coming back; stand in its column.
    Shadow,
    /// `$da04`: throw from here in a random direction.
    ThrowBlind,
    /// `$da3c`: aim at player 1, off a side wall if possible, else straight.
    AimDirect,
    /// `$da54`: aim at player 1 off the back wall, else as `AimDirect`'s tail.
    AimBackWall,
    /// `$da76`: every aiming method in turn.
    AimAny,
    /// `$da84`: aiming order chosen by how deep player 1 stands.
    AimByRow,
    /// `$dd48`: a random standing tile of player 1's.
    TileRandom,
    /// `$dd68`: the tile the bonus is on.
    TileBonus,
    /// `$dd88`: player 1's weakest tile that can be hit.
    TileWeakest,
    /// `$dd9c`: meant to flip to the strongest tile under bonus 1 or 3.
    TileWeakestAlt,
    /// `$ddc4`: the tile player 1 is standing on.
    TileUnderfoot,
    /// `$ddd4`: the four middle tiles, in the order 1, 2, 5, 6.
    TileCentre,
    /// `$de12`: aim at player 1 or a tile near them, by how deep they stand.
    TileByRow,
    /// `$de8e`: the tiles player 1 could step to next.
    TileEscape,
    /// `$df8c`: walk to a random cell.
    WanderRandom,
    /// `$dfa8`: walk to the least worn cell -- never succeeds, see the code.
    WanderWorn,
    /// `$dff6`: walk to this cell's preferred neighbour.
    Wander,
}

/// What a rule does once its test passes: which plan it compiles.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    /// `$e214`: walk to a point.
    WalkTo,
    /// `$d6a2`: hold the stroke.
    StrikeNow,
    /// `$d672`: walk to the cell, then hold the stroke.
    WalkStrike,
    /// `$d6da`: walk to the cell and wait there.
    WalkWait,
    /// `$deea`: walk to the cell, stop, throw.
    WalkThrow,
    /// `$df58`: throw on the run -- no step stops on arrival.
    RunThrow,
    /// `$df1c`: throw from here.
    ThrowNow,
    /// `$e04a`: walk to the cell.
    WalkVia,
    /// `$e03c`: stand still for 50 passes, then walk to the cell.
    PauseWalk,
}

/// A rule's identity routine, which runs the plan. The dispatch compares these
/// for equality (`$d2ec`), so two rules sharing one cannot preempt each other.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Latch {
    /// `$e222`: abandon the plan if the sensed disc changes.
    Strike,
    /// `$e244`: as `Strike`, or once the disc is within 12 of player 2.
    Shadow,
    /// `$e274`: run the plan to its end.
    Throw,
    /// `$e290`: byte-for-byte the same as `$e274`, at its own address.
    Move,
}

/// One 14-byte row of a rule table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Row {
    /// Must exceed the latched row's to be considered.
    pub priority: u8,
    /// The reaction roll must not exceed this; 255 always reacts.
    pub threshold: u8,
    /// Condition.
    pub test: Test,
    /// Plan compiler.
    pub action: Action,
    /// Plan runner.
    pub latch: Latch,
}

/// One step of a plan: the ST's 8-byte `(routine, two words)` record.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Step {
    /// The zero longword that ends a plan.
    #[default]
    End,
    /// `$e30a`: walk to a point and stop on it.
    Walk(i16, i16),
    /// `$e37a`: walk to a point without letting go of the stick on arrival.
    Through(i16, i16),
    /// `$e2ac`: output this byte until the latch gives up.
    Stroke(u8),
    /// `$e2b2`: output nothing until the latch gives up.
    Wait,
    /// `$e2b4`: output this byte for this many passes.
    Hold(u8, u16),
}

/// The most steps any action compiles, terminator included.
pub const PLAN_LEN: usize = 5;

/// What `$d2cc` reads beside the court: the generator, its stride and the
/// bonus. [`GameState`] builds one for each call of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Surroundings {
    /// `$6c5d`, the PRNG accumulator the whole game shares. Read and written.
    pub rng: u8,
    /// `$6ab5`, the VBL counter's low byte: the PRNG's stride. A VBL that
    /// lands inside the call adds one to it, for every draw after.
    pub stride: u8,
    /// Draws left before a VBL lands, `None` when none is due. A replay
    /// declares it from the recording (`GameState::declare_vbl`).
    pub vbl_after: Option<u32>,
    /// That VBL lands inside the draw after those, between its `add.b` and the
    /// store (`$da12`-`$da16`): the draw keeps the old stride, and the VBL
    /// finds `$6c5d` as it was before it.
    pub vbl_inside: bool,
    /// `$6c5d` as that VBL found it, once it has landed: what a trace row
    /// sampled by it shows.
    pub vbl_sample: Option<u8>,
    /// `$da0e` ran long enough that only a VBL nobody declared could end it.
    pub spun: bool,
    /// `$6d9a`: the active bonus code, 0 for none.
    pub bonus_code: i16,
    /// `$6e36` while `$6e16` is set: the tile a bonus is on, 0..=7.
    pub bonus_cell: Option<i16>,
}

impl Surroundings {
    /// `$6c5d += $6ab5`, the one PRNG step every roll in the game makes.
    fn roll(&mut self) -> u8 {
        if self.vbl_after == Some(0) {
            if self.vbl_inside {
                let next = self.rng.wrapping_add(self.stride);
                self.vbl_lands();
                self.rng = next;
                return next;
            }
            self.vbl_lands();
        }
        if let Some(draws) = &mut self.vbl_after {
            *draws -= 1;
        }
        self.rng = self.rng.wrapping_add(self.stride);
        self.rng
    }

    /// The VBL handler runs here: `$8198 addq.w #1,$6ab4`.
    pub(crate) fn vbl_lands(&mut self) {
        self.vbl_after = None;
        self.vbl_sample = self.vbl_sample.or(Some(self.rng));
        self.stride = self.stride.wrapping_add(1);
    }
}

/// Draws after which the VBL lands on a `$da0e` loop that cannot end without
/// it, when no recording says: the median of the twelve times it happens in play
/// (`tests/fixtures/spins_in_play_st.ndjson`, 1,689 to 1,799). The ST makes as
/// many as fit in what is left of the video frame, at 80 cycles each, so any one
/// call's count depends on where in the frame it began.
const SPIN_DRAWS: u32 = 1759;

/// `$3a` = 58, player 2's own row split. Distinct from `disc::DISC_FAR_ROW_Y`
/// (70, `$a25a`) and from player 1's [`P1_ROW_SPLIT`].
const ROW_SPLIT: i16 = 0x3a;
/// `$d1ec`'s split between player 1's two rows.
const P1_ROW_SPLIT: i16 = 0x0e;
/// The depths player 2 stands at: `$40` in the deep row, `$36` in the other.
const ROWS: [i16; 2] = [0x40, 0x36];
/// `$9f`: the court's right edge as the AI's own trajectory code has it.
const COURT_RIGHT: i16 = 0x9f;
/// A stroke is fire plus a direction (`$82` / `$8a` / `$86`).
const FIRE: u8 = 0x80;
const LEFT: u8 = 0x04;
const RIGHT: u8 = 0x08;

/// `$e0d8`/`$e158` refuse to fire in these player states...
const TEST_EXCLUDED_STATES: [u8; 4] = [0x15, 0x16, 0x1d, 0x1e];
/// ...and `$e30a`/`$e37a` end their step in these.
const STEP_BUSY_STATES: [u8; 4] = [0x0d, 0x0e, 0x18, 0x19];

/// `$1556`: bit `n` of entry `c` set means cell `n` can be walked to from cell
/// `c` in a straight line. Read it through [`Call::reachable_from`]: on the ST
/// this is not a constant.
const REACHABLE: [u8; 8] = [0x37, 0x7f, 0xef, 0xce, 0x73, 0xf7, 0xfe, 0xec];

/// `$155e`: per cell, which neighbours to prefer, `$ff`-terminated.
const NEIGHBOURS: [&[u8]; 8] = [
    &[1, 5, 2, 4],
    &[2, 5, 6, 0, 4, 3],
    &[1, 6, 5, 3, 7, 0],
    &[2, 6, 1, 7],
    &[5, 1, 6, 0],
    &[6, 1, 2, 4, 0, 7],
    &[5, 2, 1, 7, 3, 4],
    &[6, 2, 5, 3],
];

/// `$15de`: per column pair and row, the cells [`Test::Wander`] tries.
const WANDER: [&[u8]; 4] = [&[1, 2, 5, 6], &[2, 1, 6, 5], &[5, 6, 1, 2], &[6, 5, 2, 1]];

/// `$15fe`: the centre of each floor cell.
const CELL_CENTRE: [(i16, i16); 8] = [
    (20, 64),
    (60, 64),
    (100, 64),
    (140, 64),
    (20, 54),
    (60, 54),
    (100, 54),
    (140, 54),
];

/// `$7bfe[x]`: 1..=4 across the court, 0 past its right edge.
///
/// **ST bug**: [`Call::beside_disc`] asks for `x - 12` without checking it, so
/// a disc arriving at the left wall reads *before* the table. What is there is
/// the renderer's `n * 40` line table (80 words, ending at `$7bfd`), and player
/// 2 really does steer by it. The arms at the bottom are the only values of
/// [`PAST_THE_TABLES`]' centres that land further out still.
fn column(x: i16) -> u8 {
    match x {
        0..COLUMN_TABLE_LEN => (1 + x / COLUMN_WIDTH) as u8,
        -160..0 => ((80 + (x >> 1)) * 40).to_be_bytes()[usize::from(x & 1 != 0)],
        20818 => 0x42,
        25636 => 0x24,
        _ => 0,
    }
}

/// `$d062`: which of player 2's floor cells a point is in. -1 past the right
/// edge in the deep row; anything up to 227 off the left (see [`column`]).
fn floor_cell(x: i16, y: i16) -> i16 {
    i16::from(column(x)) + if y <= ROW_SPLIT { 4 } else { 0 } - 1
}

/// What the cell-indexed tables read as for the "cells" [`column`] invents off
/// the left edge: `(cell, hp word, $1556 mask, $15fe centre)`. Constant ST
/// bytes, but for the hp words of [`NEAR_ADDRESS_CELL`] and
/// [`NEAR_ROUTINE_CELL`]; the cells not listed read as destroyed. Cells below
/// 31 still fall inside the tile banks, so their hp here is unused.
const PAST_THE_TABLES: [(i16, i16, u8, (i16, i16)); 9] = [
    (10, 0, 0x02, (-47, 0)),
    (11, 0, 0x04, (-4, 5)),
    (14, 0, 0xff, (20818, 45)),
    (15, 0, 0xff, (-9, -44)),
    (NEAR_ADDRESS_CELL, 0, 0xff, (25636, 48)),
    (NEAR_ROUTINE_CELL, 0, 0x04, (18, 1)),
    (183, 0x10, 0x40, (16, 257)),
    (187, 0x08, 0x36, (-6, 16)),
    (223, 0x04, 0x02, (-16108, 40)),
];

/// **ST bug**: a disc arriving at exactly x = 9 makes `$d336` ask for column
/// `-3`, which is 48. In the deep row that is cell 47, whose "hp" at `$7718`
/// is the high word of the screen address the near wall's first flash is drawn
/// at: 7 while there is one ([`crate::effects::Effects::near_address_set`]),
/// else 0.
const NEAR_ADDRESS_CELL: i16 = 47;
/// The same disc in the other row: cell 51, whose "hp" at `$7738` is the high
/// word of the third flash slot's routine address, 1 once that slot has ever
/// been used.
const NEAR_ROUTINE_CELL: i16 = 51;
/// Walking to [`NEAR_ADDRESS_CELL`]'s centre, `$e2d0` tests the floor of
/// column(25636) in the deep row, cell 39, whose "hp" at `$76d8` is the low
/// word of the fourth tile flash's list pointer
/// ([`crate::effects::Effects::flash_fourth_used`]).
const FLASH_POINTER_CELL: i16 = 39;

fn past_the_tables(cell: i16) -> Option<&'static (i16, i16, u8, (i16, i16))> {
    PAST_THE_TABLES.iter().find(|p| p.0 == cell)
}

/// `$15fe[cell]`. Cell -1 lands on the `$ff` padding that ends `$15de`.
fn centre(cell: i16) -> (i16, i16) {
    match cell {
        0..=7 => CELL_CENTRE[cell as usize],
        _ => past_the_tables(cell).map_or((-1, -1), |p| p.3),
    }
}

/// Where a test decided to go, and what to do there. Each test fills only the
/// part its table pairs it with an action for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Aim {
    /// `d1` (and `d2` for [`Action::WalkTo`]): the exact spot.
    x: i16,
    y: i16,
    /// `d4`: the cell to walk to first...
    via: i16,
    /// `d2`: ...and the one to end up on.
    dest: i16,
    /// `d7`: the stick while throwing or striking.
    stick: u8,
    /// `d5`: this trajectory came off a wall.
    banked: bool,
}

/// One call's read-only view, plus the PRNG.
struct Call<'a> {
    state: &'a GameState,
    env: &'a mut Surroundings,
    /// `a5`: `$cea6`'s pick, live for the whole call.
    sensed: Option<usize>,
}

impl<'a> Call<'a> {
    fn new(state: &'a GameState, env: &'a mut Surroundings) -> Self {
        let sensed = sense(state);
        Call { state, env, sensed }
    }

    fn p1(&self) -> &Player {
        &self.state.players[PlayerId::One.index()]
    }

    fn p2(&self) -> &Player {
        &self.state.players[PlayerId::Two.index()]
    }

    fn disc(&self) -> Option<&DiscSlot> {
        self.sensed.map(|i| &self.state.discs[i])
    }

    /// `$6d30 - 9`: the floor cell player 2 stands on, if it is on one.
    fn own_cell(&self) -> Option<i16> {
        let cell = i16::try_from(self.p2().grid_cell).ok()? - 9;
        (0..8).contains(&cell).then_some(cell)
    }

    /// The hp word at `$7596 + 8*index + 2`. The two banks are contiguous, so
    /// an index past player 2's runs on into player 1's, as it does on the ST.
    /// Player 1's entry 0 is player 2's entry 16, so it is skipped.
    fn hp_at(&self, index: i16) -> Option<i16> {
        let i = usize::try_from(index).ok()?;
        let (far, near) = (&self.state.tiles_far, &self.state.tiles);
        far.iter().chain(&near[1..]).nth(i).map(|t| t.hp)
    }

    /// Player 2's floor cell, `$759e + 8*cell + 2` -- one cell into its bank.
    /// Bit 7 is the bonus flag and does not count.
    fn floor_stands(&self, cell: i16) -> bool {
        match cell {
            NEAR_ADDRESS_CELL => return self.state.effects.near_address_set,
            NEAR_ROUTINE_CELL => return self.state.effects.near_third_used,
            FLASH_POINTER_CELL => return self.state.effects.flash_fourth_used,
            _ => {}
        }
        let hp = self
            .hp_at(1 + cell)
            .or_else(|| past_the_tables(cell).map(|p| p.1));
        hp.is_some_and(|hp| hp & 0x7f != 0)
    }

    /// `$1556[cell]` as it stands: `$a07a`-`$a088` clears a broken floor
    /// cell's bit in all eight masks, so a route never leads over a hole.
    fn reachable_from(&self, cell: usize) -> u8 {
        (0..8)
            .filter(|&c| !self.floor_stands(c))
            .fold(REACHABLE[cell], |mask, c| mask & !(1 << c))
    }

    /// Player 1's cell, `$761e + 8*cell + 2`: the same offset, 16 cells on.
    fn target_hp(&self, cell: i16) -> i16 {
        self.hp_at(17 + cell).unwrap_or(0)
    }

    /// The two depths to try, the row player 2 is already in first.
    fn rows(&self) -> [i16; 2] {
        if self.p2().world_y > ROW_SPLIT {
            ROWS
        } else {
            [ROWS[1], ROWS[0]]
        }
    }

    // ---- sensing and trajectories ----------------------------------------

    /// `$cedc`: where the sensed disc will be when it reaches depth `z`, off
    /// the side walls. `None` if it never does (the ST's -1).
    fn disc_x_at(&self, d: &DiscSlot, z: i16) -> Option<i16> {
        let (mut x, mut at, mut vx) = (d.world_x, d.world_z, d.vel_x);
        if vx == 0 {
            // $cee6: a straight disc needs no simulation. Callers test the
            // sign of the answer, so a negative x is a no as well.
            return (x >= 0).then_some(x);
        }
        let step = d.dir_kind;
        if step == 0 || (at != z && (z > at) != (step > 0)) {
            return None;
        }
        while at != z && (z > at) == (step > 0) {
            at = at.wrapping_add(step);
            x = x.wrapping_add(vx);
            if x > COURT_RIGHT {
                x = COURT_RIGHT;
                vx = -vx;
            }
            if x < 0 {
                x = 0;
                vx = -vx;
            }
        }
        Some(x)
    }

    /// `$d204`: can player 2 get to `cell`, and by way of which one? The cell
    /// itself when there is a straight line, else its own first preferred
    /// neighbour that has one. `None` if it is destroyed or out of reach.
    fn route(&self, cell: i16) -> Option<i16> {
        if !self.floor_stands(cell) {
            return None;
        }
        let from = match cell {
            0..=7 => self.reachable_from(cell as usize),
            _ => past_the_tables(cell)?.2,
        };
        let own = self.own_cell()? as usize;
        if from & (1 << own) != 0 {
            return Some(cell);
        }
        let common = from & self.reachable_from(own);
        NEIGHBOURS[own]
            .iter()
            .find(|&&n| common & (1 << n) != 0)
            .map(|&n| i16::from(n))
    }

    /// `$d062` then `$d204`, for a point.
    fn aim_at(&self, x: i16, y: i16, stick: u8) -> Option<Aim> {
        let dest = floor_cell(x, y);
        Some(Aim {
            x,
            y,
            via: self.route(dest)?,
            dest,
            stick,
            banked: false,
        })
    }

    /// Player 2's throw: `(depth step, sideways step)` for a unit direction.
    /// `$6d8e` is the character's `dir_kind`; bonus 2 makes it -5. Anything but
    /// the slowest throw drifts two sideways per step instead of one.
    fn throw_step(&self, dir: i16) -> (i16, i16) {
        let speed = if self.env.bonus_code == 2 {
            5
        } else {
            self.p2().throw_dir_kind.wrapping_neg()
        };
        (speed, if speed == 1 { dir } else { 2 * dir })
    }

    /// Run a throw backwards from `(x, y)` on player 1's side to depth `z`, to
    /// find where it has to be thrown from.
    ///
    /// Shared by `$cf40` (`back_wall`: towards player 1's wall first, then
    /// out), `$cfa0` (straight out) and `$cff4` (straight out from a tile).
    fn throw_from(&self, x: i16, y: i16, z: i16, dir: i16, back_wall: bool) -> Option<Aim> {
        let (depth, mut side) = self.throw_step(dir);
        let mut depth = if back_wall { -depth } else { depth };
        let (mut x, mut at, mut banked) = (x, y, false);
        // The ST loop has no bound; a throw that never gains depth would hang
        // it. No character has one.
        for _ in 0..1024 {
            at = at.wrapping_add(depth);
            x = x.wrapping_sub(side);
            let bounced_back = back_wall && at <= 0;
            if bounced_back {
                depth = -depth;
                at = 0;
            }
            if x <= 0 {
                side = -side;
                x = 0;
                banked = true;
            } else if x >= COURT_RIGHT && !bounced_back {
                side = -side;
                x = COURT_RIGHT;
                banked = true;
            }
            if at >= z {
                let stick = if side < 0 { LEFT } else { RIGHT };
                return Some(Aim {
                    x,
                    y: z,
                    stick,
                    banked,
                    ..Aim::default()
                });
            }
        }
        None
    }

    /// Turn a throwing position into one player 2 can walk to.
    fn reachable(&self, from: Option<Aim>) -> Option<Aim> {
        let from = from?;
        let spot = self.aim_at(from.x, from.y, from.stick)?;
        Some(Aim {
            banked: from.banked,
            ..spot
        })
    }

    // ---- aiming at player 1 ----------------------------------------------

    /// `$d720`: throw straight down player 1's own column.
    fn straight_at_p1(&self) -> Option<Aim> {
        let x = self.p1().world_x;
        self.rows().iter().find_map(|&z| self.aim_at(x, z, 0))
    }

    /// `$d762` (`dir` 1) / `$d7ae` (-1): a slanted throw at player 1.
    fn slanted_at_p1(&self, dir: i16) -> Option<Aim> {
        let (x, y) = (self.p1().world_x, self.p1().world_y);
        self.rows()
            .iter()
            .find_map(|&z| self.reachable(self.throw_from(x, y, z, dir, false)))
    }

    /// `$d7fa` / `$d846`: as above, but off the wall behind player 1.
    ///
    /// **ST bug**: only the first row is computed off the back wall. The retry
    /// for the other row calls `$cfa0`, the direct throw, not `$cf40`.
    fn off_back_wall(&self, dir: i16) -> Option<Aim> {
        let (x, y) = (self.p1().world_x, self.p1().world_y);
        let [first, second] = self.rows();
        self.reachable(self.throw_from(x, y, first, dir, true))
            .or_else(|| self.reachable(self.throw_from(x, y, second, dir, false)))
    }

    /// The candidate nearest player 2; the earlier one on a tie.
    fn nearest(&self, found: impl IntoIterator<Item = Option<Aim>>) -> Option<Aim> {
        let own = self.p2().world_x;
        found
            .into_iter()
            .flatten()
            .min_by_key(|a| (i32::from(a.x) - i32::from(own)).abs())
    }

    /// `$d892`: straight or slanted, whichever is the shortest walk.
    fn direct(&self) -> Option<Aim> {
        self.nearest([
            self.straight_at_p1(),
            self.slanted_at_p1(1),
            self.slanted_at_p1(-1),
        ])
    }

    /// `$d92a`: a slanted throw that comes off a side wall.
    fn direct_banked(&self) -> Option<Aim> {
        [1, -1]
            .into_iter()
            .find_map(|dir| self.slanted_at_p1(dir).filter(|a| a.banked))
    }

    /// `$d950`: off the back wall, whichever side is the shorter walk.
    fn back_wall(&self) -> Option<Aim> {
        self.nearest([self.off_back_wall(1), self.off_back_wall(-1)])
    }

    /// `$d9b8`: off the back wall and a side wall.
    fn back_wall_banked(&self) -> Option<Aim> {
        [1, -1]
            .into_iter()
            .find_map(|dir| self.off_back_wall(dir).filter(|a| a.banked))
    }

    /// `$d9de`: everything, most devious first.
    fn any_way(&self) -> Option<Aim> {
        self.back_wall_banked()
            .or_else(|| self.direct_banked())
            .or_else(|| self.back_wall())
            .or_else(|| self.direct())
    }

    // ---- aiming at one of player 1's tiles -------------------------------

    /// `$daf8`: throw straight down the tile's column.
    fn straight_at_tile(&self, cell: i16) -> Option<Aim> {
        let stick = u8::from(cell & 4 == 0);
        self.rows()
            .iter()
            .find_map(|&z| self.aim_at(20 + 40 * (cell & 3), z, stick))
    }

    /// `$db54` / `$dba8`: a slanted throw at the tile. Up on the stick (`$01`)
    /// picks the tile row.
    fn slanted_at_tile(&self, cell: i16, dir: i16) -> Option<Aim> {
        let row = u8::from(cell & 4 == 0);
        self.rows().iter().find_map(|&z| {
            let mut from = self.throw_from(20 + 40 * (cell & 3), 0, z, dir, false)?;
            from.stick += row;
            self.reachable(Some(from))
        })
    }

    /// `$dbfc`: off a side wall if possible, else the shortest walk.
    fn at_tile(&self, cell: i16) -> Option<Aim> {
        [1, -1]
            .into_iter()
            .find_map(|dir| self.slanted_at_tile(cell, dir).filter(|a| a.banked))
            .or_else(|| {
                self.nearest([
                    self.straight_at_tile(cell),
                    self.slanted_at_tile(cell, 1),
                    self.slanted_at_tile(cell, -1),
                ])
            })
    }

    /// `$d0b0`: is this tile of player 1's worth throwing at? Not if it is
    /// gone, carries a bonus (bit 7), or is at full strength 7 -- unless bonus
    /// 3 is active.
    fn tile_worth_it(&self, cell: i16) -> bool {
        match self.target_hp(cell) {
            0 => false,
            7 => self.env.bonus_code == 3,
            hp => hp < 7,
        }
    }

    /// `$dd34`.
    fn at_tile_if_worth_it(&self, cell: i16) -> Option<Aim> {
        self.tile_worth_it(cell).then(|| self.at_tile(cell))?
    }

    /// `$6cb0 - 9`: player 1's own tile.
    fn p1_cell(&self) -> i16 {
        self.p1().grid_cell.wrapping_sub(9) as i16
    }

    /// `$d0f4`: player 1's tiles, weakest first, leaving out the ones that are
    /// gone or at full strength. A destroyed tile ranks as strength 8.
    fn tiles_by_wear(&self) -> impl Iterator<Item = i16> + use<> {
        let mut cells: [(i16, i16); 8] = core::array::from_fn(|c| {
            let strength = self.target_hp(c as i16) & 0x0f;
            (if strength == 0 { 8 } else { strength }, c as i16)
        });
        cells.sort_by_key(|&(strength, _)| strength); // stable, like the ST's
        let full_ok = self.env.bonus_code == 3;
        cells
            .into_iter()
            .filter(move |&(s, _)| s != 8 && (s != 7 || full_ok))
            .map(|(_, c)| c)
    }

    /// `$dcb8`.
    fn at_weakest_tile(&self) -> Option<Aim> {
        self.tiles_by_wear().find_map(|c| self.at_tile(c))
    }

    /// `$de8e`: the tiles player 1 could step to, then their own.
    fn at_escape_tiles(&self) -> Option<Aim> {
        let own = usize::try_from(self.p1_cell()).ok().filter(|&c| c < 8)?;
        // ST bug: these are PLAYER 2's masks -- a hole in their own floor hides
        // the matching tile of player 1's.
        let mut allowed = self.reachable_from(own);
        for &n in NEIGHBOURS[own] {
            if allowed & (1 << n) == 0 || !self.tile_worth_it(i16::from(n)) {
                continue;
            }
            let found = self.at_tile(i16::from(n));
            if found.is_some() {
                return found;
            }
            // ST bug: the mask lives in d1, which $dbfc overwrites with its
            // failed x of -1. From here on every neighbour is "allowed".
            allowed = 0xff;
        }
        self.at_tile_if_worth_it(self.p1_cell())
    }

    // ---- the tests -------------------------------------------------------

    fn test(&mut self, test: Test) -> Option<Aim> {
        // Every throwing test opens the same way: a disc left to throw.
        let can_throw = self.p2().discs_out < self.p2().disc_cap;
        match test {
            Test::Escape => self.escape(),
            Test::Avoid => self.avoid(),
            Test::Strike => self.strike(),
            Test::Intercept => self.intercept(),
            Test::Reach => self.reach(),
            Test::Bank => self.bank(),
            Test::Shadow => self.shadow(),
            Test::WanderRandom => {
                let dest = i16::from(self.env.roll() & 7);
                self.wander_to(dest)
            }
            // ST bug: $dfa8 ranks the cells by wear and finds a reachable one,
            // but both exits of its last comparison ($dff0, $dff2) return -1.
            Test::WanderWorn => None,
            Test::Wander => {
                let own = self.own_cell()?;
                // ST bug: when none of these is reachable it falls into $dfb6,
                // WanderWorn's tail, which cannot succeed.
                let found = WANDER[own as usize / 2]
                    .iter()
                    .find_map(|&c| self.wander_to(i16::from(c)))?;
                (found.dest != own).then_some(found)
            }
            _ if !can_throw => None,
            Test::ThrowBlind => Some(self.throw_blind()),
            Test::AimDirect => self.direct_banked().or_else(|| self.direct()),
            Test::AimBackWall => self
                .back_wall_banked()
                .or_else(|| self.back_wall())
                .or_else(|| self.direct()),
            Test::AimAny => self.any_way(),
            Test::AimByRow => self.aim_by_row(),
            Test::TileRandom => {
                let cell = i16::from(self.env.roll() & 7);
                // $d07a, unlike $d0b0, does not turn down a bonus tile.
                match self.target_hp(cell) {
                    0 => None,
                    7 if self.env.bonus_code != 3 => None,
                    _ => self.at_tile(cell),
                }
            }
            Test::TileBonus => self.at_tile(self.env.bonus_cell?),
            // ST bug: $ddac compares $6d9a -- a word -- as a byte, so it reads
            // the high half, always 0, and never takes the strongest-first
            // walk ($dcf2) that bonuses 1 and 3 were meant to switch on.
            Test::TileWeakest | Test::TileWeakestAlt => self.at_weakest_tile(),
            Test::TileUnderfoot => self.at_tile_if_worth_it(self.p1_cell()),
            Test::TileCentre => [1, 2, 5, 6]
                .into_iter()
                .find_map(|c| self.at_tile_if_worth_it(c)),
            Test::TileByRow => self.tile_by_row(),
            Test::TileEscape => self.at_escape_tiles(),
        }
    }

    fn wander_to(&self, dest: i16) -> Option<Aim> {
        Some(Aim {
            via: self.route(dest)?,
            dest,
            ..Aim::default()
        })
    }

    /// `$e0d8`.
    fn escape(&self) -> Option<Aim> {
        if TEST_EXCLUDED_STATES.contains(&self.p2().state_index) {
            return None;
        }
        let gone = !self.floor_stands(self.own_cell()?);
        gone.then(|| self.step_away())?
    }

    /// `$e112`: this cell's first preferred neighbour still standing.
    fn step_away(&self) -> Option<Aim> {
        let own = self.own_cell()? as usize;
        let allowed = self.reachable_from(own);
        let to = NEIGHBOURS[own].iter().find(|&&n| allowed & (1 << n) != 0)?;
        let (x, y) = centre(i16::from(*to));
        Some(Aim {
            x,
            y,
            ..Aim::default()
        })
    }

    /// `$d4fc` / `$e186`: is the disc at player 2's height, and in the box's
    /// width?
    fn in_hit_box(&self, d: &DiscSlot) -> bool {
        let p2 = self.p2();
        let bottom = PLAYER_HEIGHT_REF + p2.hit_box[2];
        let left = p2.world_x - 8 + p2.hit_box[0];
        (bottom..=bottom + p2.hit_box[3]).contains(&d.world_y)
            && left < d.world_x
            && d.world_x < left + 8 + p2.hit_box[1]
    }

    /// `$e158`.
    fn avoid(&self) -> Option<Aim> {
        let p2 = self.p2();
        if TEST_EXCLUDED_STATES.contains(&p2.state_index) {
            return None;
        }
        let threat = self
            .state
            .discs
            .iter()
            .find(|d| d.simulated() && d.world_z > p2.world_y && self.in_hit_box(d))?;
        // $e0ae / $e080: 8 to either side, if that is still on the court and
        // the floor there stands. Away from the disc's drift first.
        let side = |dx: i16| {
            let x = p2.world_x + dx;
            let ok = (0..=COURT_RIGHT).contains(&x) && self.floor_stands(floor_cell(x, p2.world_y));
            ok.then_some(Aim {
                x,
                y: p2.world_y,
                ..Aim::default()
            })
        };
        let first = if threat.vel_x < 0 { 8 } else { -8 };
        side(first)
            .or_else(|| side(-first))
            .or_else(|| self.step_away())
    }

    /// The sensed disc, if player 2 may return it (`disc+$11` nonzero).
    fn returnable(&self) -> Option<&DiscSlot> {
        self.disc().filter(|d| d.aim == RETURNABLE)
    }

    /// The sensed disc is in front of player 2 by no more than `reach`.
    fn within(&self, d: &DiscSlot, reach: i16) -> bool {
        d.world_z < self.p2().world_y && d.world_z + reach >= self.p2().world_y
    }

    /// `$d4ea`.
    fn strike(&self) -> Option<Aim> {
        let d = self.returnable()?;
        (self.within(d, 0x1e) && self.in_hit_box(d)).then_some(Aim {
            stick: FIRE | 0x02,
            ..Aim::default()
        })
    }

    /// `$d554`.
    fn intercept(&self) -> Option<Aim> {
        let d = self.returnable()?;
        let deep = d.world_y > 0x46 || d.vel_y != 0;
        let lands = i16::from(column(self.disc_x_at(d, 0x4f)?)) + if deep { 4 } else { 0 };
        (lands == self.p2().grid_cell as i16 - 8).then(|| self.beside_disc(d))?
    }

    /// `$d598`.
    fn reach(&self) -> Option<Aim> {
        let d = self.returnable()?;
        self.within(d, 0x32).then(|| self.beside_disc(d))?
    }

    /// `$d5ba`: stand so the disc arrives in front or to one side, and use the
    /// matching stroke. A disc that never arrives ends the search at once.
    fn beside_disc(&self, d: &DiscSlot) -> Option<Aim> {
        let own = self.p2().world_x;
        for z in self.rows() {
            let x = self.disc_x_at(d, z)?;
            let (left, under, right) = ((x - 12, 0x8a), (x, 0x82), (x + 12, 0x86));
            let order = if left.0 > own {
                [left, under, right]
            } else if right.0 > own {
                [under, left, right]
            } else {
                [right, under, left]
            };
            let found = order.iter().find_map(|&(x, s)| self.aim_at(x, z, s));
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// `$d5fe`.
    fn bank(&self) -> Option<Aim> {
        let d = self.returnable()?;
        if !self.within(d, 0x32) {
            return None;
        }
        for z in self.rows() {
            let x = self.disc_x_at(d, z)?;
            let found = self.bank_stroke(d, x, z);
            if found.is_some() {
                return found;
            }
        }
        self.beside_disc(d)
    }

    /// `$d48e`: the first of the three strokes whose return would touch a side
    /// wall.
    ///
    /// **ST bug**, twice. `$d424` takes its start point from `d0`/`d1` the
    /// wrong way round, so it flies the disc from (depth, x) rather than from
    /// (x, depth). And the walk is accepted on `tst.w d5` -- the disc's speed,
    /// never 0 here -- where `d4`, the route, was meant: an unreachable cell
    /// goes into the plan as cell -1.
    fn bank_stroke(&self, d: &DiscSlot, x: i16, z: i16) -> Option<Aim> {
        if d.vel_x == 0 {
            return None;
        }
        let (dx, stick) = [(0, 0, 0x82), (-2, 12, 0x8a), (2, -12, 0x86)]
            .into_iter()
            .find(|&(dv, _, _)| touches_wall(z, x, d.vel_x + dv, d.dir_kind))
            .map(|(_, dx, stick)| (dx, stick))?;
        let dest = floor_cell(x + dx, z);
        Some(Aim {
            via: self.route(dest).unwrap_or(-1),
            dest,
            stick,
            ..Aim::default()
        })
    }

    /// `$d6b4`: the sensed disc is player 2's own, coming back; get under it.
    fn shadow(&self) -> Option<Aim> {
        let d = self.disc().filter(|d| d.aim != RETURNABLE)?;
        if self.p2().world_y - 0x0c <= d.world_z {
            return None;
        }
        for z in self.rows() {
            let x = self.disc_x_at(d, z)?;
            let found = self.aim_at(x, z, 0);
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// `$da0e`: roll until the low nibble, bit 1 cleared, is under 10. It is
    /// the stick for the throw.
    ///
    /// A stride that is a multiple of 16 with the generator's nibble in `C..=F`
    /// never gets there. The ST spins until a VBL adds one to the stride, the
    /// nibble then counts up to 0, and the stick is 0 (measured,
    /// `tests/fixtures/ai_spins_st.ndjson`).
    ///
    /// The stick and the generator's low nibble follow from that. Its high
    /// nibble also depends on how many draws came before the VBL, which is CPU
    /// time: a replay declares the number, and otherwise it is
    /// [`SPIN_DRAWS`] (KNOWN_ISSUES.md).
    fn throw_blind(&mut self) -> Aim {
        for tries in 1u32.. {
            let stick = self.env.roll() & 0x0d;
            if stick < 0x0a {
                return Aim {
                    stick,
                    ..Aim::default()
                };
            }
            // Only a stride that is a multiple of 16 can be stuck: a declared
            // VBL that has just landed leaves a loop that ends by itself.
            if tries.is_multiple_of(SPIN_DRAWS)
                && self.env.stride.is_multiple_of(16)
                && self.env.vbl_after.is_none()
            {
                self.env.vbl_lands();
                self.env.spun = true;
            }
        }
        unreachable!()
    }

    /// `$da84`.
    fn aim_by_row(&self) -> Option<Aim> {
        let y = self.p1().world_y;
        let from_the_back = || {
            self.back_wall()
                .or_else(|| self.direct_banked())
                .or_else(|| self.direct())
        };
        match y {
            21.. => from_the_back(),
            15..=20 if self.tile_ahead_stands(-4) => self.any_way(),
            15..=20 => self.direct(),
            10..=14 if self.tile_ahead_stands(4) => self.any_way(),
            10..=14 => from_the_back(),
            _ => self.any_way(),
        }
    }

    /// `$de12`.
    fn tile_by_row(&self) -> Option<Aim> {
        let y = self.p1().world_y;
        let from_the_back = || self.back_wall_banked().or_else(|| self.back_wall());
        match y {
            21.. => from_the_back(),
            15..=20 if self.tile_ahead_stands(-4) => self.at_tile(self.p1_tile_offset(-4)),
            15..=20 => self.direct(),
            10..=14 if self.tile_ahead_stands(4) => self.at_tile(self.p1_tile_offset(4)),
            10..=14 => from_the_back(),
            _ => self.at_tile_if_worth_it(self.p1_cell()),
        }
    }

    /// `$d1ec`, then a step to the other row: the tile across from player 1's.
    fn p1_tile_offset(&self, offset: i16) -> i16 {
        let p1 = self.p1();
        let row = if p1.world_y > P1_ROW_SPLIT { 4 } else { 0 };
        i16::from(column(p1.world_x)) + row - 1 + offset
    }

    fn tile_ahead_stands(&self, offset: i16) -> bool {
        self.target_hp(self.p1_tile_offset(offset)) & 0x7f != 0
    }

    // ---- running a plan --------------------------------------------------

    /// `$e30a` / `$e37a`: one pass of walking to `(tx, ty)`. Returns the stick
    /// and whether the step is over.
    fn walk(&self, (tx, ty): (i16, i16), stop: bool) -> (u8, bool) {
        let p2 = self.p2();
        // $e2d0: give up on a target whose floor has gone since.
        // It sign-extends the column byte where $d062 does not, and lets a
        // negative cell through as good ground.
        let cell = i16::from(column(tx) as i8) + if ty <= ROW_SPLIT { 4 } else { 0 } - 1;
        let gone = cell >= 0 && !self.floor_stands(cell);
        if gone || STEP_BUSY_STATES.contains(&p2.state_index) {
            return (0, true);
        }
        let (x, y) = (p2.world_x, p2.world_y);
        let stick = match tx.cmp(&x) {
            Ordering::Greater => RIGHT,
            Ordering::Less => LEFT,
            Ordering::Equal => 0,
        } | match ty.cmp(&y) {
            Ordering::Greater => 0x01,
            Ordering::Less => 0x02,
            Ordering::Equal => 0,
        };
        // $e35a-$e370. Not symmetric in y: 2 short of the row will do, 1 past
        // it will not.
        let arrived = (tx - 4..=tx + 4).contains(&x) && (ty - 2..=ty).contains(&y);
        (if arrived && stop { 0 } else { stick }, arrived)
    }
}

/// `disc+$11` nonzero: player 1's disc, which player 2 has to send back.
const RETURNABLE: PlayerId = PlayerId::One;

/// `$cea6`: the disc nearest player 2 among those still in front of them and
/// flying their way.
fn sense(state: &GameState) -> Option<usize> {
    let own_y = state.players[PlayerId::Two.index()].world_y;
    let (mut best, mut found) = (-1, None);
    for (i, d) in state.discs.iter().enumerate() {
        if d.simulated() && d.world_z < own_y && d.dir_kind >= 0 && d.world_z > best {
            best = d.world_z;
            found = Some(i);
        }
    }
    found
}

/// `$d424`: does a disc flown back from here meet a side wall before depth 0?
fn touches_wall(mut x: i16, mut z: i16, vx: i16, dir_kind: i16) -> bool {
    if dir_kind <= 0 {
        return false; // $cea6 never picks one; the ST loop would not end
    }
    loop {
        z = z.wrapping_sub(dir_kind);
        x = x.wrapping_add(vx);
        if !(0..=COURT_RIGHT).contains(&x) {
            return true; // only "ever touched" is used, so stop here
        }
        if z < 0 {
            return false;
        }
    }
}

impl Action {
    /// Compile the plan. Each arm is one routine's `move.l #step,(a1)+` run.
    fn plan(self, aim: Aim) -> [Step; PLAN_LEN] {
        const E: Step = Step::End;
        let (via, dest) = (centre(aim.via), centre(aim.dest));
        let straight = aim.via == aim.dest;
        let walk = |(x, y)| Step::Walk(x, y);
        let through = |(x, y)| Step::Through(x, y);
        // $df1a: let go of a stick with no direction for one pass first, so
        // the fire press is an edge.
        let throw = if aim.stick & 0x0f != 0 {
            [Step::Hold(FIRE | (aim.stick & 0x0f), 0x19), E]
        } else {
            [Step::Hold(0x81, 1), Step::Hold(FIRE, 0x19)]
        };
        match self {
            Action::WalkTo => [Step::Walk(aim.x, aim.y), E, E, E, E],
            Action::StrikeNow => [Step::Stroke(aim.stick), E, E, E, E],
            Action::WalkStrike if straight => [walk(via), Step::Stroke(aim.stick), E, E, E],
            Action::WalkStrike => [walk(via), walk(dest), Step::Stroke(aim.stick), E, E],
            Action::WalkWait if straight => [walk(via), Step::Wait, E, E, E],
            Action::WalkWait => [through(via), walk(dest), Step::Wait, E, E],
            Action::WalkThrow if straight => [walk(via), throw[0], throw[1], E, E],
            Action::WalkThrow => [through(via), walk(dest), throw[0], throw[1], E],
            Action::RunThrow if straight => [through(via), throw[0], throw[1], E, E],
            Action::RunThrow => [through(via), through(dest), throw[0], throw[1], E],
            Action::ThrowNow => [throw[0], throw[1], E, E, E],
            Action::WalkVia if straight => [walk(via), E, E, E, E],
            Action::WalkVia => [through(via), walk(dest), E, E, E],
            Action::PauseWalk if straight => [Step::Hold(0, 0x32), walk(via), E, E, E],
            Action::PauseWalk => [Step::Hold(0, 0x32), through(via), walk(dest), E, E],
        }
    }
}

/// Player 2's AI: one opponent's rule table and the maneuver in progress.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Ai {
    /// ST `$6c60`, 1..=18: which table. See [`tables`].
    pub opponent: u8,
    /// `$6da6` / `$6daa`: the maneuver in progress and its priority.
    pub latch: Option<(Latch, u8)>,
    /// `$6dac`: the compiled plan.
    pub plan: [Step; PLAN_LEN],
    /// `$6dfc`: the step being run.
    pub at: usize,
    /// `$6e00`: the disc slot a [`Latch::Strike`] or [`Latch::Shadow`] plan is
    /// about.
    pub watched: Option<usize>,
}

impl Ai {
    /// `$ce7e`, run at every round start: nothing latched, and the opponent's
    /// table selected. Out-of-range opponents have no rules, like 16.
    #[must_use]
    pub fn new(opponent: u8) -> Self {
        Ai {
            opponent,
            latch: None,
            plan: [Step::End; PLAN_LEN],
            at: 0,
            watched: None,
        }
    }

    /// This opponent's rules.
    #[must_use]
    pub fn rows(&self) -> &'static [Row] {
        usize::from(self.opponent)
            .checked_sub(1)
            .and_then(|i| tables::TABLES.get(i))
            .copied()
            .unwrap_or(&[])
    }

    /// `$d2cc`, one call. Returns the byte it leaves in `$6da1`: direction
    /// bits, plus `$80` for fire.
    #[must_use]
    pub fn p2_policy(&mut self, state: &GameState, env: &mut Surroundings) -> u8 {
        let mut call = Call::new(state, env);
        for row in self.rows() {
            // $d2ec / $d2f2: the latch may have moved earlier in this loop.
            if let Some((latch, priority)) = self.latch
                && (latch == row.latch || priority >= row.priority)
            {
                continue;
            }
            // $d2fa: the roll comes before the test, so it is spent either way.
            if call.env.roll() > row.threshold {
                continue;
            }
            let Some(aim) = call.test(row.test) else {
                continue;
            };
            self.plan = row.action.plan(aim);
            self.at = 0;
            if matches!(row.latch, Latch::Strike | Latch::Shadow) {
                self.watched = call.sensed;
            }
            self.latch = Some((row.latch, row.priority));
        }
        self.run(&call)
    }

    /// `$e222` / `$e244` / `$e274` / `$e290`: run the current step, or end the
    /// maneuver -- which takes a pass of its own, with no output.
    fn run(&mut self, call: &Call) -> u8 {
        let Some((latch, _)) = self.latch else {
            return 0;
        };
        let on_course = match latch {
            Latch::Throw | Latch::Move => true,
            Latch::Strike => call.sensed == self.watched,
            Latch::Shadow => {
                call.sensed == self.watched
                    && call
                        .disc()
                        .is_some_and(|d| call.p2().world_y - 0x0c > d.world_z)
            }
        };
        let (out, done) = match self.plan.get_mut(self.at) {
            Some(step) if on_course => match step {
                Step::End => return self.end(),
                Step::Walk(x, y) => call.walk((*x, *y), true),
                Step::Through(x, y) => call.walk((*x, *y), false),
                Step::Stroke(stick) => (*stick, false),
                Step::Wait => (0, false),
                Step::Hold(stick, left) => {
                    *left = left.wrapping_sub(1);
                    (*stick, *left == 0)
                }
            },
            _ => return self.end(),
        };
        self.at += usize::from(done);
        out
    }

    fn end(&mut self) -> u8 {
        self.latch = None;
        self.at = 0;
        0
    }
}

/// The computer playing player 2 (`$6da0` set): what [`GameState`] keeps of
/// `$d2cc` from one game pass to the next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Opponent {
    /// The rule table and the maneuver in progress.
    pub ai: Ai,
    /// `$6d2b` bit 7, "may act" (`$10ec0`): while clear, neither `$d2cc` nor
    /// player 2's control routine `$abb2` runs. Set by `new`; cleared when
    /// player 2's end sequence finishes. Match set-up also clears it for the
    /// training opponent.
    pub in_play: bool,
    /// `$6da1`: the joystick byte of the last decision.
    pub stick: u8,
}

impl Opponent {
    /// Opponent `number` (`$6c60`), in play, nothing latched: `$ce7e`.
    #[must_use]
    pub fn new(number: u8) -> Self {
        Opponent {
            ai: Ai::new(number),
            in_play: true,
            stick: 0,
        }
    }
}

/// The `$6c5d` PRNG contract: every writer, and a verifiable bound on how
/// many rolls `$d2cc`'s own dispatch loop can burn in one pass. Address
/// citations throughout are from a raw byte-scan of `discram.bin` for the
/// literal `6c 5d` operand (Part 12a/b/walls's own method -- Ghidra's `xref`
/// misses code it never disassembled, proven three times over now: `$efa8`,
/// `$968a`, and the two new sites below).
///
/// **Every site found** (19 raw hits, all now attributed -- Part 12b found
/// 19 and attributed 8; this phase attributes the remaining 11):
///
/// | site | what |
/// |---|---|
/// | `$968a` | THE RESET: `move.b $6ab5,$6c5d`, unconditional, inside an init block reached only through an unresolved indirect call (Part 12b) |
/// | `$d2fa`/`$d302` | `$d2cc`'s own dispatch roll -- one row's reaction check, [`ROWS`] below |
/// | `$da0e`/`$da16` | row 18's OWN test (`$da04`), a second roll inside a single row's test function, not the dispatch loop's |
/// | `$df8c`/`$df94` | the `$deea`/`$df58` walk-cascade actions' shared retry (Part 12b) |
/// | `$d07a`/`$d082` | a near-bank probe's retry loop (Part 12b, `reports/part12-rng.md`'s walk-cascade helper web) |
/// | `$9ac6`/`$9ad2`(->`$6e36`, mask `$70`) | **NEW, this phase**: the bonus mint's `$9ab6` "no-bonus, low bucket" tail (`$9d38 blt.w $9ab6`, D0<4, 4/128) -- a roll consumed even on a NON-mint outcome, feeding a tease/flicker parameter, not a code |
/// | `$9af4`/`$9afc`(->`$6e36`, mask `$07`) | the SAME mint's cell-picker, `$9aea` in `reports/part12-bonus.md`'s own citation -- picks 1 of 8 cells, reached by BOTH the low-bucket tease path and a successful mint (D0 4..14, 11/128); the 113/128 "no bonus" case (`$9d88 rts`) reaches neither and consumes nothing |
/// | `$9d26`/`$9d2e` | the mint's OWN code roll, `reports/part12-z8m.md`'s `$9d24` |
/// | `$11716`/`$1171e` and `$11746`/`$1174e` | **NEW, this phase**: two REJECTION-SAMPLING rolls (mask `$0f`, reroll on `==15`, i.e. uniform 1..15) inside the mode/character-select dispatch `reports/part12-dirkind.md` already opened (`$116b6`-`$1170e`) but did not finish -- `$11716` fires when flag `$6c96` is set (a path that bypasses the mode-1/2/3 checks entirely, `$116b0 tst.b $6c96; bne $11716`); `$11746` fires on mode 3 (tournament) after clearing a 16-byte "already picked" table at `$6c86`, sampling WITHOUT replacement from a 15-entry roster pool. Both write the result (`+1`) into `$6c60` -- the SAME mode-gate byte `part12-dirkind.md` already reads, now shown to be RNG-derived on at least one path, not only mode-selected. |
///
/// That is every one of the 19 raw hits: 1 reset, 3 dispatch/walk-cascade
/// rolls already named by Part 12a/b, 1 row-18-local roll, 2 bonus-mint
/// rolls (code, cell-pick/tease), and the 2 mode-select rolls found this
/// phase -- 1 + 3 + 1 + 2 + 2 = 9 roll-or-reset SITES, each a read+write
/// pair except the reset (write-only), matching 1 + 8*2 + 2 = 19.
///
/// **What this means for reconstruction**: the mode-select rolls only run
/// during character/mode setup (well before a match's own frame 0 in every
/// fixture on hand), and the bonus-mint rolls run on a fixed 20-tick gate
/// this phase's own oracle columns (`gate_6e3c`, `mint_6e3a`) now expose
/// directly. Nothing here changes Part 12b's verdict that `$6c5d` cannot be
/// PREDICTED from nothing; it sharpens which consumers a per-frame sample
/// has to account for to explain an observed delta -- see the `rng_verify` test module.
pub mod rng {
    /// The 20-row table at `$efa8` (`reports/part12-ai.md`): `(priority,
    /// threshold, identity)`. `identity` is the row's `$e2xx`/`$e274`
    /// function pointer as it reads in `$6da6` -- NOT modelled as an enum,
    /// because the fixture's own `latch_id` column carries the real ST
    /// pointer and this table exists to be compared against it, not to
    /// replace it.
    pub const ROWS: [(u8, u8, u32); 20] = [
        (50, 255, 0xe290), // 0: escape ($e0d8)
        (30, 255, 0xe290), // 1: avoid ($e158)
        (20, 200, 0xe222), // 2
        (20, 150, 0xe222), // 3
        (10, 100, 0xe222), // 4
        (12, 230, 0xe244), // 5
        (10, 90, 0xe274),  // 6
        (10, 90, 0xe274),  // 7
        (10, 90, 0xe274),  // 8
        (10, 90, 0xe274),  // 9
        (10, 90, 0xe274),  // 10
        (10, 90, 0xe274),  // 11
        (10, 90, 0xe274),  // 12
        (10, 90, 0xe274),  // 13
        (10, 90, 0xe274),  // 14
        (10, 90, 0xe274),  // 15
        (10, 90, 0xe274),  // 16
        (10, 100, 0xe274), // 17 -- 90 until the generated tables disagreed
        (9, 60, 0xe274),   // 18
        (8, 50, 0xe290),   // 19
    ];

    /// An UPPER BOUND (not always exact) on how many of the 20 rows reach
    /// the reaction roll in one `$d2cc` pass, given the latch state
    /// ENTERING the pass. Exact whenever no row preempts the latch mid-pass
    /// (`$d2ec`/`$d2f2`: a row rolls iff its identity differs from the
    /// CURRENTLY latched one and its priority exceeds the CURRENTLY latched
    /// priority -- both can change mid-pass the instant an earlier-indexed
    /// row fires, which is why this is a bound and not a replay: knowing a
    /// row's test PASSED would need that row's test decoded, which for 12
    /// of the 18 RNG-gated rows this project does not have).
    ///
    /// A fired row can only ever REDUCE the count below this bound (by
    /// raising the effective latch priority partway through the table, so
    /// later rows stop being eligible) -- it can never raise it, since the
    /// loop is a straight-line pass over exactly [`ROWS`], once. That
    /// asymmetry is what makes "delta achievable within this bound" a
    /// falsifiable check rather than a tautology: `$6ab5` (the stride) is
    /// not always invertible mod 256 (even strides lose bits), so most
    /// (stride, delta) pairs have NO solution `k` in a 21-wide window,
    /// meany passing this check on real data is a real constraint, not a
    /// certainty.
    #[must_use]
    pub fn eligible_rolls_bound(latch_priority: u16, latch_identity: u32) -> u32 {
        ROWS.iter()
            .filter(|&&(priority, _, identity)| {
                identity != latch_identity && u16::from(priority) > latch_priority
            })
            .count() as u32
    }

    /// Does at least one `k` in `0..=bound` satisfy `(prev + k * stride) %
    /// 256 == next`? `stride` is `$6ab5`, fixed for the whole pass (the VBL
    /// counter's low byte does not change mid-frame).
    #[must_use]
    pub fn delta_reachable(prev: u8, next: u8, stride: u8, bound: u32) -> bool {
        (0..=bound).any(|k| {
            let acc = (u32::from(prev) + k * u32::from(stride)) % 256;
            acc == u32::from(next)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two transcriptions of `$efa8`: [`rng::ROWS`], made by hand in Part 12,
    /// and [`tables::TABLES`], generated from RAM.
    #[test]
    fn the_hand_made_table_agrees_with_the_generated_one() {
        let pointer = |l| match l {
            Latch::Strike => 0xe222,
            Latch::Shadow => 0xe244,
            Latch::Throw => 0xe274,
            Latch::Move => 0xe290,
        };
        let generated: Vec<_> = Ai::new(15)
            .rows()
            .iter()
            .map(|r| (r.priority, r.threshold, pointer(r.latch)))
            .collect();
        assert_eq!(generated, rng::ROWS);
    }

    /// `$da0e` with a stride of 0 never leaves a bad nibble on its own: only
    /// the VBL's `addq` gets it out, and `$6ab5` stays where that left it.
    /// [`SPIN_DRAWS`] is the median of the spins recorded in play, and each of
    /// those is what is left of its video frame when the loop starts: 160,256
    /// cycles at 80 a draw, less 4 or 5 draws' worth of interrupts, and 4 more
    /// where a joystick report lands in that frame (input seed 22).
    #[test]
    fn the_spin_count_is_the_recorded_median() {
        let text = include_str!("../../../tests/fixtures/spins_in_play_st.ndjson");
        let field = |line: &str, key: &str| -> u32 {
            let from = line.split_once(&format!("\"{key}\":")).expect(key).1;
            let digits: String = from.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().expect(key)
        };
        let mut draws: Vec<u32> = text
            .lines()
            .map(|line| {
                let n = field(line, "draws");
                let left = (160_256 - field(line, "loop_at") + 40) / 80;
                assert!((4..=8).contains(&(left - n)), "{line}");
                n
            })
            .collect();
        draws.sort_unstable();
        assert_eq!(draws.len(), 12);
        assert_eq!(SPIN_DRAWS, draws[draws.len() / 2]);
    }

    #[test]
    fn a_spinning_blind_throw_ends_with_a_vbl() {
        let number = (1..=18)
            .find(|&n| Ai::new(n).rows().iter().any(|r| r.test == Test::ThrowBlind))
            .unwrap();
        let mut ai = Ai::new(number);
        let row = ai
            .rows()
            .iter()
            .find(|r| r.test == Test::ThrowBlind)
            .unwrap();
        // Latched just under the row, so it is the first that may roll.
        ai.latch = Some((Latch::Move, row.priority - 1));
        let mut state = GameState::default();
        state.players[1].disc_cap = 1;
        let mut env = Surroundings {
            rng: 0x0c,
            stride: 0,
            ..Surroundings::default()
        };
        let _ = ai.p2_policy(&state, &mut env);
        assert_ne!(env.rng, 0x0c, "the spin was entered and left");
        assert_eq!(
            (env.stride, env.vbl_sample, env.spun),
            (1, Some(0x0c), true)
        );
    }

    #[test]
    fn opponents_without_rules_do_nothing() {
        for opponent in [0, 16, 19, 255] {
            let mut env = Surroundings {
                stride: 1,
                ..Surroundings::default()
            };
            let mut ai = Ai::new(opponent);
            assert_eq!(ai.p2_policy(&GameState::default(), &mut env), 0);
            assert_eq!(env.rng, 0, "no rule, no roll");
        }
    }
}

/// Verifies [`rng::eligible_rolls_bound`] against `tests/fixtures/
/// bonus_code1.ndjson` -- the first fixture with `rng_6c5d`/`latch_id`/
/// `latch_prio`/`gate_6e3c` columns at all (`reports/part12-walls.md`).
///
/// This is a bound check, not a replay (see [`rng`]'s own docs for why an
/// exact replay needs rows 6-17's undecoded tests): for every consecutive
/// sampled pair where the dispatch ran exactly once (`updates == 1`) and the
/// latch identity/priority the fixture itself recorded is UNCHANGED across
/// the pair (ruling out the one case the bound is not exact for -- a row
/// firing and unlatching again inside the same pass), the observed `$6c5d`
/// delta must be reachable within `[rng::eligible_rolls_bound`'s value,
/// plus up to 2 more if `gate_6e3c` shows this frame's bonus-mint gate also
/// fired (`reports/part12-walls.md`'s new-consumer table)`]` rolls of the
/// known stride. `cargo test -p disc-core --lib ai::rng_verify --
/// --nocapture` prints every pair checked.
#[cfg(test)]
mod rng_verify {
    use serde::Deserialize;

    use super::rng::{delta_reachable, eligible_rolls_bound};

    #[derive(Deserialize, Clone)]
    struct TFrame {
        frame: u64,
        vbl_6ab4: u32,
        rng_6c5d: u8,
        latch_id: u32,
        latch_prio: u16,
        gate_6e3c: u16,
        #[serde(default = "one")]
        updates: u16,
    }

    fn one() -> u16 {
        1
    }

    fn fixture(name: &str) -> Vec<TFrame> {
        let path = format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        text.lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{path}: {e}")))
            .collect()
    }

    #[test]
    fn bonus_code1_stream_within_bound() {
        let frames = fixture("bonus_code1.ndjson");
        let (mut checked, mut skipped_unstable, mut skipped_multipass) = (0u32, 0u32, 0u32);
        for w in frames.windows(2) {
            let [cur, next] = w else { unreachable!() };
            if next.updates != 1 {
                skipped_multipass += 1;
                continue;
            }
            if next.latch_id != cur.latch_id || next.latch_prio != cur.latch_prio {
                // The one case the bound is not exact for (a row firing and
                // un-latching inside the same pass) -- see the module doc.
                skipped_unstable += 1;
                continue;
            }
            // The oracle samples at PC == $8198, BEFORE that VBL's own
            // $6ab4 increment runs (`oracle/README.md`) -- so the VBL during
            // which the pass between `cur` and `next` actually executed is
            // the one `next`'s own sample reports, not `cur`'s.
            let stride = (next.vbl_6ab4 & 0xff) as u8;
            let mut bound = eligible_rolls_bound(cur.latch_prio, cur.latch_id);
            // A bonus-mint gate-fire this frame (the countdown reloading to
            // 20) consumes 1 roll unconditionally and up to 1 more (the
            // cell-pick/tease tail) -- reports/part12-walls.md's `rng` doc.
            if next.gate_6e3c == 20 && cur.gate_6e3c != 20 {
                bound += 2;
            }
            let ok = delta_reachable(cur.rng_6c5d, next.rng_6c5d, stride, bound);
            checked += 1;
            if !ok {
                panic!(
                    "frame {}->{}: rng_6c5d {} -> {} not reachable within {bound} rolls of stride {stride} (latch prio={} id={:#x})",
                    cur.frame,
                    next.frame,
                    cur.rng_6c5d,
                    next.rng_6c5d,
                    cur.latch_prio,
                    cur.latch_id
                );
            }
        }
        println!(
            "bonus_code1 rng bound: {checked} pairs checked, {skipped_unstable} skipped (latch changed), {skipped_multipass} skipped (multi-pass)"
        );
        assert!(checked > 0, "fixture produced no checkable pairs at all");
    }
}
