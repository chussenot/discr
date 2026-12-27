//! Disc flight, steering and impact. Owned by bead `discr-leu` (I3).
//!
//! ST `$a4ea` is the update loop, disassembled in full in the Part 10 section
//! of `docs/disc-notes.md`. Per record of the 8, stride `$42` from `$6e3e`:
//!
//! ```text
//! $a4f0  tst.b ($10,a5) ; beq next      ; +$10 == 0 -> the slot is FREE
//! $a534  tst.b ($10,a5) ; bpl next      ; bit 7 clear -> occupied, NOT simulated
//! $a53c  d0 = +$00 world_x   d1 = +$02 world_y   d2 = +$04 world_z
//! $a546  tst.l ($12,a5) ; jsr (a0)      ; the STEERING HOOK, if installed
//! $a552  d0 += +$06 vel_x
//! $a556  d1 += +$08 vel_y
//! $a55a  d2 += +$0a dir_kind
//! $a58e  d0 > $9b  -> clear hook, neg vel_x,    clamp d0 = $9b
//! $a5a6  d0 < 0    -> clear hook, neg vel_x,    clamp d0 = 0
//! $a5ba  d2 > $4f  -> clear hook, neg dir_kind, clamp d2 = $4f, far  wall
//! $a5fe  d2 < 0    -> clear hook, neg dir_kind, clamp d2 = 0,   near wall
//! $a640  vel_y decays one step toward zero
//! $a652  bsr $10fd8  (player 1's hit test)   $a656  bsr $c826  (player 2's)
//! $a65e  write d0/d1/d2 back
//! ```
//!
//! So the whole of flight is: optionally steer, integrate three coordinates by
//! three velocities, clamp each against a bound that negates its velocity, and
//! bleed `vel_y` back toward zero.
//!
//! # What Part 10 settled
//!
//! * **`world_y` IS integrated by `vel_y`** (`$a556`). The Part 9 note saying
//!   otherwise is retracted in `docs/disc-notes.md`: `vel_y` is decayed at
//!   `$a640` *after* the integration and before the sampling point, so a
//!   one-frame impulse moves `world_y` by one and reads back as 0. It is
//!   structurally invisible in a trace, which is why it looked inert.
//! * **The steering "gate" is [`DiscSlot::hook`]** (`disc+$12`), not a flag.
//!   Nothing gates `$a722`; it runs while a hook is installed. Each bound
//!   clears the hook, and only the two players' hit tests install one -- which
//!   is why both player-2 aim variants are live inside one round.
//! * **The bounds are `world_x` in `0..=155` and `world_z` in `0..=79`.** The
//!   ceiling this module used to refuse to invent is `$9b` = 155, and
//!   `tests/fixtures/golden.ndjson` reaches it exactly.
//! * **The "dwell" is not a `world_z` phase.** It is `disc+$10` losing bit 7,
//!   after which the ST stops simulating the record entirely -- see
//!   [`crate::DiscSlot::active`].
//!
//! # What this module still does NOT decide
//!
//! * **what installs a hook** -- decoded (Part 10f/11/11j, bd discr-ovl.1
//!   CLOSED): the two hit tests' anticipation-cascade tails, `$cb2c`-`$cc9a`
//!   for player 2 and `$112f4`-`$1147a` for player 1, off a mirrored cascade of
//!   range checks against each player's position and reach --
//!   [`crate::player::anticipate`] implements both halves and installs all
//!   four hooks itself. [`DiscSlot::hook`] is still reseeded from the trace
//!   every tick in `tracecheck`'s replay harness (same as `state_index`), but
//!   that is now a **comparison**, not a feed: `disc-core` produces the value
//!   from its own state, the way it produces `state_index`.
//! * **what retires a disc** -- what takes `disc+$10` off `$ff`.
//!   `// UNKNOWN: see bd discr-0fm`.
//! * **[`serve`]'s trigger** -- now *known* (`$c06e`: player 2's animation
//!   cursor `$6d5a` reaching `$4602`) but it lives in player 2's control
//!   routine, which this crate does not model. `// UNKNOWN: see bd discr-b6x`.
//! * **[`impact`]'s cell** -- `$a24c` computes it as
//!   `colTable[$7c02 + world_x] + (4 if world_y > $46)`, and the caller is the
//!   near wall at `$a618`. The column table is `$7bfe` read at +4, which this
//!   crate does not carry. `// UNKNOWN: see bd discr-5w5`.
//!
//! Screen X/Y (`+$0c` / `+$0e`) are projection, recomputed every frame at
//! `$a6b2`/`$a6b6` from world (x, y, z) through LUTs. They are not state and do
//! not appear here.

use core::cmp::Ordering;

use crate::bonus::{self, Bonus};
use crate::effects::{Strike, Wall};
use crate::{
    COLUMN_TABLE_LEN, COLUMN_WIDTH, Cue, DirBits, DiscSlot, Event, Input, MatchRecord, Mode,
    Player, PlayerId, SteerHook, TILE_CELLS, Tile, VEL_CLAMP, tile,
};

/// Subtracted from the aimed player's world X to get the disc's X aim point.
///
/// ST `$a71a` `steer_at_p1_x`: the target is `$6ca2 - $13`. ST `$a816` is the
/// player-2 variant of the same offset against `$6d22`.
pub const AIM_X_OFFSET: i16 = 0x13;

/// The other X aim offset: ST `$a7dc` `subq.w #$04,d5`.
///
/// `$a7d8` aims 4 short of player 2 rather than `$13` short, and steers only
/// the X axis. Which of the two a disc gets is decided by player 2's hit test
/// -- [`crate::player::anticipate`], decoded and implemented, bd discr-ovl.1
/// CLOSED -- not by anything in this module.
pub const AIM_X_WIDE_OFFSET: i16 = 0x04;
/// How far right of its player hooks `$a7cc` and `$a88a` aim. ST `$a7d0`,
/// `$a88e`.
pub const AIM_X_RIGHT_OFFSET: i16 = 0x0c;

/// The player record's constant height reference, ST `player+$04` (`$6ca4`).
///
/// ST Part 9: `+$04` is a **constant 99**, not the player's Y. The player's Y
/// is `+$06` (`$6ca6`) and it is *not* what vertical homing reads -- a core
/// that steers `vel_y` at `+$06` diverges from the trace. Held as a constant
/// rather than a [`Player`] field because it never changes and
/// `docs/state-schema.md` (read-only) does not model it.
pub const PLAYER_HEIGHT_REF: i16 = 99;

/// Subtracted from [`PLAYER_HEIGHT_REF`] to get the disc's Y aim point.
///
/// ST `$a758` `steer_at_p1_y`: the target is `$6ca4 - $10`, i.e. `99 - 16` =
/// 83, and the observed disc `world_y` settles at 83. That block never fired
/// in any trace we have, so [`step`] does not use this -- see [`aim_y`].
pub const AIM_Y_OFFSET: i16 = 0x10;

/// `dir_kind` written when a disc is served.
///
/// ST `$a618`: `move.w #$0001,($000a,a5)`. Observed: a racked disc reads `-3`
/// at world (140, 53); on launch it reads `+1` at world (135, 0) and `world_z`
/// starts climbing.
pub const SERVE_DIR_KIND: i16 = 1;

/// `dir_kind` forced when the far wall damages its own grid.
///
/// ST `$a5d6`: `move.w #-1,($000a,a5)`, the mirror of [`SERVE_DIR_KIND`]'s
/// `$a618`. Not simply `wrapping_neg()` of whatever `dir_kind` carried in, for
/// the same reason `$a618` isn't either (see [`step`]'s near-wall branch): a
/// multi-bounce disc could arrive with a magnitude other than 1.
pub const FAR_WALL_DIR_KIND: i16 = -SERVE_DIR_KIND;

/// `dir_kind` on the return leg: the disc comes back three times faster.
///
/// Observed on both discs of `tests/fixtures/tile_damage.ndjson` and in
/// `golden.ndjson`. Note this is **not** `neg.w` of [`SERVE_DIR_KIND`]: the
/// magnitude changes 1 -> 3 across the turn, so `$a606` alone does not account
/// for the flip and something else writes the kind.
/// `// UNKNOWN: see bd discr-5w5`.
pub const RETURN_DIR_KIND: i16 = -3;

/// The near end of the run, where the return leg turns outbound again.
///
/// `world_z` clamps here rather than overshooting: fixture f70 steps 2 -> 0
/// under `dir_kind` -3 (a move of -2) and `dir_kind` becomes
/// [`SERVE_DIR_KIND`]. Disc 1 does the same at f208, so the near turn is in
/// the loop and [`step`] models it.
pub const Z_NEAR: i16 = 0;

/// The far bound on `world_z`. ST `$a5ba`: `cmp.w #$4f,d2`.
///
/// Reaching it clears the hook, negates `dir_kind` and clamps `world_z` to 79.
/// **Retracted (Part 12)**: this note used to say no trace reaches it,
/// citing a deepest observed `world_z` of 54. Three fixtures now do:
/// `tests/fixtures/handover.ndjson` frame 259 and `tests/fixtures/
/// p1_walk.ndjson` frame 220 (the disc reaches exactly 79 and its owner
/// byte flips 0 -> 255 in the same tick -- `$a5e2`'s transfer arm, taken
/// because owner arrived at 0), plus `tests/fixtures/farbank.ndjson`, a
/// dedicated capture of the far bank. No trace reaches the OTHER arm
/// (`$a5d6`, owner arriving non-zero, which damages the far grid at
/// `$9f5e`) -- see [`step`]'s far-wall branch and bd discr-ovl.3. The old
/// claim was about the traces on hand at the time, not a property of the
/// bound.
///
/// It is emphatically *not* where the old "dwell at 54" came from. That was
/// `disc+$10` losing bit 7; see [`crate::DiscSlot::active`].
pub const Z_FAR: i16 = 0x4f;

/// The low bound on `world_x`. ST `$a5a6`: `tst.w d0; bpl`.
pub const X_MIN: i16 = 0;

/// The disc reads the `$7bfe` column table **4 bytes in**. ST `$a250`:
/// `move.b ($04,a0,d0.w),d5`, where the player's own lookup at `$f65c` is
/// `move.b (a0,d0.w)`. So a disc's column boundaries sit 4 world units left of
/// a player's: the table is 152 bytes of `1 + x / 40`, and reading it at
/// `x + 4` puts the steps at 36, 76 and 116 rather than 40, 80 and 120.
pub const DISC_COLUMN_OFFSET: i16 = 4;

/// The disc's near/far row threshold. ST `$a254`: `cmp.w #$46,d1; ble`.
///
/// 70, against the *player* code's 14 (`$f838`) -- because a disc's `world_y`
/// runs around 81 and a player's around 18. Both add 4 to the cell index for
/// the far row.
pub const DISC_FAR_ROW_Y: i16 = 0x46;

/// The high bound on `world_x`. ST `$a58e`: `cmp.w #$9b,d0`.
///
/// The ceiling this module used to refuse to invent, now read off the
/// instruction. `tests/fixtures/golden.ndjson` reaches `world_x` 155 exactly,
/// so unlike [`Z_FAR`] this one is confirmed by trace as well as by code.
pub const X_MAX: i16 = 0x9b;

/// The `world_y` every served disc carries. ST `$c084` / `$c118`:
/// `move.w #$0051,d0`, i.e. **81**, literal in both throw states.
///
/// Not to be confused with the `$52` a disc record holds after `$aa50`'s round
/// init, which is a different value in a different place.
pub const SERVE_WORLD_Y: i16 = 0x51;

/// A row of [`THROW_STATES`].
pub type ThrowState = (u8, i16, [(u32, i16); 2]);

/// The four throw states of both players: `(state, step, [player 1, player 2])`,
/// each side as `(animation gate, x offset)`.
///
/// ST `$10e2c` (player 1) and `$c6ec` (player 2), 32-entry state tables. Four
/// entries of each build a disc record, with the same code and these constants
/// -- the animation cursor value the release happens on, the X offset from the
/// thrower, and the sideways step:
///
/// | state | player 1 | gate `$6cda` | `world_x` | player 2 | gate `$6d5a` | `world_x` | step |
/// |---|---|---|---|---|---|---|---|
/// | 3 | `$fa0c` | `$2d40` | `x - $b` | `$b3ee` | `$4754` | `x - $b` | 2 |
/// | 4 | `$fabe` | `$2d06` | `x + 4` | `$b4a0` | `$471a` | `x + 4` | 2 |
/// | 15 | `$10770` | `$2bee` | `x - 9` | `$c068` | `$4602` | `x - 9` | 1 |
/// | 16 | `$10806` | `$2bc6` | `x + 3` | `$c0fe` | `$45da` | `x + 3` | 1 |
///
/// 3 and 4 are the running throws, which leave with twice the sideways step;
/// 15 and 16 are the standing throws. Player 1's four are measured
/// (`tests/fixtures/p1_throw.ndjson`, `p1_run.ndjson`), and so are player 2's
/// gates and offsets (`tests/fixtures/match_p2*.ndjson`, `player/replay.rs`;
/// state 4 releases once there). The `move.w #$51,d0` that starts every
/// parameter build
/// appears exactly eight times in the image, four per player.
pub const THROW_STATES: [ThrowState; 4] = [
    (3, 2, [(0x2d40, -0x0b), (0x4754, -0x0b)]),
    (4, 2, [(0x2d06, 0x04), (0x471a, 0x04)]),
    (15, 1, [(0x2bee, -0x09), (0x4602, -0x09)]),
    (16, 1, [(0x2bc6, 0x03), (0x45da, 0x03)]),
];

/// The `(x offset, step)` of a release, if `who` in `state` with the animation
/// cursor at `cursor` lets a disc go.
#[must_use]
pub fn release_at(who: PlayerId, state: u8, cursor: u32) -> Option<(i16, i16)> {
    THROW_STATES.iter().find_map(|&(s, step, sides)| {
        let (gate, x_offset) = sides[who.index()];
        (s == state && gate == cursor).then_some((x_offset, step))
    })
}

/// The state a thrower enters on the frame the disc leaves.
/// ST `$c0c4` / `$c158`: `move.b #$11,$6d2e`.
pub const STATE_AFTER_THROW: u8 = 0x11;

/// The value `$a9b8`'s `st` puts in [`DiscSlot::active`].
pub const ACTIVE_LIVE: u8 = 0xff;

/// What a catch adds to it. ST `$caae` / `$cb1e`: `addq.b #4,($10,a5)`, which
/// off `$ff` wraps to 3 and starts the countdown.
pub const ACTIVE_RETIRE_STEP: u8 = 4;

/// Count every retired slot down one. ST `$012582`-`$012594`, in the render
/// pass rather than in `$a4ea`:
///
/// ```text
/// $012582  tst.b ($10,a5)
/// $012586  bmi $12596          ; live -> draw it
/// $012588  subq.b #1,($10,a5)  ; retired -> one frame closer to free
/// ```
///
/// A free slot is skipped by the caller, so 0 does not wrap back to `$ff`.
/// Called after the disc loop, which is why a disc caught on tick N already
/// reads 2 rather than 3 when tick N is sampled.
pub fn retire_tick(discs: &mut [DiscSlot]) {
    for d in discs {
        if d.occupied() && !d.simulated() {
            d.active -= 1;
        }
    }
}

/// The disc's X aim point for the player it is homing on.
///
/// ST `$a71a` reads `$6ca2 - $13` for player 1. Player 2 has *two* observed
/// variants -- `$a7d8` (`$6d22 - 4`) and `$a816` (`$6d22 - $13`) -- and both
/// are live within one round, so which one a given disc uses is selected by
/// something that is not decoded. This uses the `$a816` form for both players.
/// `// UNKNOWN: see bd discr-217`.
#[must_use]
pub fn aim_x(players: &[Player; 2], aim: PlayerId) -> i16 {
    players[aim.index()].world_x - AIM_X_OFFSET
}

/// The disc's Y aim point. ST `$a758`: `$6ca4 - $10`, the same for both
/// players because `player+$04` is a constant.
///
/// Exposed but unused by [`step`]: `$a758` never fired in the 84 recorded
/// frames, so what gates it is not decoded. `// UNKNOWN: see bd discr-tan`.
#[must_use]
pub const fn aim_y() -> i16 {
    PLAYER_HEIGHT_REF - AIM_Y_OFFSET
}

/// One frame of velocity steering: the literal `$a722`-`$a758` rule.
///
/// Three cases and no others -- `d5` is the aim point, `d0` the coordinate,
/// `($0006,a5)` the velocity:
///
/// ```text
/// $a722  cmp.w d0,d5
/// $a724  bgt -> $a74c   aim > pos:  if vel < +2 then vel += 1   (clamp +2)
/// $a726  blt -> $a73c   aim < pos:  if vel > -2 then vel -= 1   (clamp -2)
///        else  $a728    aim == pos: vel decays TOWARD ZERO by 1
///                         $a72c bmi -> $a736 addq  (vel < 0: += 1)
///                         $a72e beq -> done        (vel == 0: nothing)
///                         $a730      subq          (vel > 0: -= 1)
/// ```
///
/// The at-target decay is the whole of the damping: no gap limiting, no
/// proportional term, no angle table.
///
/// [`step`] calls this with the **player-2** aim point ([`aim_x`] of
/// [`PlayerId::Two`], the `$a816` variant), which reproduces every velocity
/// transition on frames 12-34 of `tests/fixtures/tile_damage.ndjson`. Two
/// things about the call site are inferred rather than decoded: which aim
/// variant applies, and why the descent to the near bound is exempt. Both are
/// `// UNKNOWN: see bd discr-217`.
#[must_use]
pub fn steer(vel: i16, pos: i16, target: i16) -> i16 {
    match target.cmp(&pos) {
        // $a74c: bgt -- clamp +2.
        Ordering::Greater if vel < VEL_CLAMP => vel + 1,
        // $a73c: blt -- clamp -2.
        Ordering::Less if vel > -VEL_CLAMP => vel - 1,
        // $a728-$a736: at target, unwind one step toward zero.
        Ordering::Equal => vel - vel.signum(),
        _ => vel,
    }
}

/// One frame of *vertical* velocity steering: ST `$a758` / `$a854`.
///
/// The same three cases as [`steer`] with **one asymmetry, which is real**: the
/// downward branch has no clamp.
///
/// ```text
/// $a760  cmp.w d1,d5
/// $a762  bgt -> $a780   aim > pos:  if vel < +2 then vel += 1     (clamp +2)
/// $a764  beq -> $a76c   aim == pos: vel decays toward zero by 1
///        else  $a766    aim < pos:  vel -= 1                      (NO clamp)
/// ```
///
/// `$a7f8`, the X rule's `blt` arm, guards with `cmpi.w #-2,($06,a5); ble`.
/// `$a766` has no such guard, so a disc held above its aim point can build up
/// an unbounded downward `vel_y`. Transcribed rather than tidied: no trace
/// reaches a `vel_y` below -1, so this is a code read, and inventing a
/// symmetric clamp would be inventing a rule.
#[must_use]
pub fn steer_y(vel: i16, pos: i16, target: i16) -> i16 {
    match target.cmp(&pos) {
        // $a780: bgt -- clamp +2.
        Ordering::Greater if vel < VEL_CLAMP => vel + 1,
        Ordering::Greater => vel,
        // $a76c-$a77a: at target, unwind one step toward zero.
        Ordering::Equal => vel - vel.signum(),
        // $a766: subq.w #1 with no clamp.
        Ordering::Less => vel - 1,
    }
}

/// The `(x, y)` aim point a hook steers toward, or `None` for an axis the hook
/// does not touch.
///
/// The only difference between the three routines: `$a7d8` `rts`es at `$a814`
/// before the vertical block, so it never writes `vel_y`.
#[must_use]
pub fn aim_for(hook: SteerHook, players: &[Player; 2]) -> (Option<i16>, Option<i16>) {
    match hook {
        SteerHook::None => (None, None),
        // $a71a: $6ca2 - $13, falling through to $a758's $6ca4 - $10.
        SteerHook::AtP1 => (
            Some(players[PlayerId::One.index()].world_x - AIM_X_OFFSET),
            Some(aim_y()),
        ),
        // $a78e: $6ca2 - 4, X only -- it rts'es before the vertical block, the
        // same shape as $a7d8.
        SteerHook::AtP1Wide => (
            Some(players[PlayerId::One.index()].world_x - AIM_X_WIDE_OFFSET),
            None,
        ),
        // $a7d8: $6d22 - 4, X only.
        SteerHook::AtP2Wide => (
            Some(players[PlayerId::Two.index()].world_x - AIM_X_WIDE_OFFSET),
            None,
        ),
        // $a816: $6d22 - $13, falling through to $a854's $6d24 - $10.
        SteerHook::AtP2Deep => (
            Some(players[PlayerId::Two.index()].world_x - AIM_X_OFFSET),
            Some(aim_y()),
        ),
        // $a7cc: $6ca2 + $c, into $a722, so the vertical block runs too.
        SteerHook::AtP1Right => (
            Some(players[PlayerId::One.index()].world_x + AIM_X_RIGHT_OFFSET),
            Some(aim_y()),
        ),
        // $a88a: $6d22 + $c, into $a81e, so the vertical block runs too.
        SteerHook::AtP2Right => (
            Some(players[PlayerId::Two.index()].world_x + AIM_X_RIGHT_OFFSET),
            Some(aim_y()),
        ),
    }
}

/// Which grid cell a disc at `(world_x, world_y)` strikes. ST `$a24c`, the
/// first six instructions -- bd discr-5w5's `d5`.
///
/// ```text
/// $a24c  lea $7bfe,a0
/// $a250  move.b ($04,a0,d0.w),d5     ; the column, read 4 bytes in
/// $a254  cmp.w #$46,d1 ; ble $a25c
/// $a25a  addq.b #4,d5                ; world_y > 70 -> the far row
/// $a25c  ext.w d5 ; lsl.w #3,d5      ; x8, the tile stride
/// $a260  lea $7616,a0                ; the NEAR grid
/// ```
///
/// So the cell index is `column(world_x + 4) + (4 if world_y > 70)`, which
/// lands in **1..=8** -- and the player's `grid_cell` rule
/// (`8 + column(x) + (4 if y > 14)`) lands in 9..=16. The 17-entry bank at
/// `$7616` is therefore two rows of eight: **1..8 is the wall a disc hits and
/// 9..16 is the floor the players walk on**, with entry 0 unused (its words
/// are the far bank's entry 16 -- see [`crate::TILE_CELLS`]).
/// That is consistent
/// with the observed tile events -- cells 6, 7 and 8 changed under disc impact
/// and cell 14, in the floor bank, changed under something else (bd discr-b4q).
///
/// **Shared by the far grid too (Part 12, discr-ovl.3)**: `$9f5e` is `$a24c`
/// instruction-for-instruction with `lea $7596` substituted for `$7616` (see
/// `docs/disc-notes.md`, "There are TWO 16-cell tile banks") -- the column
/// read at `d0`/`d1` and this whole cell computation are upstream of that
/// substitution, so [`step`]'s far-wall branch reuses this same function
/// rather than re-deriving it.
///
/// Outside the table the ST reads 0, the same "not in the arena" value the
/// player's own lookup gives, so the cell comes out as 0 or 4. `world_x` is
/// bounded to `0..=155` by [`X_MIN`]/[`X_MAX`] and the table is
/// [`COLUMN_TABLE_LEN`] = 160 long, so `x + 4` is always inside it in practice.
#[must_use]
pub fn disc_cell(world_x: i16, world_y: i16) -> usize {
    let x = world_x + DISC_COLUMN_OFFSET;
    let column = if (0..COLUMN_TABLE_LEN).contains(&x) {
        1 + (x / COLUMN_WIDTH) as usize
    } else {
        0
    };
    column + if world_y > DISC_FAR_ROW_Y { 4 } else { 0 }
}

/// Advance one disc slot by one frame. ST `$a4ea`, one iteration.
///
/// Transcribed from the disassembly in the module docs, in the ST's order,
/// which matters in two places: the hook runs *before* the integration, and
/// `vel_y` decays *after* it.
///
/// 1. `$a4f0`/`$a534` -- an inactive slot is not touched at all. That is the
///    "dwell": see [`crate::DiscSlot::active`].
/// 2. `$a546` -- if a hook is installed, steer `vel_x` toward its X aim point
///    and, for the two hooks that do not `rts` early, `vel_y` toward its Y aim
///    point. [`aim_for`] has the table.
/// 3. `$a552`/`$a556`/`$a55a` -- integrate all three coordinates.
/// 4. `$a58e`..`$a5fe` -- four bounds. Each **clears the hook**, negates the
///    velocity that carried the disc into it, and clamps the coordinate:
///    `world_x` against [`X_MIN`]/[`X_MAX`] flipping `vel_x`, `world_z` against
///    [`Z_NEAR`]/[`Z_FAR`] flipping `dir_kind`.
/// 5. `$a640` -- `vel_y` decays one step toward zero.
///
/// Two more ST behaviours live inside the wall bounds themselves, both now
/// modelled (Part 12: discr-ovl.8, discr-ovl.3, discr-st8):
///
/// * **the near wall** (`$a612`/`$a618`/`$a624`) additionally forces
///   `dir_kind` to [`SERVE_DIR_KIND`] and, per `disc.aim`, either calls the
///   near grid's damage routine (`$a24c`, [`disc_cell`] + [`impact`]) or
///   takes the transfer arm, which moves the four possession counters
///   ([`crate::round::transfer_at_near_wall`], discr-st8) and only negates
///   `dir_kind`, matching what `$a602`'s unconditional `neg.w` already does
///   before the owner test overwrites it.
/// * **the far wall** (`$a5d0`/`$a5d6`/`$a5e2`) is the mirror: forces
///   [`FAR_WALL_DIR_KIND`], damages the far grid for the *other* value of
///   `disc.aim` (`$9f5e`, the *same* [`disc_cell`] against `tiles_far`,
///   discr-ovl.3), and its transfer arm moves the counters the other way
///   ([`crate::round::transfer_at_far_wall`]). The polarity is
///   real-player-consistent since discr-ovl.8's flip (raw owner 0 is player
///   2's disc, 0xFF player 1's -- `reports/part12-owner.md`), so the two
///   walls' owner tests are opposites of each other, not independently
///   chosen. In the ST both transfer arms are additionally gated on
///   `$6ca0.b != 1` (the game-mode byte: training gates the transfer off,
///   [`MatchRecord::mode`], `tests/fixtures/match_hits.ndjson`). The far wall's
///   damage arm and its collapse are recorded in `tests/fixtures/farhit.ndjson`
///   (a poked seed, see its provenance).
///
/// * the two hit tests at `$a652`/`$a656` are what install hooks and retire
///   discs. Hook installation is decoded and modelled --
///   [`crate::player::anticipate`], bd discr-ovl.1 CLOSED. Retirement is not:
///   `// UNKNOWN: see bd discr-0fm`.
///
/// Because a bound clears the hook and the hit tests then re-install one within
/// the same ST frame, [`DiscSlot::hook`] at the sampling point is what the hit
/// tests decided, not what the bound left. A replay therefore has to reseed it
/// each tick, exactly as it reseeds `state_index` -- but `anticipate` is what
/// computes the reseeded value now, not the trace.
// One argument per ST table the disc loop touches.
#[allow(clippy::too_many_arguments)]
pub fn step(
    disc: &mut DiscSlot,
    slot: usize,
    players: &mut [Player; 2],
    tiles: &mut [Tile; TILE_CELLS],
    collapse: &mut [Option<tile::Collapse>; tile::COLLAPSE_SLOTS],
    tiles_far: &mut [Tile; TILE_CELLS],
    collapse_far: &mut [Option<tile::Collapse>; tile::COLLAPSE_SLOTS],
    record: &mut MatchRecord,
    bonus: &mut Bonus,
    events: &mut Vec<Event>,
) -> Strike {
    // $a4f8: what this disc leaves against the walls ($a6be, $a3ba).
    let mut strike = Strike::default();
    // $a4f0 tst.b ($10,a5) beq / $a534 tst.b bpl: a slot the ST is not
    // simulating is not touched -- no integration, no decay, nothing. This is
    // the whole of the "dwell". // UNKNOWN (what retires it): see bd discr-0fm.
    if !disc.simulated() {
        return strike;
    }

    // $10fd8/$c826 read the coordinate the disc is LEAVING as well as the one
    // it is arriving at, so keep it.
    let z_before = disc.world_z;
    // d4 at $a6ba: a bound was met, and no tile took the disc.
    let (mut bounded, mut taken) = (false, false);

    // $a546-$a550: the hook, before the integrate.
    let (aim_x, aim_y) = aim_for(disc.hook, &*players);
    if let Some(target) = aim_x {
        disc.vel_x = steer(disc.vel_x, disc.world_x, target);
    }
    if let Some(target) = aim_y {
        disc.vel_y = steer_y(disc.vel_y, disc.world_y, target);
    }

    // $a55e-$a578: the owner branch. For one owner value the disc is retired
    // outright when the OTHER player is out -- `$a564 tst.b $6d2d; bne $a570`
    // then `addq.b #4,($10,a5)` and `subq.w #1,$6d8a`. That is what ends a
    // round: every disc in play is taken off the board.
    //
    // `disc.aim` is real-player-consistent as of discr-ovl.8 (Part 12), so the
    // holder is simply the player `disc.aim` names -- `PlayerId::index()`,
    // the same mapping every other PlayerId use in the crate goes through.
    // Before the flip this line inverted the index by hand (`if aim == One
    // {1} else {0}`) to land on the real holder despite `aim`'s internal
    // convention disagreeing with it elsewhere; the coordinated flip is what
    // let the hand inversion go.
    {
        let holder = disc.aim.index();
        if players[holder].round_over || players[holder].down {
            disc.active = disc.active.wrapping_add(ACTIVE_RETIRE_STEP);
            players[holder].discs_out = players[holder].discs_out.saturating_sub(1);
        }
    }

    // $a5a0/$a5b4: a side wall's mark is at the depth this step reaches.
    let side = (Wall::Side, disc.world_z.saturating_add(disc.dir_kind));

    // $a552: d0 = world_x + vel_x, then $a58e/$a5a6 bound it. Both bounds do
    // the same three things: clear the hook, negate vel_x, clamp.
    match disc.world_x.saturating_add(disc.vel_x) {
        next if next > X_MAX => {
            bounded = true;
            disc.hook = SteerHook::None;
            disc.vel_x = disc.vel_x.wrapping_neg();
            disc.world_x = X_MAX;
            strike.mark = Some(side);
        }
        next if next < X_MIN => {
            bounded = true;
            disc.hook = SteerHook::None;
            disc.vel_x = disc.vel_x.wrapping_neg();
            disc.world_x = X_MIN;
            strike.mark = Some(side);
        }
        next => disc.world_x = next,
    }
    let disc_x_after = disc.world_x;

    // $a556: add.w ($08,a5),d1. Unconditional, no bound of its own.
    disc.world_y = disc.world_y.saturating_add(disc.vel_y);

    // $a55a: d2 = world_z + dir_kind, then $a5ba/$a5fe bound it. The magnitude
    // of dir_kind is the step and its sign the direction, so the return leg
    // (-3) comes back three times faster than the outbound (+1) goes out.
    match disc.world_z.saturating_add(disc.dir_kind) {
        next if next > Z_FAR => {
            bounded = true;
            disc.hook = SteerHook::None;
            disc.world_z = Z_FAR;
            // $a5ca: the far wall's mark, unless a tile takes the hit.
            strike.mark = Some((Wall::Far, Z_FAR));
            if disc.aim == PlayerId::One {
                // $a5d6: owner arriving non-zero (real player 1's disc, per
                // discr-ovl.8's settled polarity) forces dir_kind to
                // FAR_WALL_DIR_KIND -- NOT the neg.w, for the same
                // multi-bounce reason $a618 isn't either -- and calls the far
                // grid's damage routine $9f5e, which is $a24c
                // instruction-for-instruction against tiles_far (bd
                // discr-ovl.3). A destroy claims a far collapse slot
                // ($a13a-$a164): tests/fixtures/farhit.ndjson.
                disc.dir_kind = FAR_WALL_DIR_KIND;
                let cell = disc_cell(disc.world_x, disc.world_y);
                // $9f76-$9f88: D4 becomes the cell's type, and -1 once a tile
                // was there. **ST bug**: a mark left on a destroyed cell
                // leaves 0, so that mark is drawn with the near wall's layer.
                let tile = tiles_far[cell];
                if tile.walkable() {
                    strike.mark = None;
                } else if tile.hp & bonus::MARK != 0 {
                    strike.mark = Some((Wall::Far, 0));
                }
                // $a0b4: a destroyed far tile is player 1's point; a marked
                // one is claimed.
                taken = bonus::wall_strike(
                    bonus,
                    PlayerId::One,
                    disc,
                    cell,
                    tiles_far,
                    collapse_far,
                    record,
                    events,
                );
                // $a0c0: a tile that was there flashes, or breaks.
                if tile.walkable() {
                    strike.tile = Some((cell as u8, tile, tiles_far[cell]));
                }
            } else {
                // $a5e2-$a5fa: owner arriving at 0 (real player 2's disc)
                // transfers possession instead: the four counters move from
                // player 2's ledger to player 1's
                // (crate::round::transfer_at_far_wall, discr-st8;
                // p1_walk.ndjson frame 220 exercises this live). The neg.w
                // from $a5c0 stands. $a5e2 cmpi.b #$1,$6ca0: in training
                // neither the owner nor the ledgers move.
                if record.mode != Mode::Training {
                    // $a5ea: st ($11,a5) -- the disc is player 1's now.
                    disc.aim = PlayerId::One;
                    crate::round::transfer_at_far_wall(players);
                }
                disc.dir_kind = disc.dir_kind.wrapping_neg();
            }
        }
        next if next < Z_NEAR => {
            bounded = true;
            disc.hook = SteerHook::None;
            disc.world_z = Z_NEAR;
            // $a60c.
            strike.mark = Some((Wall::Near, 0));
            if disc.aim == PlayerId::Two {
                // $a618: owner arriving at 0 (real player 2's disc) forces
                // dir_kind to +1 -- NOT the neg.w, which would give +3 off
                // the -3 return leg -- and then calls the near grid's damage
                // routine $a24c. tile_damage.ndjson f70 is exactly this:
                // dir_kind -3 -> +1 and cell 6 destroyed on the same frame.
                disc.dir_kind = SERVE_DIR_KIND;
                let cell = disc_cell(disc.world_x, disc.world_y);
                // $a3ba: a tile there flashes the near wall instead.
                if tiles[cell].walkable() {
                    strike.mark = None;
                    strike.near_hit = Some((cell as u8, tiles[cell].tile_type));
                }
                // $a382: a destroyed near tile is player 2's point; a marked
                // one is claimed.
                taken = bonus::wall_strike(
                    bonus,
                    PlayerId::Two,
                    disc,
                    cell,
                    tiles,
                    collapse,
                    record,
                    events,
                );
            } else {
                // $a624-$a63c: the other owner value transfers possession
                // instead, the exact mirror of the far wall's transfer:
                // owner := 0, possession moves from player 1's own ledger
                // back to player 2's (discr-st8, reports/part12-round.md).
                // The neg.w from $a602 stands. $a624: skipped in training,
                // as at the far wall.
                if record.mode != Mode::Training {
                    // $a62c: clr.b ($11,a5) -- and player 2's again.
                    disc.aim = PlayerId::Two;
                    crate::round::transfer_at_near_wall(players);
                }
                disc.dir_kind = disc.dir_kind.wrapping_neg();
            }
        }
        next => disc.world_z = next,
    }

    // $a640-$a650: vel_y bleeds one step toward zero, AFTER the integration.
    // This is why vel_y reads 0 at every sampling point while world_y moves.
    disc.vel_y -= disc.vel_y.signum();

    // $a652: player 1's hit test, still before the write-back at $a65e, which
    // is why it can move the disc back to where it struck. Its anticipation
    // tail ($112f4) is modelled too now, and it reads player 1's OWN bank at
    // $7616 -- the near one -- where player 2's reads $7596.
    // A shield turning the disc back shows as a flip with the player still in
    // a shield state: a body hit that flips it also knocks them out of it.
    let (owner, kind) = (disc.aim, disc.dir_kind);
    // A body strike is where the hit tests score, and it spends one use of
    // the thrower's power, shield or not ($1118e-$111bc, $c9c0-$c9f4).
    let score = record.score;
    disc.world_z = crate::powers::hit_with(
        &bonus.held,
        PlayerId::One,
        &mut players[0],
        disc,
        |player, disc| {
            crate::player::hit_test(
                player,
                disc,
                disc_x_after,
                disc.world_y,
                z_before,
                disc.world_z,
                tiles,
                record,
                events,
            )
        },
    );

    shield_block(slot, PlayerId::One, &players[0], kind, disc, events);
    // $110b8-$110c8: player 1's shield took player 2's disc.
    if owner != disc.aim {
        crate::round::transfer_at_far_wall(players);
    }

    // $a656: player 2's hit test $c826. Only its anticipation tail is modelled
    // -- the part that installs the steering hooks and puts player 2 into state
    // 18 or 27. Its strike and racket halves mirror $10fd8's and are not.
    // // UNKNOWN: see bd discr-b6x.
    if record.score != score {
        bonus.held[PlayerId::Two.index()].spend();
    }

    let (owner, kind) = (disc.aim, disc.dir_kind);
    let score = record.score;
    disc.world_z = crate::powers::hit_with(
        &bonus.held,
        PlayerId::Two,
        &mut players[1],
        disc,
        |player, disc| {
            crate::player::p2_hit_test(
                player,
                disc,
                disc_x_after,
                z_before,
                disc.world_z,
                tiles_far,
                record,
                events,
            )
        },
    );
    if record.score != score {
        bonus.held[PlayerId::One.index()].spend();
    }
    shield_block(slot, PlayerId::Two, &players[1], kind, disc, events);
    // $c8fe-$c90a: player 2's shield took player 1's disc, so the possession
    // counters move as they do at the near wall.
    if owner != disc.aim {
        crate::round::transfer_at_near_wall(players);
    }
    // $a65a bsr $9b3e: the mid-court barrier, last, on the depth the hit tests
    // left.
    let kind = disc.dir_kind;
    bonus.deflect(disc, z_before);
    if disc.dir_kind != kind {
        events.push(Event::Sound(Cue::Barrier));
    }
    // $a6ba-$a6e8, after everything else.
    if bounded && !taken {
        events.push(Event::Sound(Cue::Rebound));
    }
    strike
}

/// Serve a disc from `thrower`, who is player `who`, into the first free slot.
/// ST `$c07a`-`$c0fa` (player 2's state 15) and its siblings, then the slot
/// fill at `$a972` / `$a9a2`-`$a9cc`. Player 1's builds are `$10782`-`$10802`
/// and `$a894`: the same, except that the disc starts one row FURTHER
/// (`world_y + 1`), it is owned by player 1 (`st ($11,a1)`), and the single
/// sideways step belongs to kind `+1` instead of `-1`.
///
/// Returns the slot filled, or `None` when all eight are taken.
///
/// The parameter build, which is where every field of a served disc comes from:
///
/// ```text
/// $c07a  d0.high = $6d22 + x_offset      -> +$00 world_x
/// $c084  d0.low  = $0051                 -> +$02 world_y
/// $c088  d1.high = $6d26 - 1             -> +$04 world_z
/// $c0ae  d1.low  = 0, then +/-1 or +/-2  -> +$06 vel_x
/// $c090  d2.high = 0, or -5 if input bit 0  -> +$08 vel_y
/// $c090  d2.low  = $6d8e, or -5 if $6d9a == 2  -> +$0a dir_kind
/// $a9b8  st  ($10,a1)                    -> active
/// $a9bc  clr.b ($11,a1)                  -> owner 0
/// $a9c8  move.l a2,($12,a1)              -> the hook, from $6d4a
/// $a9cc  move.w $6d90,($16,a1)           -> +$16 damage
/// ```
///
/// Two details are easy to get backwards and both are transcribed from the
/// branch, not from intuition:
///
/// * **the sideways step doubles unless the kind is exactly 1**, signed for the
///   thrower: -1 for player 2. `$c0e8 cmp.w #-1,d2; beq $c0f0` *skips* the second `addq`, so the -1 disc gets
///   the single step and every other kind gets two. An earlier note in
///   `docs/disc-notes.md` had this the wrong way round.
/// * `vel_y` and `dir_kind` come out of one register through **two** swaps.
///   Stopping at the first inverts them.
///
/// The `$6d9a == 2` bonus (`$6d1c` for player 1) serves kind 5 instead of the
/// thrower's own: the caller puts it in [`Player::throw_dir_kind`]
/// ([`crate::powers::throw_speed`]). The `match_p2` recordings carry nine such
/// releases by player 2 (`player/replay.rs`).
///
/// The free-slot search is `$a9a2 tst.b ($10,a1); bne next` -- `+$10 == 0`,
/// which is *not* the same test as [`DiscSlot::active`] (bit 7). A retired disc
/// counting down through 3, 2, 1 is neither active nor free, and this crate
/// cannot express that; in both fixtures the count reaches 0 before the slot is
/// reused. `// UNKNOWN: see bd discr-0fm`.
pub fn serve(
    discs: &mut [DiscSlot],
    who: PlayerId,
    thrower: &Player,
    input: Input,
    x_offset: i16,
    step: i16,
    events: &mut Vec<Event>,
) -> Option<usize> {
    // $a894 / $a972: the sample starts before the search for a slot.
    events.push(Event::Sound(Cue::Throw));
    // $a9a2: the first record whose +$10 is zero.
    let slot = discs.iter().position(|d| !d.occupied())?;

    let dir_kind = thrower.throw_dir_kind;

    // $c0ae-$c0f0 / $107b6-$10802: nothing, left or right, and the step is
    // applied twice unless the kind is exactly 1 in the thrower's sign
    // (`cmp.w #$1,d2` for player 1, `#$ffff` for player 2). `step` is 1 for a
    // standing throw and 2 for a running one -- see THROW_STATES.
    let (single, z_step) = match who {
        PlayerId::One => (1, 1),
        PlayerId::Two => (-1, -1),
    };
    let step = if dir_kind == single { step } else { step * 2 };
    let vel_x = if input.dir.has(DirBits::LEFT) {
        -step
    } else if input.dir.has(DirBits::RIGHT) {
        step
    } else {
        0
    };

    // $a9aa: addq.w #$01,$6d8a.
    // (the thrower's count is bumped by the caller, which owns the Player)
    discs[slot] = DiscSlot {
        // $a9b8: st ($10,a1).
        active: ACTIVE_LIVE,
        // Byte +$11 names the owner: `$a9bc clr.b` for player 2's serve,
        // `$a8de st` for player 1's.
        aim: who,
        hook: SteerHook::None,
        world_x: thrower.world_x + x_offset,
        world_y: SERVE_WORLD_Y,
        world_z: thrower.world_y + z_step,
        vel_x,
        // $c0a4/$c0aa: joystick bit 0 is UP.
        vel_y: if input.dir.has(DirBits::UP) { -5 } else { 0 },
        dir_kind,
        damage: thrower.throw_damage,
    };
    events.push(Event::DiscServed { slot });
    Some(slot)
}

/// Emit [`Event::DiscReflected`] if `player`'s hit test turned the disc back
/// with a shield. `kind` is `dir_kind` as the test found it.
fn shield_block(
    slot: usize,
    who: PlayerId,
    player: &Player,
    kind: i16,
    disc: &DiscSlot,
    events: &mut Vec<Event>,
) {
    let shielding = (crate::player::STATE_SHIELD_SWING..=crate::player::STATE_SHIELD_RIGHT)
        .contains(&player.state_index);
    if shielding && disc.dir_kind.is_negative() != kind.is_negative() {
        events.push(Event::DiscReflected { slot, player: who });
    }
}

/// Apply this disc's damage to one floor cell. ST `$a310`:
/// `sub.w ($0016,a5),d6`, inside the disc loop.
///
/// A destroyed cell is skipped entirely -- the guard is on this side of the
/// call, not inside [`tile::damage`]. Returns whether the cell was destroyed:
///
/// ```text
/// $a2ec  tst.w ($00,a0,d5.w)   ; the cell's TYPE word (+$00)
/// $a2f0  beq.w $a3ea           ; type == 0 -> never reaches the damage
/// $a300  tst.w ($00,a0,d5.w)   ; the same test on the other path
/// $a304  beq.w $a3ea
/// ```
///
/// Which cell a flying disc strikes is not decoded (`d5`), so the caller names
/// it. `// UNKNOWN: see bd discr-5w5`.
///
/// No held power is applied here: a disc in play goes through
/// [`crate::bonus::wall_strike`].
pub fn impact(
    disc: &DiscSlot,
    cell: usize,
    tiles: &mut [Tile; TILE_CELLS],
    collapse: &mut [Option<tile::Collapse>; tile::COLLAPSE_SLOTS],
    events: &mut Vec<Event>,
) -> bool {
    // $a2ec/$a2f0: type == 0 skips the whole damage path.
    if !tiles[cell].walkable() {
        return false;
    }
    tile::damage(tiles, cell, disc.damage, collapse, events)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Player 2 is parked in a non-idle state on purpose: `$cb2c`'s first gate
    /// is `tst.b $6d2e; bne`, so a player 2 that is doing something cannot
    /// start tracking a disc, and these tests are about the disc loop rather
    /// than about player 2's anticipation. Its real depth and reach are here
    /// too so nothing depends on the defaults.
    fn players_at(x1: i16, x2: i16) -> [Player; 2] {
        [
            Player {
                world_x: x1,
                ..Player::default()
            },
            Player {
                world_x: x2,
                world_y: 54,
                reach: 26,
                state_index: crate::player::STATE_REACH,
                ..Player::default()
            },
        ]
    }

    fn flying(world_x: i16, world_y: i16) -> DiscSlot {
        DiscSlot {
            // $a9b8: st ($10,a1).
            active: ACTIVE_LIVE,
            world_x,
            world_y,
            dir_kind: SERVE_DIR_KIND,
            ..DiscSlot::default()
        }
    }

    /// $a552/$a55a with no hook installed: world_x integrates by vel_x and
    /// world_z by dir_kind, and nothing else touches either. golden.ndjson
    /// frames 6-10 are this, at vel_x -2.
    #[test]
    fn world_x_integrates_by_vel_x_while_z_advances() {
        let mut players = players_at(117, 63);
        let mut disc = DiscSlot {
            vel_x: 2,
            ..flying(10, aim_y())
        };
        assert_eq!(disc.hook, SteerHook::None, "no hook, so no steering");
        let mut tiles = [Tile::default(); TILE_CELLS];
        let mut events = Vec::new();

        let mut clamped = false;
        for _ in 0..Z_FAR {
            let (prev_x, prev_z) = (disc.world_x, disc.world_z);
            step(
                &mut disc,
                0,
                &mut players,
                &mut tiles,
                &mut [None, None, None, None],
                &mut [Tile::default(); TILE_CELLS],
                &mut [None, None, None, None],
                &mut MatchRecord::default(),
                &mut Bonus::default(),
                &mut events,
            );
            assert_eq!(disc.world_z, prev_z + 1, "z advances by dir_kind (+1)");
            if disc.world_x == X_MAX {
                // $a58e: the only frame that does not integrate cleanly.
                assert_eq!(disc.vel_x, -2, "the ceiling negates vel_x");
                clamped = true;
            } else {
                assert_eq!(disc.world_x - prev_x, disc.vel_x, "{disc:?}");
            }
        }
        // 10 + 2*79 would be 168, so $a58e's ceiling is reached and bounces.
        assert!(clamped, "the run should reach the $9b ceiling");
        assert_eq!(disc.world_z, Z_FAR);
    }

    /// The "dwell" is `disc+$10` losing bit 7, not a `world_z` phase.
    /// golden.ndjson frames 124-126: `act` goes 255 -> 2 -> 1 -> 0 with
    /// world_z stuck at 54 -- nowhere near [`Z_FAR`] -- and the record then
    /// never moves again. So an inactive slot is simply not stepped, and
    /// nothing in this crate reactivates it (bd discr-0fm).
    #[test]
    fn the_dwell_is_an_inactive_slot_not_a_z_phase() {
        let mut players = players_at(117, 63);
        let frozen = DiscSlot {
            active: 0,
            vel_x: 2,
            world_z: 54,
            hook: SteerHook::AtP2Deep,
            ..flying(40, 83)
        };
        let mut disc = frozen;
        let mut tiles = [Tile::default(); TILE_CELLS];
        let mut events = Vec::new();

        for _ in 0..64 {
            step(
                &mut disc,
                0,
                &mut players,
                &mut tiles,
                &mut [None, None, None, None],
                &mut [Tile::default(); TILE_CELLS],
                &mut [None, None, None, None],
                &mut MatchRecord::default(),
                &mut Bonus::default(),
                &mut events,
            );
            assert_eq!(disc, frozen, "an inactive record is not touched at all");
        }
        assert!(
            disc.world_z < Z_FAR,
            "and it froze well short of the z bound"
        );
    }

    /// tile_damage.ndjson f53 -> f71: the return leg steps -3 a frame and
    /// $a5fe clamps at Z_NEAR while negating dir_kind. Disc 1 repeats the near
    /// turn at f208.
    #[test]
    fn the_return_leg_steps_three_and_the_near_bound_turns_it_outbound() {
        let mut players = players_at(117, 57);
        let mut disc = DiscSlot {
            world_z: 53,
            dir_kind: RETURN_DIR_KIND,
            // Real player 2's disc (raw owner 0, discr-ovl.8's polarity) --
            // the near wall's force-and-damage arm, not the transfer one.
            aim: PlayerId::Two,
            ..flying(48, 81)
        };
        let mut tiles = [Tile::default(); TILE_CELLS];
        let mut events = Vec::new();

        for expected_z in [
            50, 47, 44, 41, 38, 35, 32, 29, 26, 23, 20, 17, 14, 11, 8, 5, 2,
        ] {
            step(
                &mut disc,
                0,
                &mut players,
                &mut tiles,
                &mut [None, None, None, None],
                &mut [Tile::default(); TILE_CELLS],
                &mut [None, None, None, None],
                &mut MatchRecord::default(),
                &mut Bonus::default(),
                &mut events,
            );
            assert_eq!((disc.world_z, disc.dir_kind), (expected_z, RETURN_DIR_KIND));
        }

        // f70: 2 - 3 would be -1, so $a5fe clamps -- and $a618 writes +1
        // outright rather than letting the neg.w stand, which off a -3 return
        // leg would have given +3.
        step(
            &mut disc,
            0,
            &mut players,
            &mut tiles,
            &mut [None, None, None, None],
            &mut [Tile::default(); TILE_CELLS],
            &mut [None, None, None, None],
            &mut MatchRecord::default(),
            &mut Bonus::default(),
            &mut events,
        );
        assert_eq!((disc.world_z, disc.dir_kind), (Z_NEAR, SERVE_DIR_KIND));
    }

    /// tile_damage.ndjson f0 -> f11, the descent to the near bound: the aim
    /// (p2 X 63 - $13 = 44) is above the disc the whole way down, so $a722
    /// would raise vel_x on every frame -- and the ST holds it at -2 until the
    /// floor flips it. The bound governs, not the steering.
    ///
    /// MODELLED, not mirrored: `vel_x < 0` is the exemption's shape here, not
    /// the ST's condition -- see step() and bd discr-217.
    #[test]
    fn the_near_bound_governs_the_descent() {
        let mut players = players_at(117, 63);
        assert_eq!(aim_x(&players, PlayerId::Two), 44);

        let mut disc = DiscSlot {
            vel_x: -2,
            world_z: 20,
            ..flying(21, 81)
        };
        let mut tiles = [Tile::default(); TILE_CELLS];
        let mut events = Vec::new();

        for expected_x in [19, 17, 15, 13, 11, 9, 7, 5, 3, 1] {
            step(
                &mut disc,
                0,
                &mut players,
                &mut tiles,
                &mut [None, None, None, None],
                &mut [Tile::default(); TILE_CELLS],
                &mut [None, None, None, None],
                &mut MatchRecord::default(),
                &mut Bonus::default(),
                &mut events,
            );
            assert_eq!((disc.world_x, disc.vel_x), (expected_x, -2), "{disc:?}");
        }

        // f11: the floor clamps and flips, and only then is the disc steered.
        step(
            &mut disc,
            0,
            &mut players,
            &mut tiles,
            &mut [None, None, None, None],
            &mut [Tile::default(); TILE_CELLS],
            &mut [None, None, None, None],
            &mut MatchRecord::default(),
            &mut Bonus::default(),
            &mut events,
        );
        assert_eq!((disc.world_x, disc.vel_x), (0, 2));
    }

    /// $a250/$a25a: the disc's cell is the column table read at `x + 4`, plus 4
    /// for the far row. tile_damage.ndjson f70 destroys cell 6 with the disc at
    /// world (67, 81); f170 and f208 damage cells 7 and 8.
    #[test]
    fn disc_cell_matches_the_observed_impacts() {
        // f70: (67 + 4) / 40 = 1 -> column 2; y 81 > 70 -> +4 = cell 6.
        assert_eq!(disc_cell(67, 81), 6);
        // f208: x 151 -> index 155, still inside the 160-byte table -> cell 8.
        // Reading the table as 152 bytes made this give up, and that is exactly
        // the frame tile_damage.ndjson destroys a cell on.
        assert_eq!(disc_cell(151, 81), 8);
        // The 4-unit offset is real: 36 is already the second column for a
        // disc, where a player at 36 is still in the first.
        assert_eq!(disc_cell(35, 0), 1);
        assert_eq!(disc_cell(36, 0), 2);
        // Rows of four, never the movement code's 9..16.
        for x in X_MIN..=X_MAX {
            let near = disc_cell(x, DISC_FAR_ROW_Y);
            let far = disc_cell(x, DISC_FAR_ROW_Y + 1);
            assert!((1..=4).contains(&near), "x={x} -> {near}");
            assert_eq!(far, near + 4);
        }
        // Outside the arena the table reads 0, as it does for a player.
        assert_eq!(disc_cell(160, 81), 4);
    }

    /// $a5fe/$a618: reaching the near bound damages the cell the disc is over
    /// and forces dir_kind to +1. tile_damage.ndjson f70: disc 0 arrives at
    /// world (67, 81) on a -3 return leg and cell 6 goes (1,1) -> (0,0).
    #[test]
    fn the_near_bound_damages_the_cell_the_disc_is_over() {
        let mut players = players_at(117, 63);
        let mut disc = DiscSlot {
            world_z: 2,
            dir_kind: RETURN_DIR_KIND,
            damage: 3,
            // Real player 2's disc (raw owner 0, discr-ovl.8's polarity) --
            // the near wall's force-and-damage arm, not the transfer one.
            aim: PlayerId::Two,
            ..flying(67, 81)
        };
        let mut tiles = [Tile::default(); TILE_CELLS];
        tiles[6] = Tile {
            tile_type: 1,
            hp: 1,
        };
        let mut events = Vec::new();

        step(
            &mut disc,
            0,
            &mut players,
            &mut tiles,
            &mut [None, None, None, None],
            &mut [Tile::default(); TILE_CELLS],
            &mut [None, None, None, None],
            &mut MatchRecord::default(),
            &mut Bonus::default(),
            &mut events,
        );
        assert_eq!((disc.world_z, disc.dir_kind), (Z_NEAR, SERVE_DIR_KIND));
        assert_eq!(
            tiles[6],
            Tile {
                tile_type: 0,
                hp: 0
            },
            "hp 1 - 3 clamps to 0 and $a354 clears the type"
        );
        assert!(!events.is_empty(), "the impact is reported");
    }

    /// $a5ba/$a5d6: reaching the far bound damages the cell the disc is over
    /// -- in the FAR bank, `tiles_far`, via the *same* [`disc_cell`] formula
    /// -- and forces `dir_kind` to [`FAR_WALL_DIR_KIND`]. The mirror of
    /// [`the_near_bound_damages_the_cell_the_disc_is_over`]; `farhit.ndjson`
    /// is the recording of the same branch.
    #[test]
    fn the_far_bound_damages_the_far_banks_cell_the_disc_is_over() {
        let mut players = players_at(117, 63);
        let mut disc = DiscSlot {
            world_z: 77,
            dir_kind: 3,
            damage: 3,
            // Real player 1's disc (raw owner 0xFF, discr-ovl.8's polarity)
            // -- the far wall's force-and-damage arm, not the transfer one.
            aim: PlayerId::One,
            ..flying(67, 81)
        };
        let mut tiles = [Tile::default(); TILE_CELLS];
        let mut tiles_far = [Tile::default(); TILE_CELLS];
        tiles_far[6] = Tile {
            tile_type: 1,
            hp: 1,
        };
        let mut near_slots = [None, None, None, None];
        let mut far_slots = [None, None, None, None];
        let mut events = Vec::new();

        step(
            &mut disc,
            0,
            &mut players,
            &mut tiles,
            &mut near_slots,
            &mut tiles_far,
            &mut far_slots,
            &mut MatchRecord::default(),
            &mut Bonus::default(),
            &mut events,
        );
        assert_eq!((disc.world_z, disc.dir_kind), (Z_FAR, FAR_WALL_DIR_KIND));
        assert_eq!(
            tiles_far[6],
            Tile {
                tile_type: 0,
                hp: 0
            },
            "hp 1 - 3 clamps to 0 and $a354 clears the type, mirrored onto tiles_far"
        );
        assert_eq!(
            tiles,
            [Tile::default(); TILE_CELLS],
            "the near bank is a separate array and is untouched"
        );
        assert_eq!(
            far_slots[0].map(|c| c.cell),
            Some(6 + tile::WALK_COPY_OFFSET),
            "$a15a claims the far walk copy, in the far pool"
        );
        assert!(near_slots.iter().all(Option::is_none), "no near collapse");
        assert!(!events.is_empty(), "the impact is reported");
    }

    /// golden.ndjson frames 11-28, the two player-2 hooks back to back. This
    /// is the test the old `vel_x >= 0` invention was standing in for.
    ///
    /// Frames 11-21 run under `$a7d8` (aim `63 - 4` = 59, X only): the disc
    /// climbs from the floor at the +2 clamp and `world_y` does **not** move,
    /// because `$a7d8` returns before the vertical block. Frame 22 switches to
    /// `$a816` (aim `63 - $13` = 44, both axes) and `world_y` climbs 81 -> 82
    /// -> 83 on frames 23-24 and then stops dead on the aim point -- which is
    /// the whole of the retracted "vel_y is inert" story.
    #[test]
    fn the_two_player_two_hooks_differ_only_in_the_vertical_axis() {
        let mut players = players_at(117, 63);
        assert_eq!(aim_for(SteerHook::AtP2Wide, &players), (Some(59), None));
        assert_eq!(aim_for(SteerHook::AtP2Deep, &players), (Some(44), Some(83)));

        let mut tiles = [Tile::default(); TILE_CELLS];
        let mut events = Vec::new();

        // f11 -> f21 under $a7d8: x climbs by 2, world_y pinned at 81.
        let mut disc = DiscSlot {
            vel_x: 2,
            world_z: 31,
            hook: SteerHook::AtP2Wide,
            ..flying(0, 81)
        };
        for n in 1..=10 {
            step(
                &mut disc,
                0,
                &mut players,
                &mut tiles,
                &mut [None, None, None, None],
                &mut [Tile::default(); TILE_CELLS],
                &mut [None, None, None, None],
                &mut MatchRecord::default(),
                &mut Bonus::default(),
                &mut events,
            );
            assert_eq!((disc.world_x, disc.vel_x), (2 * n, 2), "{disc:?}");
            assert_eq!((disc.world_y, disc.vel_y), (81, 0), "$a7d8 is X only");
        }

        // f22 -> f24 under $a816: world_y climbs to the aim and stays.
        disc.hook = SteerHook::AtP2Deep;
        for expected_y in [82, 83, 83, 83] {
            step(
                &mut disc,
                0,
                &mut players,
                &mut tiles,
                &mut [None, None, None, None],
                &mut [Tile::default(); TILE_CELLS],
                &mut [None, None, None, None],
                &mut MatchRecord::default(),
                &mut Bonus::default(),
                &mut events,
            );
            assert_eq!(disc.world_y, expected_y, "{disc:?}");
            assert_eq!(disc.vel_y, 0, "$a640 decays vel_y before the sample");
        }
    }

    /// $a722 lands the at-target decay on the same frame as the move it
    /// shortens, because the hook runs before the integrate: f33 has the disc
    /// on the aim point at vel_x 2 and f34 has it one further on at vel_x 1.
    #[test]
    fn step_steers_at_player_two_and_decays_on_the_aim_point() {
        let mut players = players_at(117, 63);
        let mut disc = DiscSlot {
            vel_x: 2,
            world_z: 31,
            hook: SteerHook::AtP2Deep,
            ..flying(44, 83)
        };
        let mut tiles = [Tile::default(); TILE_CELLS];
        let mut events = Vec::new();

        step(
            &mut disc,
            0,
            &mut players,
            &mut tiles,
            &mut [None, None, None, None],
            &mut [Tile::default(); TILE_CELLS],
            &mut [None, None, None, None],
            &mut MatchRecord::default(),
            &mut Bonus::default(),
            &mut events,
        );
        assert_eq!((disc.world_x, disc.vel_x), (45, 1));
    }

    /// tests/fixtures/golden.ndjson frames 10 -> 12: world_x 1 -> 0 -> 2 with
    /// vel_x -2 -> +2. The step to 0 is only -1, so the position clamps, and
    /// the velocity flips on the same frame.
    ///
    /// MODELLED, not mirrored: the trigger is inferred from the fixture; the
    /// ST guard $a600 bpl on d2 is undecoded -- see bd discr-217.
    #[test]
    fn world_x_clamps_at_zero_and_flips_the_velocity() {
        let mut players = players_at(117, 63);
        let mut disc = DiscSlot {
            vel_x: -2,
            ..flying(1, 81)
        };
        let mut tiles = [Tile::default(); TILE_CELLS];
        let mut events = Vec::new();

        step(
            &mut disc,
            0,
            &mut players,
            &mut tiles,
            &mut [None, None, None, None],
            &mut [Tile::default(); TILE_CELLS],
            &mut [None, None, None, None],
            &mut MatchRecord::default(),
            &mut Bonus::default(),
            &mut events,
        );
        assert_eq!((disc.world_x, disc.vel_x), (0, 2), "clamped, then negated");
        // dir_kind rides through untouched: the fixture holds flag = 1.
        assert_eq!(disc.dir_kind, SERVE_DIR_KIND);

        step(
            &mut disc,
            0,
            &mut players,
            &mut tiles,
            &mut [None, None, None, None],
            &mut [Tile::default(); TILE_CELLS],
            &mut [None, None, None, None],
            &mut MatchRecord::default(),
            &mut Bonus::default(),
            &mut events,
        );
        assert_eq!((disc.world_x, disc.vel_x), (2, 2), "and away it goes");
    }

    /// The floor has no mirror. What looked like upper turnarounds at world_x
    /// 45 and 113 were the Z_FAR dwells -- the disc parked, world_x stopped
    /// where it was -- so nothing in the evidence bounds world_x from above
    /// and step() lets it run past both values.
    #[test]
    fn there_is_no_ceiling() {
        // aim 133, above the whole run: the clamp holds vel_x at +2.
        let mut players = players_at(117, 152);
        let mut disc = DiscSlot {
            vel_x: 2,
            ..flying(110, 81)
        };
        let mut tiles = [Tile::default(); TILE_CELLS];
        let mut events = Vec::new();

        for _ in 0..8 {
            step(
                &mut disc,
                0,
                &mut players,
                &mut tiles,
                &mut [None, None, None, None],
                &mut [Tile::default(); TILE_CELLS],
                &mut [None, None, None, None],
                &mut MatchRecord::default(),
                &mut Bonus::default(),
                &mut events,
            );
        }
        assert_eq!((disc.world_x, disc.vel_x), (126, 2));
    }

    /// The other half of the invariant: z frozen => x frozen (17/17).
    #[test]
    fn an_inactive_slot_is_frozen() {
        let mut players = players_at(152, 8);
        let mut disc = DiscSlot {
            active: 0,
            world_x: 40,
            vel_x: 2,
            ..DiscSlot::default()
        };
        let before = disc;
        let mut tiles = [Tile::default(); TILE_CELLS];
        step(
            &mut disc,
            0,
            &mut players,
            &mut tiles,
            &mut [None, None, None, None],
            &mut [Tile::default(); TILE_CELLS],
            &mut [None, None, None, None],
            &mut MatchRecord::default(),
            &mut Bonus::default(),
            &mut Vec::new(),
        );
        assert_eq!(disc, before);
    }

    /// $a722-$a860: cmp.w #$fffe / cmp.w #$0002. Iterating the rule from any
    /// start converges inside the clamp and stays there.
    #[test]
    fn steered_velocity_stays_within_the_clamp() {
        for (mut pos, target) in [(0_i16, 133_i16), (153, -11)] {
            let mut vel = 0;
            for _ in 0..96 {
                vel = steer(vel, pos, target);
                assert!((-VEL_CLAMP..=VEL_CLAMP).contains(&vel), "{vel} @ {pos}");
                pos += vel;
            }
            // It arrives, then hunts within a step or two of the aim point:
            // the +/-1 nudge and the at-target decay cannot settle exactly
            // when the approach is at full speed. That hunt is the rule's,
            // not ours.
            assert!((pos - target).abs() <= VEL_CLAMP, "{pos} vs {target}");
        }
    }

    /// $a728-$a736: at the aim point the velocity unwinds toward zero one
    /// step per frame. That decay is the whole of the damping -- the only
    /// part of the steering rule the ST actually shows.
    #[test]
    fn at_target_the_velocity_decays_toward_zero() {
        assert_eq!(steer(2, 50, 50), 1);
        assert_eq!(steer(1, 50, 50), 0);
        assert_eq!(steer(0, 50, 50), 0);
        assert_eq!(steer(-1, 50, 50), 0);
        assert_eq!(steer(-2, 50, 50), -1);
        // $a724 / $a726: away from target, +/-1 up to the clamp and no further.
        assert_eq!(steer(1, 50, 60), 2);
        assert_eq!(steer(2, 50, 60), 2);
        assert_eq!(steer(-1, 50, 40), -2);
        assert_eq!(steer(-2, 50, 40), -2);
    }

    /// Part 9: vel_y is 0 on all 84 recorded frames and world_y still moves,
    /// so step() must not touch either. What advances world_y is bd discr-tan.
    #[test]
    fn step_leaves_world_y_and_vel_y_alone() {
        assert_eq!(aim_y(), 83);
        let mut players = players_at(117, 8);
        let mut disc = flying(0, 81);
        let mut tiles = [Tile::default(); TILE_CELLS];
        let mut events = Vec::new();

        for _ in 0..96 {
            step(
                &mut disc,
                0,
                &mut players,
                &mut tiles,
                &mut [None, None, None, None],
                &mut [Tile::default(); TILE_CELLS],
                &mut [None, None, None, None],
                &mut MatchRecord::default(),
                &mut Bonus::default(),
                &mut events,
            );
            assert_eq!((disc.world_y, disc.vel_y), (81, 0), "{disc:?}");
        }
    }

    /// $a606: neg.w -- a sign flip that preserves the kind magnitude.
    #[test]
    fn serve_reproduces_the_state_15_throw() {
        let thrower = Player {
            world_x: 57,
            world_y: 54,
            throw_dir_kind: -3,
            throw_damage: 3,
            ..Player::default()
        };
        let mut discs = [DiscSlot::default(); 8];
        let mut events = Vec::new();
        let input = Input {
            dir: DirBits::RIGHT,
            fire_held: false,
        };

        assert_eq!(
            serve(
                &mut discs,
                PlayerId::Two,
                &thrower,
                input,
                -9,
                1,
                &mut events
            ),
            Some(0)
        );
        let d = discs[0];
        assert!(d.simulated());
        assert_eq!((d.world_x, d.world_y, d.world_z), (48, 81, 53));
        assert_eq!((d.vel_x, d.vel_y, d.dir_kind), (2, 0, -3));
        assert_eq!(d.damage, 3, "$a9cc copies the thrower's +$70");
        assert_eq!(
            events,
            [Event::Sound(Cue::Throw), Event::DiscServed { slot: 0 }]
        );
    }

    /// golden.ndjson f75 -> f76: state 16 is the same code with +3 instead of
    /// -9, and it fills slot 1 because slot 0 is still live.
    #[test]
    fn serve_takes_the_first_free_slot_and_state_16_offsets_the_other_way() {
        let thrower = Player {
            world_x: 49,
            world_y: 54,
            throw_dir_kind: -3,
            throw_damage: 3,
            ..Player::default()
        };
        let mut discs = [DiscSlot::default(); 8];
        discs[0].active = ACTIVE_LIVE;
        let mut events = Vec::new();
        let input = Input {
            dir: DirBits::RIGHT,
            fire_held: false,
        };

        assert_eq!(
            serve(
                &mut discs,
                PlayerId::Two,
                &thrower,
                input,
                3,
                1,
                &mut events
            ),
            Some(1)
        );
        assert_eq!(
            (discs[1].world_x, discs[1].world_z, discs[1].vel_x),
            (52, 53, 2)
        );
    }

    /// $c0e8: the second addq is skipped only when dir_kind is exactly -1, so
    /// the -1 disc is the one served with the SINGLE sideways step.
    #[test]
    fn only_dir_kind_minus_one_gets_the_single_sideways_step() {
        let mut events = Vec::new();
        for (dk, expect) in [(-1, 1), (-3, 2), (1, 2), (-5, 2)] {
            let thrower = Player {
                throw_dir_kind: dk,
                ..Player::default()
            };
            let mut discs = [DiscSlot::default(); 8];
            serve(
                &mut discs,
                PlayerId::Two,
                &thrower,
                Input {
                    dir: DirBits::LEFT,
                    fire_held: false,
                },
                0,
                1,
                &mut events,
            );
            assert_eq!(discs[0].vel_x, -expect, "dir_kind {dk}");
        }
    }

    /// $c0a4/$c0aa: joystick bit 0 (up) serves vel_y -5 instead of 0.
    #[test]
    fn up_serves_a_negative_vel_y() {
        let thrower = Player {
            throw_dir_kind: -3,
            ..Player::default()
        };
        let mut discs = [DiscSlot::default(); 8];
        serve(
            &mut discs,
            PlayerId::Two,
            &thrower,
            Input {
                dir: DirBits::UP,
                fire_held: false,
            },
            0,
            1,
            &mut events_vec(),
        );
        assert_eq!(discs[0].vel_y, -5);
    }

    fn events_vec() -> Vec<Event> {
        Vec::new()
    }

    /// $a2ec/$a2f0: a hit on a destroyed cell (type 0) never reaches the
    /// damage path, so no second TileDestroyed event is emitted.
    #[test]
    fn impact_skips_a_destroyed_cell() {
        let mut tiles = [Tile::default(); TILE_CELLS];
        tiles[9] = Tile {
            tile_type: 0,
            hp: 0,
        };
        let mut disc = flying(80, aim_y());
        disc.damage = 3;
        let mut events = Vec::new();
        impact(
            &disc,
            9,
            &mut tiles,
            &mut [None, None, None, None],
            &mut events,
        );
        assert_eq!(tiles[9], Tile::default());
        assert!(events.is_empty());
    }
}
