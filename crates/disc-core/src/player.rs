//! Player movement and state dispatch. Owned by bead `discr-40e` (I2).
//!
//! ST `$f5d0` reads `player+$0e` (`$6cae`) and jumps through the 32-entry
//! table at `$10e2c`. Only two entries are implemented here, because only two
//! have known *behaviour*: 1 = walk left (`$f5e2`) and 2 = walk right
//! (`$f7f6`). Every other entry is an opaque pass-through -- see
//! `bd discr-75o` (handler addresses known, behaviour not) and `bd discr-rf9`
//! (states 16 and 17, never observed in Hatari at all).
//!
//! ```text
//! $f5d0  player state dispatch (jump table at $10e2c)
//! $f5e2  state 1 -- walk left    $f60e sub.w #$0018,d0   $f658 subq.w #3,$6ca2
//! $f7f6  state 2 -- walk right   $f822 add.w #$0018,d0   $f86c addq.w #3,$6ca2
//! $f638  lea.l $7616,a1 / lsl.w #3,d0 / tst.w ($00,a1,d0.w)  -- walkability gate
//! $f65c  lea.l $7bfe,a1          -- column table, indexed by world X 8..152
//! $f836  addq.w #$08,d0          -- cell = column + 8
//! $f838  cmp.w #$000e,$6ca6      -- Y > 14 selects the far row
//! $f842  addq.w #$04,d0          -- ... which adds 4 to the cell
//! ```
//!
//! Fire is a latch. The walk and depth handlers `bclr #7,(a0)` it when there is
//! no disc to throw, which [`step_on`] reports as [`Event::FireUsed`] so that
//! the controller's byte ([`crate::FireLatch`]) loses it too.
//!
//! # The state machine (Part 10)
//!
//! `$f104` is player 1's control routine and its first instruction is the whole
//! architecture: `tst.b $6cae; bne $f5d0`. **State 0 is not a table entry** --
//! entry 0 of `$10e2c` is a null pointer -- it is the code that follows, the
//! idle path. Every other state dispatches.
//!
//! Every handler ends in the same animation tail, `$f1c4`:
//!
//! ```text
//! $f1c4  a1 = $6cda            ; the animation sequence cursor
//! $f1c8  a1 = (a1)             ; -> this cell's frame block
//! $f1ca  copy 20 bytes of it into $6ce4, $6cd6, $6cb6, $6cba, $6cbc, ...
//! $f1ee  subq.w #1,$6ce2       ; frames left on this cell
//! $f1f2  bne $f1fc
//! $f1f4  addq.l #6,a1          ; expired -> next cell, 6 bytes on
//! $f1f6  $6ce2 = (4,a1)        ; reload its hold count
//! $f1fc  tst.l (a1) ; bne out  ; a zero longword terminates the sequence
//! $f202  ... the sequence ENDED: load the next one and change state
//! ```
//!
//! So an animation sequence is a list of 6-byte cells -- a 4-byte pointer and a
//! 2-byte hold count -- ending in a zero longword, and **running off the end is
//! what changes state**. `$f1c4`'s own ending goes to state 0; state 20's copy
//! of the tail (`$1099a`) goes to `$6caa`, the pending state.
//!
//! That makes the observed `0 -> 20 -> 20 -> 20 -> 1` exactly reproducible.
//! Pressing Left from idle (`$f260`) writes `$6caa = 1`, loads the sequence at
//! `$2f7e` -- **one cell, hold 4, then the terminator** -- sets `$6cae = $14`
//! and falls into the tail in the same tick, so the count is already 3 when the
//! frame is sampled. Three more handler runs take it to 0, the cursor hits the
//! terminator, and `$6caa` becomes the state.
//!
//! `$6cba` is a per-frame X delta lifted out of the animation frame block and
//! applied by the idle path at `$f118` (`$6ca2 += $6cba`), so some movement is
//! animation-driven. The walk states do their own `subq.w #3` instead. Only the
//! turn transient's sequence is modelled here; the frame blocks live in data
//! this crate does not carry. `// UNKNOWN: see bd discr-75o`.

use crate::{
    Cue, DirBits, DiscSlot, Event, FACING_LEFT, FACING_RIGHT, FAR_ROW_Y, GRID_CELL_BASE,
    GRID_CELL_FAR_ROW, Input, MatchRecord, Player, PlayerId, SteerHook, TILE_CELLS,
    TILE_TYPE_DESTROYED, Tile, WALK_STEP, WALK_X_MAX, WALK_X_MIN,
};

mod depth;
mod offense;
mod opponent;
#[cfg(test)]
mod replay;
pub use depth::{STATE_DIAG_DOWN, STATE_DIAG_UP, STATE_EDGE_DOWN, STATE_EDGE_UP};
pub use opponent::seq;
mod shield;
pub use shield::{
    STATE_SHIELD_LEFT, STATE_SHIELD_RIGHT, STATE_SHIELD_SWING, STATE_SHIELD_UP, shield_swing,
    shield_watch,
};

/// The transient state a player passes through when starting or stopping a
/// walk. ST `$10e2c` entry 20 = `$1094a`.
pub const STATE_TURN: u8 = 0x14;

/// ST state 1: walk left (`$f5e2`). Also the value `$6ca9` takes while it runs.
pub const STATE_WALK_LEFT: u8 = 1;

/// ST state 2: walk right (`$f7f6`).
pub const STATE_WALK_RIGHT: u8 = 2;

/// ST state 0: idle, handled inline in `$f104` rather than through the table.
pub const STATE_IDLE: u8 = 0;

/// How far a knocked-down player travels before it stops. Player 1 sinks
/// (`$1056a cmpi.w #$02,$6ca6; ble`, then `subq.w #1`); player 2 does the same
/// thing with both signs flipped (`$be6a cmpi.w #$45,$6d26; bge`, then
/// `addq.w #1`). Part 11i.
pub const STRUCK_Y_FLOOR: i16 = 2;
/// Player 2's bound for the same move. ST `$be6a`.
pub const STRUCK_Y_CEILING_P2: i16 = 0x45;
/// Where a rising player stops: `$10592 cmpi.w #$19,$6ca6; bge` for player 1,
/// `$be90 cmpi.w #$32,$6d26; ble` for player 2.
pub const RISE_Y_CEILING: i16 = 0x19;
/// Player 2's bound for the rise. ST `$be90`.
pub const RISE_Y_FLOOR_P2: i16 = 0x32;

/// ST state 11: knocked down and sinking (`$10554`).
pub const STATE_STRUCK_DOWN: u8 = 0x0b;

/// ST state 12: knocked down and rising (`$1057c`).
pub const STATE_STRUCK_UP: u8 = 0x0c;

/// ST state 23: out of energy (`$10a72`). Terminal -- nothing leaves it.
pub const STATE_DEAD: u8 = 0x17;

/// ST state 26: the winner's end sequence (`$10c38` / `$c52c`). Terminal.
pub const STATE_WON: u8 = 0x1a;

/// ST state 13: stumbling at an edge on the way left (`$105f4` / `$bef0`).
pub const STATE_STUMBLE_LEFT: u8 = 0x0d;

/// ST state 14: the same on the way right (`$106b2` / `$bfac`).
pub const STATE_STUMBLE_RIGHT: u8 = 0x0e;

/// How far a stumble that turns into a fall carries the player over the edge
/// (`$10646 subq.w #2`, `$10704 addq.w #2`).
pub const STUMBLE_FALL_STEP: i16 = 2;

/// ST state 31: falling through a hole (`$10dda` / `$c69a`). Terminal.
pub const STATE_FALLING: u8 = 0x1f;

/// ST state 5: holding UP from a standing start, moving away from the near
/// side of the arena in rows (`$fb6e` for player 1, `$b550` for player 2,
/// which this crate only animates).
pub const STATE_UP: u8 = 5;

/// ST state 6: holding DOWN from a standing start (`$fe32` for player 1,
/// `$b7f6` for player 2). See [`STATE_UP`].
pub const STATE_DOWN: u8 = 6;

/// The lowest row state 6 moves player 1 to. ST `$fe7a cmpi.w #$2`.
pub const DEPTH_ROW_MIN: i16 = 2;

/// The highest row state 5 moves player 1 to. ST `$fbb6 cmpi.w #$19`.
pub const DEPTH_ROW_MAX: i16 = 0x19;

/// The value [`Player::anim_shown`] takes on entering a sequence.
///
/// ST: `$6ce4` still holds the *previous* sequence's frame block, so the
/// `cmp.l $6ce4,D0` a handler opens with can never match on the entry frame.
/// 255 is out of range for any sequence this crate carries.
pub const NO_CELL: u8 = 0xff;

/// One animation sequence, identified by the ST address a handler `lea`s.
///
/// A handler does not always load the *start* of a table: `$c1d4 lea $45f0,a1`
/// picks a cell partway into the block at `$45ea`, and the sequence then runs
/// forward from there to the same zero terminator. So a sequence is identified
/// by its **starting cursor**, which is what [`Player::anim_base`] holds, and
/// the holds and frames recorded here are the ones from that cursor on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Anim {
    /// The ST address the handler loads into `$6cda` / `$6d5a`.
    pub start: u32,
    /// The hold count of each cell from there to the terminator.
    pub holds: &'static [u16],
    /// The authored `x_delta`/`hit_box` pair `$f1ca` copies out of each cell's
    /// frame block, same length and order as `holds`.
    pub frames: &'static [Frame],
}

/// The two fields of a cell's frame block this crate carries: `player+$1a`
/// (`x_delta`) and `player+$1c`..`+$22` (`hit_box`), both read out of the
/// pointer a cell's own first four bytes hold.
///
/// `$f1ca`'s 20-byte copy is `a1 = (cursor)` -- the cell's frame-pointer word
/// dereferenced -- then ten bytes of sprite/graphics data this crate does not
/// carry, then these two fields, in this order, at frame-block offsets `$0a`
/// (`x_delta`, one word) and `$0c`-`$13` (`hit_box`, four words): confirmed by
/// reading every sequence below out of `discram.bin` and finding the holds
/// already recorded here (Part 10h, transcribed by hand) fall out exactly,
/// and the one measured value Part 10d named -- standing hit box `[-3, 11,
/// -20, 18]` -- at cell 0 of both idle tables.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Frame {
    /// `player+$1a`. Zero on every cell but one per throw/intercept-recovery
    /// sequence, where it is the sole reason a standing player's `world_x`
    /// moves (Part 10i/10j).
    pub x_delta: i16,
    /// `player+$1c`..`+$22`, in that order.
    pub hit_box: [i16; 4],
}

macro_rules! anims {
    ($($name:ident = $addr:literal, $holds:expr, $frames:expr, $doc:literal;)*) => {
        $(
            #[doc = $doc]
            pub const $name: Anim = Anim { start: $addr, holds: &$holds, frames: &$frames };
        )*
        /// Every sequence transcribed so far, for [`anim_for`].
        pub const ANIMS: &[Anim] = &[$($name),*];
    };
}

// The frame-block data below is read directly out of `discram.bin` at the
// pointer each cell's own first four bytes hold (Part 12, `docs/disc-notes.md`
// "The animation tables" / "$f1ca copies 20 bytes"). One array per sequence,
// same order and length as its `holds`; the doc comment on each `anims!` entry
// names the ST addresses the pointers came from.

// ANIM_P1_IDLE ($2c78): frame blocks at $16ce, $16b8, $16a2, $16b8, $16ce,
// $16b8, $16a2, $16b8, $16ce, $16e4, $16fa, $16e4, $16ce, $16e4, $16fa, $16e4.
const FRAMES_P1_IDLE: [Frame; 16] = [
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
];

// ANIM_TURN ($2f7e): frame block at $28da.
const FRAMES_TURN: [Frame; 1] = [Frame {
    x_delta: 0,
    hit_box: [-3, 11, -20, 18],
}];

// ANIM_STRUCK_DOWN ($2d50): frame blocks at $202c, $2042.
const FRAMES_STRUCK_DOWN: [Frame; 2] = [
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-6, 11, -18, 16],
    },
];

// ANIM_STRUCK_UP ($2d60): frame blocks at $2058, $206e.
const FRAMES_STRUCK_UP: [Frame; 2] = [
    Frame {
        x_delta: 0,
        hit_box: [-7, 11, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -15, 13],
    },
];

// ANIM_DEAD ($2d70): frame blocks at $2084, $209a, $20b0, $20c6, $20dc, $20f2,
// $20dc, $20c6, $20dc, $20f2, $2108, $211e, $2134, $214a, $2160, $2176.
const FRAMES_DEAD: [Frame; 16] = [
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -14, 12],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -11, 10],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -11, 9],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -11, 9],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -11, 9],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -11, 9],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -11, 9],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -11, 9],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -11, 9],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -11, 9],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -13, 12],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -13, 12],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -16, 14],
    },
    Frame {
        x_delta: 0,
        hit_box: [-2, 5, -14, 12],
    },
    Frame {
        x_delta: 0,
        hit_box: [-1, 5, -13, 12],
    },
    Frame {
        x_delta: 0,
        hit_box: [0, 5, -11, 9],
    },
];

// ANIM_P1_TURN_RIGHT ($2f74): frame block at $28c4.
const FRAMES_P1_TURN_RIGHT: [Frame; 1] = [Frame {
    x_delta: 0,
    hit_box: [-4, 11, -20, 18],
}];

// ANIM_P1_WALK_RIGHT ($2936): frame blocks at $1710, $1726, $173c, $1752,
// $1768, $177e.
const FRAMES_P1_WALK_RIGHT: [Frame; 6] = [
    Frame {
        x_delta: 0,
        hit_box: [-5, 11, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 11, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-5, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-9, 11, -20, 17],
    },
];

// ANIM_P1_WALK_LEFT ($2a8a): frame blocks at $1794, $17aa, $17c0, $17d6,
// $17ec, $1802.
const FRAMES_P1_WALK_LEFT: [Frame; 6] = [
    Frame {
        x_delta: 0,
        hit_box: [0, 11, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-1, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-2, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 17],
    },
];

// ANIM_P2_IDLE ($468c): frame blocks at $30e2, $30cc, $30b6, $30cc, $30e2,
// $30cc, $30b6, $30cc, $30e2, $30f8, $310e, $30f8, $30e2, $30f8, $310e, $30f8.
// ANIM_P1_UP ($2b0e): state 5. The hit boxes equal `ANIM_P2_UP`'s.
const FRAMES_P1_UP: [Frame; 6] = [
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 18],
    },
];

// ANIM_P1_DOWN ($2b86): state 6. The frame blocks of `ANIM_P1_UP`, reversed.
const FRAMES_P1_DOWN: [Frame; 6] = [
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 18],
    },
];

const FRAMES_P2_IDLE: [Frame; 16] = [
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
];

// ANIM_INTERCEPT ($4612): frame blocks at $42ee, $3f7e, $3f94, $3faa.
const FRAMES_INTERCEPT: [Frame; 4] = [
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-13, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-19, 16, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-11, 11, -20, 18],
    },
];

// ANIM_REACH ($466a): frame blocks at $42c2, $3e60, $3e76, $3e8c, $3ea2.
const FRAMES_REACH: [Frame; 5] = [
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -18, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -18, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -18, 15],
    },
];

// ANIM_AFTER_INTERCEPT ($45f0): frame blocks at $3d42, $3d58, $3d6e, $3d84,
// $3d9a. The last cell is where Part 10i's "-4" idle-path X delta comes from
// -- 39 (state 18's commit) + 20 (5 cells x hold 4) = 59, exactly where that
// part's `--watch` trace shows it.
const FRAMES_AFTER_INTERCEPT: [Frame; 5] = [
    Frame {
        x_delta: 0,
        hit_box: [-2, 11, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 16, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 11, -20, 18],
    },
    Frame {
        x_delta: -4,
        hit_box: [-8, 11, -20, 18],
    },
];

// ANIM_MISSED_CATCH ($462e): frame blocks at $3fc0, $3fd6.
const FRAMES_MISSED_CATCH: [Frame; 2] = [
    Frame {
        x_delta: 0,
        hit_box: [-19, 16, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-11, 11, -20, 17],
    },
];

// ANIM_P2_THROW_LEFT ($45c2): frame blocks at $3ca8, $3cbe, $3cd4, $3cea,
// $3d00, $3d16.
const FRAMES_P2_THROW_LEFT: [Frame; 6] = [
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-10, 11, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 11, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-5, 16, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [1, 11, -20, 18],
    },
    Frame {
        x_delta: 4,
        hit_box: [-1, 11, -20, 18],
    },
];

// ANIM_P2_SMASH_LEFT ($472a): frame blocks at $3e08, $3e1e, $3e34, $3e4a,
// $3d42, $3d58, $3d6e, $3d84, $3d9a.
const FRAMES_P2_SMASH_LEFT: [Frame; 9] = [
    Frame {
        x_delta: 0,
        hit_box: [-6, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-9, 16, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-10, 16, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-11, 16, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-2, 11, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 16, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 11, -20, 18],
    },
    Frame {
        x_delta: -4,
        hit_box: [-8, 11, -20, 18],
    },
];

// ANIM_P2_SMASH_RIGHT ($46f0): frame blocks at $3db0, $3dc6, $3ddc, $3df2,
// $3cbe, $3cd4, $3cea, $3d00, $3d16.
const FRAMES_P2_SMASH_RIGHT: [Frame; 9] = [
    Frame {
        x_delta: 0,
        hit_box: [-7, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-7, 16, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-5, 16, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 16, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-10, 11, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 11, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-5, 16, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [1, 11, -20, 18],
    },
    Frame {
        x_delta: 4,
        hit_box: [-1, 11, -20, 18],
    },
];

// ANIM_P1_INTERCEPT ($2bfe): frame blocks at $28da, $256a, $2580, $2596.
const FRAMES_P1_INTERCEPT: [Frame; 4] = [
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-13, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-19, 16, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-11, 11, -20, 18],
    },
];

// ANIM_P1_REACH ($2c56): frame blocks at $28ae, $244c, $2462, $2478, $248e.
const FRAMES_P1_REACH: [Frame; 5] = [
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -18, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -18, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -18, 15],
    },
];

// ANIM_P2_STRUCK_DOWN ($4764): frame blocks at $3a40, $3a56.
const FRAMES_P2_STRUCK_DOWN: [Frame; 2] = [
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-6, 11, -18, 16],
    },
];

// ANIM_P2_STRUCK_UP ($4774): frame blocks at $3a6c, $3a82.
const FRAMES_P2_STRUCK_UP: [Frame; 2] = [
    Frame {
        x_delta: 0,
        hit_box: [-7, 11, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -15, 13],
    },
];

// ANIM_P2_THROW_RIGHT ($45ea): frame blocks at $3d2c, $3d42, $3d58, $3d6e,
// $3d84, $3d9a. Its second cell ($3d42) is `ANIM_AFTER_INTERCEPT`'s first --
// the shared-tail relationship Part 10h names.
const FRAMES_P2_THROW_RIGHT: [Frame; 6] = [
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-2, 11, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 16, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 11, -20, 18],
    },
    Frame {
        x_delta: -4,
        hit_box: [-8, 11, -20, 18],
    },
];

// ANIM_P1_CATCH19_COMMIT ($2bb4): frame blocks at $22aa, $22c0, $22d6, $22ec,
// $2302.
const FRAMES_P1_CATCH19_COMMIT: [Frame; 5] = [
    Frame {
        x_delta: 0,
        hit_box: [-10, 11, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 11, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-5, 16, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [1, 11, -20, 18],
    },
    Frame {
        x_delta: 4,
        hit_box: [-1, 11, -20, 18],
    },
];

// ANIM_P2_WALK_LEFT ($449e): frame blocks at $31a8, $31be, $31d4, $31ea,
// $3200, $3216. Read out of the image (discr-rxx.2): walking backward from
// `golden.ndjson`'s own frame-0 cursor ($44b6, cell 4) is what surfaced this
// table in the first place -- Part 12 (discr-rxx.1) named it but did not
// catalogue it, since player 2 stayed fed throughout that bead.
const FRAMES_P2_WALK_LEFT: [Frame; 6] = [
    Frame {
        x_delta: 0,
        hit_box: [0, 11, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-1, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-2, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 17],
    },
];

// ANIM_P2_WALK_RIGHT ($434a): frame blocks at $3124, $313a, $3150, $3166,
// $317c, $3192. ST `$ad66`/`$ad7e` for the skip-turn commit, `$c2a2`-family's
// mirror at `$c306`+ never runs it -- this table is loaded purely from
// `$6d5e`, the pending-sequence pointer `$abb2`'s walk dispatch (`$ad3c`)
// stashes for the turn transient to hand off once it ends.
const FRAMES_P2_WALK_RIGHT: [Frame; 6] = [
    Frame {
        x_delta: 0,
        hit_box: [-5, 11, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 11, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-5, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-9, 11, -20, 17],
    },
];

// ANIM_P2_TURN_LEFT ($4992): frame block at $42ee. Player 2's turn transient
// when turning from (or into) a LEFT walk -- unlike player 1, which loads the
// same $2f7e for both directions, player 2 has two distinct one-cell tables.
// ST `$acf6` (idle's skip-turn gate false, entering a left walk from
// standing) and `$c26e`'s own ending (a left walk exiting into idle) both
// load it; `golden.ndjson` frame 7 is the latter.
const FRAMES_P2_TURN_LEFT: [Frame; 1] = [Frame {
    x_delta: 0,
    hit_box: [-3, 11, -20, 18],
}];

// ANIM_P2_TURN_RIGHT ($4988): frame block at $42d8. The mirror of
// `ANIM_P2_TURN_LEFT` for the right-hand direction. ST `$ad4a` (entering a
// right walk from standing) and the equivalent ending off a right walk;
// `golden.ndjson` frame 86 is the latter.
const FRAMES_P2_TURN_RIGHT: [Frame; 1] = [Frame {
    x_delta: 0,
    hit_box: [-4, 11, -20, 18],
}];

// ANIM_P2_UP ($4522): frame blocks at $322c, $3242, $3258, $326e, $3284,
// $329a. State 5, holding UP from a standing start -- ST `$aca6`, a direct
// dispatch (no turn transient, unlike the two walks). `handover.ndjson` does
// not reach it; catalogued from the image, not measured live (discr-rxx.2).
const FRAMES_P2_UP: [Frame; 6] = [
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 18],
    },
];

// ANIM_P2_DOWN ($459a): frame blocks at $329a, $3284, $326e, $3258, $3242,
// $322c -- the SAME six frame blocks as `ANIM_P2_UP`, played back in reverse
// order (the game reuses one piece of art for both). State 6, holding DOWN
// from a standing start -- ST `$acc4`, the same direct-dispatch shape as
// state 5. `handover.ndjson` frame 157 reaches it (discr-rxx.2's own catch:
// fixing `intercept`/`turn`/the throw-gate ordering elsewhere in this bead
// extended handover's clean window from frame 53 to past this point).
const FRAMES_P2_DOWN: [Frame; 6] = [
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -20, 18],
    },
];

// ANIM_P1_FALL ($2f92) and ANIM_P2_FALL ($49a6): different frame blocks,
// the same holds and hit boxes.
const FRAMES_FALL: [Frame; 6] = [
    Frame {
        x_delta: 0,
        hit_box: [-7, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-7, 11, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-7, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 17],
    },
];

// ANIM_P1_WON ($2dd4) and ANIM_P2_WON ($47e8): the same holds and hit boxes.
const FRAMES_WON: [Frame; 20] = [
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -18, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -21, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -21, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -21, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -21, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -18, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -18, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -15, 13],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -25, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -29, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 5, -35, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -25, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -15, 13],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 18],
    },
];

// ANIM_P1_STUMBLE_LEFT ($29ee) and ANIM_P2_STUMBLE_LEFT ($4402).
const FRAMES_STUMBLE_LEFT: [Frame; 8] = [
    Frame {
        x_delta: 0,
        hit_box: [-2, 11, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-7, 11, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-5, 11, -18, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-5, 11, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-5, 11, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-2, 11, -20, 17],
    },
    Frame {
        x_delta: 9,
        hit_box: [4, 11, -20, 18],
    },
];

// ANIM_P1_STUMBLE_RIGHT ($29ba) and ANIM_P2_STUMBLE_RIGHT ($43ce).
const FRAMES_STUMBLE_RIGHT: [Frame; 8] = [
    Frame {
        x_delta: 0,
        hit_box: [-6, 11, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-1, 11, -18, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-1, 11, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-5, 11, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-6, 11, -20, 17],
    },
    Frame {
        x_delta: -9,
        hit_box: [-12, 11, -20, 18],
    },
];

// ANIM_P1_STUMBLE_FALL_LEFT ($2fe2) and ANIM_P2_STUMBLE_FALL_LEFT ($49f6).
const FRAMES_STUMBLE_FALL_LEFT: [Frame; 6] = [
    Frame {
        x_delta: 0,
        hit_box: [-7, 16, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-5, 11, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -19, 16],
    },
];

// ANIM_P1_STUMBLE_FALL_RIGHT ($300a) and ANIM_P2_STUMBLE_FALL_RIGHT ($4a1e).
const FRAMES_STUMBLE_FALL_RIGHT: [Frame; 6] = [
    Frame {
        x_delta: 0,
        hit_box: [-6, 16, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 11, -19, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-5, 11, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 11, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-9, 11, -17, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-5, 11, -19, 16],
    },
];

// ANIM_P1_JUMP_LEFT_LONG ($2ada) and ANIM_P2_JUMP_LEFT_LONG ($44ee).
const FRAMES_JUMP_LEFT_LONG: [Frame; 8] = [
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 14],
    },
    Frame {
        x_delta: 0,
        hit_box: [-7, 11, -19, 9],
    },
    Frame {
        x_delta: 0,
        hit_box: [-5, 11, -22, 9],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -25, 12],
    },
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -23, 12],
    },
    Frame {
        x_delta: 0,
        hit_box: [-7, 16, -19, 9],
    },
    Frame {
        x_delta: 0,
        hit_box: [-7, 16, -19, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-6, 11, -17, 15],
    },
];

// ANIM_P1_JUMP_LEFT ($2ab2) and ANIM_P2_JUMP_LEFT ($44c6).
const FRAMES_JUMP_LEFT: [Frame; 6] = [
    Frame {
        x_delta: 0,
        hit_box: [-6, 16, -19, 14],
    },
    Frame {
        x_delta: 0,
        hit_box: [-9, 16, -22, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 16, -23, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 16, -22, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-7, 16, -19, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-6, 11, -17, 15],
    },
];

// ANIM_P1_JUMP_RIGHT_LONG ($2986) and ANIM_P2_JUMP_RIGHT_LONG ($439a).
const FRAMES_JUMP_RIGHT_LONG: [Frame; 8] = [
    Frame {
        x_delta: 0,
        hit_box: [-9, 11, -20, 14],
    },
    Frame {
        x_delta: 0,
        hit_box: [-6, 11, -19, 9],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 11, -22, 9],
    },
    Frame {
        x_delta: 0,
        hit_box: [-6, 11, -25, 12],
    },
    Frame {
        x_delta: 0,
        hit_box: [-5, 11, -23, 12],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 16, -19, 9],
    },
    Frame {
        x_delta: 0,
        hit_box: [-6, 16, -19, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-2, 11, -17, 15],
    },
];

// ANIM_P1_JUMP_RIGHT ($295e) and ANIM_P2_JUMP_RIGHT ($4372).
const FRAMES_JUMP_RIGHT: [Frame; 6] = [
    Frame {
        x_delta: 0,
        hit_box: [-8, 16, -19, 14],
    },
    Frame {
        x_delta: 0,
        hit_box: [-9, 16, -22, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 16, -23, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-6, 16, -22, 16],
    },
    Frame {
        x_delta: 0,
        hit_box: [-6, 16, -19, 15],
    },
    Frame {
        x_delta: 0,
        hit_box: [-2, 11, -17, 15],
    },
];

// ANIM_P1_THROW_RIGHT ($2bd6): frame blocks at $2318, $232e, $2344, $235a,
// $2370, $2386. State 15, after the step right.
const FRAMES_P1_THROW_RIGHT: [Frame; 6] = [
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-2, 11, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-3, 11, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 16, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 11, -20, 18],
    },
    Frame {
        x_delta: -4,
        hit_box: [-8, 11, -20, 18],
    },
];

// ANIM_P1_THROW_LEFT ($2bae): frame blocks at $2294, $22aa, $22c0, $22d6,
// $22ec, $2302. State 16. Its second cell is `ANIM_P1_CATCH19_COMMIT`'s first.
const FRAMES_P1_THROW_LEFT: [Frame; 6] = [
    Frame {
        x_delta: 0,
        hit_box: [-4, 11, -20, 18],
    },
    Frame {
        x_delta: 0,
        hit_box: [-10, 11, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-8, 11, -20, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [-5, 16, -19, 17],
    },
    Frame {
        x_delta: 0,
        hit_box: [1, 11, -20, 18],
    },
    Frame {
        x_delta: 4,
        hit_box: [-1, 11, -20, 18],
    },
];

anims! {
    ANIM_P1_IDLE      = 0x2c78, [6, 6, 6, 6, 48, 6, 6, 6, 48, 6, 6, 6, 48, 6, 6, 6], FRAMES_P1_IDLE,
        "ST `$2c78`, loaded at `$f202`: player 1 standing, with three long pauses.";
    ANIM_TURN         = 0x2f7e, [4], FRAMES_TURN,
        "ST `$2f7e`, loaded at `$f27a` / `$f2ce` / `$f7c4` / `$f9e0`: the turn transient.";
    ANIM_STRUCK_DOWN  = 0x2d50, [4, 4], FRAMES_STRUCK_DOWN,
        "ST `$2d50`, loaded at `$11226`: knocked down.";
    ANIM_STRUCK_UP    = 0x2d60, [4, 4], FRAMES_STRUCK_UP,
        "ST `$2d60`, loaded at `$11210`: knocked upward.";
    ANIM_DEAD         = 0x2d70, [4; 16], FRAMES_DEAD,
        "ST `$2d70`, loaded at `$f1a0`: out of energy. State 23 never leaves it.";
    ANIM_P1_WALK_LEFT = 0x2a8a, [4, 4, 4, 4, 4, 4], FRAMES_P1_WALK_LEFT,
        "ST `$2a8a`, loaded at `$f296`: player 1 walking left.";
    ANIM_P1_WALK_RIGHT = 0x2936, [4, 4, 4, 4, 4, 4], FRAMES_P1_WALK_RIGHT,
        "ST `$2936`, loaded at `$f2ea` (and by the turn that `$f2c0` queues): \
         player 1 walking right.";
    ANIM_P1_TURN_RIGHT = 0x2f74, [4], FRAMES_P1_TURN_RIGHT,
        "ST `$2f74`, loaded at `$f2ce` and `$f9da`: player 1 turning into or \
         out of a right walk. [`ANIM_TURN`] (`$2f7e`) is the left one.";
    ANIM_P1_UP        = 0x2b0e, [4, 4, 4, 4, 4, 4], FRAMES_P1_UP,
        "ST `$2b0e`, loaded at `$f22a`: player 1 holding UP (state 5).";
    ANIM_P1_DOWN      = 0x2b86, [4, 4, 4, 4, 4, 4], FRAMES_P1_DOWN,
        "ST `$2b86`, loaded at `$f248`: player 1 holding DOWN (state 6).";
    ANIM_P2_IDLE      = 0x468c, [6, 6, 6, 6, 48, 6, 6, 6, 48, 6, 6, 6, 48, 6, 6, 6], FRAMES_P2_IDLE,
        "ST `$468c`: player 2 standing -- the same shape as player 1's.";
    ANIM_INTERCEPT    = 0x4612, [6, 6, 6, 6], FRAMES_INTERCEPT,
        "ST `$4612`, loaded at `$cc26`: player 2 stepping across to intercept.";
    ANIM_REACH        = 0x466a, [6, 6, 4, 4, 4], FRAMES_REACH,
        "ST `$466a`, loaded at `$cbb6`: player 2 reaching without moving.";
    ANIM_AFTER_INTERCEPT = 0x45f0, [4, 4, 4, 4, 4], FRAMES_AFTER_INTERCEPT,
        "ST `$45f0`, loaded at `$c1d4` when the intercept commits. Five cells of \
         four, so state 15 and the state 17 that follows the serve share twenty \
         frames between them -- which is what ends state 17.";
    ANIM_MISSED_CATCH = 0x462e, [6, 6], FRAMES_MISSED_CATCH,
        "ST `$462e`, loaded at `$cab8` when a catch misses.";
    ANIM_P2_THROW_LEFT = 0x45c2, [4, 4, 4, 4, 4, 4], FRAMES_P2_THROW_LEFT,
        "ST `$45c2`, loaded at `$ae70`: player 2's throw after stepping left.";
    ANIM_P2_SMASH_LEFT = 0x472a, [4, 4, 4, 4, 4, 4, 4, 4, 4], FRAMES_P2_SMASH_LEFT,
        "ST `$472a`, loaded at `$aed4`: player 2's running smash to the left.";
    ANIM_P2_SMASH_RIGHT = 0x46f0, [4, 4, 4, 4, 4, 4, 4, 4, 4], FRAMES_P2_SMASH_RIGHT,
        "ST `$46f0`, loaded at `$af34`: the same, to the right.";
    ANIM_P1_INTERCEPT = 0x2bfe, [6, 6, 6, 6], FRAMES_P1_INTERCEPT,
        "ST `$2bfe`, loaded at `$113ea`: player 1 stepping across to intercept -- \
         the same four cells of six as player 2's `$4612`.";
    ANIM_P1_REACH     = 0x2c56, [6, 6, 4, 4, 4], FRAMES_P1_REACH,
        "ST `$2c56`, loaded at `$1137a`: player 1 reaching without moving, the \
         same shape as player 2's `$466a`.";
    ANIM_P2_STRUCK_DOWN = 0x4764, [4, 4], FRAMES_P2_STRUCK_DOWN,
        "ST `$4764`, loaded at `$ca5e`: player 2 knocked down. Read out of the \
         image -- two cells of four, the same shape as player 1's `$2d50`.";
    ANIM_P2_STRUCK_UP = 0x4774, [4, 4], FRAMES_P2_STRUCK_UP,
        "ST `$4774`, loaded at `$ca48`: player 2 knocked upward, mirroring \
         player 1's `$2d60`.";
    ANIM_P2_THROW_RIGHT = 0x45ea, [4, 4, 4, 4, 4, 4], FRAMES_P2_THROW_RIGHT,
        "ST `$45ea`, loaded at `$ae0e`: the same, stepping right. `$45f0` -- the \
         sequence the intercept commits into -- is this table's second cell.";
    ANIM_P1_CATCH19_COMMIT = 0x2bb4, [4, 4, 4, 4, 4], FRAMES_P1_CATCH19_COMMIT,
        "ST `$2bb4`, loaded at `$10932` when state 19 commits: five cells of \
         four, the same shape as `$45f0`/`ANIM_AFTER_INTERCEPT`.";
    ANIM_P1_THROW_RIGHT = 0x2bd6, [4, 4, 4, 4, 4, 4], FRAMES_P1_THROW_RIGHT,
        "ST `$2bd6`, loaded at `$f392`: player 1's standing throw after \
         stepping right (state 15). Released on `$2bee`, its fifth cell.";
    ANIM_P1_THROW_LEFT = 0x2bae, [4, 4, 4, 4, 4, 4], FRAMES_P1_THROW_LEFT,
        "ST `$2bae`, loaded at `$f3f4`: the same after stepping left (state \
         16). Released on `$2bc6`, its fifth cell.";
    ANIM_P2_WALK_LEFT = 0x449e, [4, 4, 4, 4, 4, 4], FRAMES_P2_WALK_LEFT,
        "ST `$449e`, loaded at `$ad12` (skip-turn) and `$c284` (turn's own \
         ending): player 2 walking left, six cells of four -- the same shape \
         as player 1's `$2a8a` (discr-rxx.2).";
    ANIM_P2_WALK_RIGHT = 0x434a, [4, 4, 4, 4, 4, 4], FRAMES_P2_WALK_RIGHT,
        "ST `$434a`, loaded at `$ad66` (skip-turn) and `$c284` (turn's own \
         ending): player 2 walking right.";
    ANIM_P2_TURN_LEFT = 0x4992, [4], FRAMES_P2_TURN_LEFT,
        "ST `$4992`, loaded at `$acf6`/`$c26e`-side dispatch: player 2's turn \
         transient off a LEFT walk. Player 2 has two of these where player 1 \
         has one (discr-rxx.2).";
    ANIM_P2_TURN_RIGHT = 0x4988, [4], FRAMES_P2_TURN_RIGHT,
        "ST `$4988`, loaded at `$ad4a`/the equivalent ending off a RIGHT \
         walk: player 2's other turn transient (discr-rxx.2).";
    ANIM_P2_UP = 0x4522, [4, 4, 4, 4, 4, 4], FRAMES_P2_UP,
        "ST `$4522`, loaded at `$aca6`: player 2 holding UP from standing \
         (state 5). Direct dispatch, no turn transient (discr-rxx.2).";
    ANIM_P2_DOWN = 0x459a, [4, 4, 4, 4, 4, 4], FRAMES_P2_DOWN,
        "ST `$459a`, loaded at `$acc4`: player 2 holding DOWN from standing \
         (state 6) -- the same six frame blocks as `ANIM_P2_UP`, in reverse \
         (discr-rxx.2).";
    ANIM_P1_FALL = 0x2f92, [4, 4, 4, 4, 4, 4], FRAMES_FALL,
        "ST `$2f92`, loaded at `$10fa2`: player 1 falling.";
    ANIM_P2_FALL = 0x49a6, [4, 4, 4, 4, 4, 4], FRAMES_FALL,
        "ST `$49a6`, loaded at `$c7f0`: player 2 falling.";
    ANIM_P1_WON = 0x2dd4, [6, 6, 6, 6, 6, 6, 6, 6, 10, 6, 6, 6, 6, 6, 6, 6, 6, 6, 40, 80], FRAMES_WON,
        "ST `$2dd4`, loaded at `$f154`: player 1 has won.";
    ANIM_P2_WON = 0x47e8, [6, 6, 6, 6, 6, 6, 6, 6, 10, 6, 6, 6, 6, 6, 6, 6, 6, 6, 40, 80], FRAMES_WON,
        "ST `$47e8`, loaded at `$ac00`: player 2 has won.";
    ANIM_P1_STUMBLE_LEFT = 0x29ee, [4, 4, 4, 4, 4, 4, 4, 4], FRAMES_STUMBLE_LEFT,
        "ST `$29ee`: player 1, state 13, the stumble (`$f7e0` / `$b1c2`).";
    ANIM_P2_STUMBLE_LEFT = 0x4402, [4, 4, 4, 4, 4, 4, 4, 4], FRAMES_STUMBLE_LEFT,
        "ST `$4402`: player 2, state 13, the stumble (`$f7e0` / `$b1c2`).";
    ANIM_P1_STUMBLE_RIGHT = 0x29ba, [4, 4, 4, 4, 4, 4, 4, 4], FRAMES_STUMBLE_RIGHT,
        "ST `$29ba`: player 1, state 14, the stumble (`$f9f6` / `$b3d8`).";
    ANIM_P2_STUMBLE_RIGHT = 0x43ce, [4, 4, 4, 4, 4, 4, 4, 4], FRAMES_STUMBLE_RIGHT,
        "ST `$43ce`: player 2, state 14, the stumble (`$f9f6` / `$b3d8`).";
    ANIM_P1_STUMBLE_FALL_LEFT = 0x2fe2, [4, 4, 4, 4, 4, 4], FRAMES_STUMBLE_FALL_LEFT,
        "ST `$2fe2`: player 1, the fall out of state 13 (`$10674` / `$bf6e`).";
    ANIM_P2_STUMBLE_FALL_LEFT = 0x49f6, [4, 4, 4, 4, 4, 4], FRAMES_STUMBLE_FALL_LEFT,
        "ST `$49f6`: player 2, the fall out of state 13 (`$10674` / `$bf6e`).";
    ANIM_P1_STUMBLE_FALL_RIGHT = 0x300a, [4, 4, 4, 4, 4, 4], FRAMES_STUMBLE_FALL_RIGHT,
        "ST `$300a`: player 1, the fall out of state 14 (`$10732` / `$c02a`).";
    ANIM_P2_STUMBLE_FALL_RIGHT = 0x4a1e, [4, 4, 4, 4, 4, 4], FRAMES_STUMBLE_FALL_RIGHT,
        "ST `$4a1e`: player 2, the fall out of state 14 (`$10732` / `$c02a`).";
    ANIM_P1_JUMP_LEFT_LONG = 0x2ada, [3, 3, 3, 3, 3, 3, 3, 3], FRAMES_JUMP_LEFT_LONG,
        "ST `$2ada`: player 1, state 21 from the walk's first cell (`$f6b4` / `$b094`).";
    ANIM_P2_JUMP_LEFT_LONG = 0x44ee, [3, 3, 3, 3, 3, 3, 3, 3], FRAMES_JUMP_LEFT_LONG,
        "ST `$44ee`: player 2, state 21 from the walk's first cell (`$f6b4` / `$b094`).";
    ANIM_P1_JUMP_LEFT = 0x2ab2, [3, 3, 3, 3, 3, 3], FRAMES_JUMP_LEFT,
        "ST `$2ab2`: player 1, state 21 from any other cell (`$f6cc` / `$b0ac`).";
    ANIM_P2_JUMP_LEFT = 0x44c6, [3, 3, 3, 3, 3, 3], FRAMES_JUMP_LEFT,
        "ST `$44c6`: player 2, state 21 from any other cell (`$f6cc` / `$b0ac`).";
    ANIM_P1_JUMP_RIGHT_LONG = 0x2986, [3, 3, 3, 3, 3, 3, 3, 3], FRAMES_JUMP_RIGHT_LONG,
        "ST `$2986`: player 1, state 22 from the walk's first cell (`$f8c8` / `$b2aa`).";
    ANIM_P2_JUMP_RIGHT_LONG = 0x439a, [3, 3, 3, 3, 3, 3, 3, 3], FRAMES_JUMP_RIGHT_LONG,
        "ST `$439a`: player 2, state 22 from the walk's first cell (`$f8c8` / `$b2aa`).";
    ANIM_P1_JUMP_RIGHT = 0x295e, [3, 3, 3, 3, 3, 3], FRAMES_JUMP_RIGHT,
        "ST `$295e`: player 1, state 22 from any other cell (`$f8e0` / `$b2c2`).";
    ANIM_P2_JUMP_RIGHT = 0x4372, [3, 3, 3, 3, 3, 3], FRAMES_JUMP_RIGHT,
        "ST `$4372`: player 2, state 22 from any other cell (`$f8e0` / `$b2c2`).";
}

/// Every transcribed sequence: [`ANIMS`], the entrance's, then the
/// opponent-only ones.
pub fn all_anims() -> impl Iterator<Item = &'static Anim> {
    ANIMS
        .iter()
        .chain(&crate::match_setup::ANIMS)
        .chain(seq::ANIMS)
        .chain(depth::ANIMS)
        .chain(shield::P1_ANIMS)
        .chain(offense::ANIMS)
}

/// The sequence a handler loaded, by its ST address.
///
/// `None` for an address no handler this crate models ever loads -- there are
/// far more sequences in the image than the fixtures touch, and guessing at one
/// would be worse than treating it as unknown. `// UNKNOWN: see bd discr-75o`.
#[must_use]
pub fn anim_for(start: u32) -> Option<&'static Anim> {
    all_anims().find(|a| a.start == start)
}

/// Which catalogued table (and cell within it) a raw `anim_cursor` value
/// names, if any. `anim_cursor` is always `base + 6*cell` for a table this
/// crate has data for, so a trace's own frame-0 cursor -- landing anywhere
/// inside a sequence's run, not just at its first cell -- is enough to
/// recover both without guessing.
///
/// Generalises `disc-tools`' original `seed_from` (discr-rxx.1), which only
/// ever checked player 1's idle table: this crate now catalogues twenty-plus
/// sequences across both players (discr-rxx.2), and a trace can start mid-walk
/// or mid-throw for either one, not just mid-idle.
#[must_use]
pub fn anim_cell_for_cursor(cursor: u32) -> Option<(&'static Anim, u8)> {
    all_anims().find_map(|a| {
        if cursor < a.start {
            return None;
        }
        let delta = cursor - a.start;
        if !delta.is_multiple_of(6) {
            return None;
        }
        let cell = (delta / 6) as usize;
        (cell < a.frames.len()).then_some((a, cell as u8))
    })
}

/// Which sequence a player falls back to when one runs out. ST `$f202` for
/// player 1 and the same shape in player 2's tail.
#[must_use]
pub const fn idle_anim(who: PlayerId) -> Anim {
    match who {
        PlayerId::One => ANIM_P1_IDLE,
        PlayerId::Two => ANIM_P2_IDLE,
    }
}

/// The sequence a walk in `dir` (`FACING_LEFT`/`FACING_RIGHT`) loads, per
/// player. `None` for any other `dir`. `walk()`'s per-frame tick gate and
/// `idle()`/`turn()`'s dispatch sites all key off this one function so the
/// three stay in lockstep.
#[must_use]
pub const fn walk_anim(who: PlayerId, dir: u8) -> Option<Anim> {
    match (who, dir) {
        (PlayerId::One, FACING_LEFT) => Some(ANIM_P1_WALK_LEFT),
        (PlayerId::One, FACING_RIGHT) => Some(ANIM_P1_WALK_RIGHT),
        (PlayerId::Two, FACING_LEFT) => Some(ANIM_P2_WALK_LEFT),
        (PlayerId::Two, FACING_RIGHT) => Some(ANIM_P2_WALK_RIGHT),
        _ => None,
    }
}

/// The sequence state 5 or 6 loads, per player.
const fn vertical_anim(who: PlayerId, state: u8) -> Anim {
    match who {
        PlayerId::One if state == STATE_UP => ANIM_P1_UP,
        PlayerId::One => ANIM_P1_DOWN,
        PlayerId::Two if state == STATE_UP => ANIM_P2_UP,
        PlayerId::Two => ANIM_P2_DOWN,
    }
}

/// The turn transient for a turn associated with `dir` (`FACING_LEFT`/
/// `FACING_RIGHT`) -- the direction being turned INTO from standing, or the
/// direction of the walk being turned OUT OF back to standing; both call
/// sites use the same table for a given `dir`, confirmed against
/// `golden.ndjson` frames 7 (left, `$4992`) and 86 (right, `$4988`).
///
/// Each player has two one-cell tables, one per direction: `$2f7e` / `$2f74`
/// for player 1 (`$f27a`, `$f7c4` left; `$f2ce`, `$f9da` right) and `$4992` /
/// `$4988` for player 2.
#[must_use]
pub const fn turn_anim(who: PlayerId, dir: u8) -> Anim {
    match who {
        PlayerId::One if dir == FACING_LEFT => ANIM_TURN,
        PlayerId::One => ANIM_P1_TURN_RIGHT,
        PlayerId::Two if dir == FACING_LEFT => ANIM_P2_TURN_LEFT,
        PlayerId::Two => ANIM_P2_TURN_RIGHT,
    }
}

/// What one run of the animation tail did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnimStep {
    /// The current cell still has frames left. ST: `$f1f2 bne`.
    Holding,
    /// The cursor moved to the next cell. ST: `$f1f4 addq.l #6,a1`.
    Advanced,
    /// The cursor reached the zero longword. ST: `$f1fc tst.l (a1); beq`, which
    /// is where a state ends.
    Ended,
}

/// Load a sequence and enter its first cell. ST: the three-instruction preamble
/// every handler writes before setting `$6cae` --
/// `lea <seq>,a1; move.w ($04,a1),$6ce2; move.l a1,$6cda`, i.e. `$6cda` (this
/// crate's [`Player::anim_cursor`]) becomes the sequence base immediately --
/// before the tail has copied anything out of the first cell.
pub fn enter_anim(player: &mut Player, anim: Anim) {
    player.anim_base = anim.start;
    player.anim_cell = 0;
    player.anim_shown = NO_CELL;
    player.anim_hold = anim.holds.first().copied().unwrap_or(1);
    // `$6cda = a1` in the same preamble, six-byte cells from `anim_base`.
    player.anim_cursor = anim.start;
}

/// The animation tail every handler ends in. ST `$f1c4`, faithfully in order:
/// the frame block is copied *first* (which is what makes `$6ce4` the
/// previous frame's cell for the next handler run, and `$6cba`/`$6cbc`..`$6cc2`
/// this frame's `x_delta`/`hit_box`), then the hold is decremented, then the
/// cursor may advance.
pub fn anim_tick(player: &mut Player) -> AnimStep {
    anim_tail(player, false)
}

/// [`anim_tick`], with the walk handlers' own extra test. With `hold_cursor`
/// set, an expired cell still reloads the hold count from the *next* cell but
/// the advanced cursor is never stored (ST `tst.b d2; bne` at `$f78e`,
/// `$f9a4`, `$b170`, `$b386`), so the walk keeps showing the current cell and
/// the sequence cannot end.
///
/// **ST bug**, kept: when the current cell is the last one, the "next cell" is
/// the zero terminator and the word after it is 0 in all four walk tables. The
/// next `subq.w` wraps to `$ffff`, so the walk stays on that last cell for
/// 65535 more passes even if the floor comes back.
fn anim_tail(player: &mut Player, hold_cursor: bool) -> AnimStep {
    // The sequence is whichever one the handler that entered this state loaded.
    let Some(anim) = anim_for(player.anim_base) else {
        // A sequence this crate has not transcribed: hold, rather than invent a
        // length. // UNKNOWN: see bd discr-75o.
        return AnimStep::Holding;
    };
    let holds = anim.holds;
    // $f1ca: the copy, before anything else -- the cell identity, and (Part
    // 12) the two fields of its frame block this crate carries.
    player.anim_shown = player.anim_cell;
    if let Some(frame) = anim.frames.get(player.anim_cell as usize) {
        player.x_delta = frame.x_delta;
        player.hit_box = frame.hit_box;
    }

    // $f1ee: subq.w #1,$6ce2.
    // A word subtraction: a count of 0 wraps, it does not expire again.
    player.anim_hold = player.anim_hold.wrapping_sub(1);
    if player.anim_hold > 0 {
        return AnimStep::Holding;
    }
    if hold_cursor {
        let next = usize::from(player.anim_cell) + 1;
        player.anim_hold = holds.get(next).copied().unwrap_or(0);
        return AnimStep::Holding;
    }
    // $f1f4/$f1f6: six bytes on, and reload the hold from the new cell.
    player.anim_cell = player.anim_cell.saturating_add(1);
    // `$6cda = a1` (`$f218`): the cursor tracks the cell six bytes at a time,
    // whether it just advanced or is about to fall back to idle below.
    player.anim_cursor = player.anim_base + u32::from(player.anim_cell) * 6;
    match holds.get(player.anim_cell as usize) {
        Some(&hold) => {
            player.anim_hold = hold;
            AnimStep::Advanced
        }
        // $f1fc: the zero longword.
        None => AnimStep::Ended,
    }
}

/// Whether the sequence advanced since the last handler run.
///
/// ST `$10560`-`$10566`: `move.l (A1),D0; cmp.l $6ce4,D0; beq` -- the handler
/// compares the cell it is about to show against the one `$f1ca` copied last
/// frame. It is what paces a knocked-down player's vertical movement.
#[must_use]
pub const fn anim_advanced(player: &Player) -> bool {
    player.anim_cell != player.anim_shown
}

/// How far ahead of the player [`walk_probe`] looks.
///
/// ST `$f60e`: `sub.w #$0018,d0`; ST `$f822`: `add.w #$0018,d0`. Player 2's
/// `$afee` uses the same 24.
pub const PROBE_AHEAD: i16 = 24;

/// Width of one floor column in world X units.
///
/// ST `$7bfe`: 152 bytes indexed by world X, 4 columns of 40 X-units. Shared
/// with [`crate::disc::disc_cell`], which reads the same table 4 bytes in.
use crate::COLUMN_WIDTH;

/// First world X past the last column, i.e. outside the arena.
///
/// ST `$7bfe`: X 0-39 -> 1, 40-79 -> 2, 80-119 -> 3, 120-159 -> 4, 160+ -> 0.
const ARENA_X_END: i16 = 4 * COLUMN_WIDTH;

/// The `$7bfe` column of a world X: 1..4 inside the arena, 0 outside it.
fn column(world_x: i16) -> u16 {
    if (0..ARENA_X_END).contains(&world_x) {
        // Guarded to 0..160 just above, so the division is 0..3.
        1 + (world_x / COLUMN_WIDTH) as u16
    } else {
        0
    }
}

/// The floor grid cell a player at `(world_x, world_y)` stands on.
///
/// ST `$f836`/`$f838`/`$f842`: `column(X) + 8`, plus 4 when `$6ca6 > 14`. The
/// result is at most `4 + 8 + 4 = 16`, the bank's last entry ([`TILE_CELLS`]):
/// `$7696` for player 1 and `$7616` for player 2. Index uses go through `.get`
/// because the field itself can be seeded with any word.
pub(crate) fn grid_cell(world_x: i16, world_y: i16) -> u16 {
    GRID_CELL_BASE
        + column(world_x)
        + if world_y > FAR_ROW_Y {
            GRID_CELL_FAR_ROW
        } else {
            0
        }
}

/// One frame of a walk handler: face, probe, step, recompute the cell.
///
/// * `facing` is written unconditionally -- ST `$6ca9` is set at the handler
///   entry (`$f5e2` / `$f7f6`), before anything can block the step.
/// * The step is gated on a whole-byte compare of the decoded joystick against
///   the single direction bit (ST `$f650  cmp.b #$04,(a0)` and `$f864  cmp.b
///   #$08,(a0)`, each `bne`-ing past the write). It is a compare, not a `btst`,
///   so a diagonal does not walk. Bit 7 was already cleared by `bclr` above it.
/// * The spot [`PROBE_AHEAD`] units ahead of the *old* X is probed
///   ([`walk_probe`]). The answer never gates the step; a blocked spot only
///   holds the animation cell (see [`anim_tail`]).
/// * A step onto a hole, or past a side limit, leaves the walk: [`walk_exit`].
/// * X is clamped to 8..152 (`WALK_X_MIN`..`WALK_X_MAX`) rather than only
///   stepping by 3. Same evidence: from idle X = 117 the Right run ended on
///   152, which is not 117 + 3n (150 + 3 = 153, clamped), and the Left run
///   ended on 8, which is not 117 - 3n (9 - 3 = 6, clamped).
fn walk(
    player: &mut Player,
    who: PlayerId,
    input: Input,
    facing: u8,
    held: DirBits,
    step_x: i16,
    own_bank: &[Tile; TILE_CELLS],
) {
    // ST $f5e2 / $f7f6: the handler sets $6ca9 on entry.
    player.facing = facing;

    // ST $f654 / $f868: `cmpi.b #$04,(a0); bne $f7b8` -- a WHOLE-BYTE compare,
    // so anything other than exactly this direction leaves the walk. The exit
    // clears the pending state ($f7b8 / $f9ce) and enters the turn transient
    // ($f7d2 / $f9e8 write #$14), which then lands on state 0. The table this
    // loads is keyed on the walk being EXITED (`facing`, this call's own
    // direction), not the idle it is heading to -- `golden.ndjson` frame 7
    // (exiting a left walk) loads player 2's `$4992`, frame 86 (exiting a
    // right walk) loads `$4988`; see [`turn_anim`] (discr-rxx.2).
    if input.dir != held {
        player.pending_state = STATE_IDLE;
        enter_turn(player, who, facing);
        return;
    }

    // ST $f60a-$f64e: probe from the X and the cell as they stand BEFORE the
    // step, and remember a blocked spot in d2.
    let probe_x = player.world_x + step_x.signum() * PROBE_AHEAD;
    let hold_cursor = !walk_probe(player, who, probe_x, own_bank);

    // ST $f658 / $f86c: subq.w/addq.w #3, unconditional once the direction
    // matches -- the probe does not gate it.
    player.world_x += step_x;

    // $f65c-$f6a6 / $f870-$f8ba: a hole ahead is jumped or stumbled at, and
    // $f6e4 / $f8f8 (after it): so is a side limit of the platform.
    if walk_exit(player, who, facing, step_x, own_bank) {
        return;
    }

    // The handler's own fall-through to the tail -- but only while `anim_base`
    // names this walk's own sequence; ticking an unrelated table would apply
    // its `x_delta`/`hit_box`.
    //
    // A walk that outlasts its own table wraps back to its own cell 0 -- the
    // player is still walking, not handing off to anything more specific.
    // Missing this let `anim_cell` run past the table's own end
    // (`p1_walk.ndjson` frame 107, six-cell `ANIM_P2_WALK_RIGHT` exhausted
    // for the first time in any fixture, discr-rxx.2). Unlike `idle_tick`'s
    // OWN reload (a plain `enter_anim`, no second tick -- `$f202`'s generic
    // fallback, verified stale via `struck_down`'s differing values), THIS
    // wrap shows FRESH cell-0 data on the very tick it happens: frame 107's
    // `hit_box` is already `[-5, 11, -19, 17]` (`ANIM_P2_WALK_RIGHT` cell 0),
    // not cell 5's stale `[-9, 11, -20, 17]`. So this is its own fresh
    // dispatch, the same shape as `turn`'s two endings, not idle's generic
    // one -- landing specifically on idle is the only stale case measured so
    // far.
    if let Some(anim) = walk_anim(who, facing)
        && player.anim_base == anim.start
        && anim_tail(player, hold_cursor) == AnimStep::Ended
    {
        enter_anim(player, anim);
        anim_tick(player);
    }
}

/// The two ways a step leaves the walk, tested on the X it has just reached.
///
/// ```text
/// $f65c  d0 = the cell at the new X ; = $6cb0, or its walk copy stands -> $f6e4
/// $f690  column 1 (left) or 4 (right) -> stumble: nothing beyond to reach
/// $f6a0  the next cell over is a hole too -> stumble
/// $f6aa  else jump: 21 / 22, the long sequence from the walk's first cell
/// $f6e4  X < 8 (right: > 152) -> clamp, and stumble against the side
/// $f7dc  a hole's stumble first takes the step back
/// ```
///
/// The bank is the player's own walk copies, as for [`walk_probe`]. `$6cb0` is
/// left to [`floor_check`]. The side-wall impact effect the clamp also draws
/// (`$aae8`) is presentation and is not modelled.
fn walk_exit(
    player: &mut Player,
    who: PlayerId,
    facing: u8,
    step_x: i16,
    own_bank: &[Tile; TILE_CELLS],
) -> bool {
    let left = facing == FACING_LEFT;
    let far = match who {
        PlayerId::One => player.world_y > FAR_ROW_Y,
        PlayerId::Two => player.world_y <= FAR_ROW_Y_P2,
    };
    let column = column(player.world_x);
    let cell = GRID_CELL_BASE + column + if far { GRID_CELL_FAR_ROW } else { 0 };
    let stands = |c: u16| own_bank.get(usize::from(c)).is_some_and(|t| t.walkable());

    if cell != player.grid_cell && !stands(cell) {
        let side = if left { column == 1 } else { column == 4 };
        let beyond = if left { cell.wrapping_sub(1) } else { cell + 1 };
        if side || !stands(beyond) {
            // $f7dc / $f9f2.
            player.world_x -= step_x;
            enter_stumble(player, who, left);
        } else {
            // $f6aa-$f6e0: `cmpi.l #<walk table>,$6cda`, then `bra $f1c4`.
            let first = walk_anim(who, facing)
                .is_some_and(|a| player.anim_base == a.start && player.anim_cell == 0);
            player.state_index = if left {
                STATE_SLIDE_LEFT
            } else {
                STATE_SLIDE_RIGHT
            };
            enter_anim(player, jump_anim(who, left, first));
            anim_tick(player);
        }
        return true;
    }

    if (left && player.world_x < WALK_X_MIN) || (!left && player.world_x > WALK_X_MAX) {
        player.world_x = if left { WALK_X_MIN } else { WALK_X_MAX };
        enter_stumble(player, who, left);
        return true;
    }
    false
}

/// `$f7e0` / `$f9f6`: load the stumble and return, with no tail on this run.
fn enter_stumble(player: &mut Player, who: PlayerId, left: bool) {
    player.state_index = if left {
        STATE_STUMBLE_LEFT
    } else {
        STATE_STUMBLE_RIGHT
    };
    enter_anim(
        player,
        match (who, left) {
            (PlayerId::One, true) => ANIM_P1_STUMBLE_LEFT,
            (PlayerId::One, false) => ANIM_P1_STUMBLE_RIGHT,
            (PlayerId::Two, true) => ANIM_P2_STUMBLE_LEFT,
            (PlayerId::Two, false) => ANIM_P2_STUMBLE_RIGHT,
        },
    );
}

/// The jump sequence a walk hands over to.
const fn jump_anim(who: PlayerId, left: bool, first: bool) -> Anim {
    match (who, left, first) {
        (PlayerId::One, true, true) => ANIM_P1_JUMP_LEFT_LONG,
        (PlayerId::One, true, false) => ANIM_P1_JUMP_LEFT,
        (PlayerId::One, false, true) => ANIM_P1_JUMP_RIGHT_LONG,
        (PlayerId::One, false, false) => ANIM_P1_JUMP_RIGHT,
        (PlayerId::Two, true, true) => ANIM_P2_JUMP_LEFT_LONG,
        (PlayerId::Two, true, false) => ANIM_P2_JUMP_LEFT,
        (PlayerId::Two, false, true) => ANIM_P2_JUMP_RIGHT_LONG,
        (PlayerId::Two, false, false) => ANIM_P2_JUMP_RIGHT,
    }
}

/// States 13 and 14, the stumble. ST `$105f4` / `$106b2`, player 2's
/// `$bef0` / `$bfac`.
///
/// The animation tail, but with its own ending: when the sequence runs out, the
/// direction bit of the stumble still set (`btst`, so a diagonal counts) and X
/// not on the side limit, the player goes 2 units over the edge and falls
/// (`$10674` / `$10732`). Otherwise idle. Neither ending runs a tail, so the
/// last cell's `x_delta` (9 towards the way back) is left for the idle path.
///
/// The fall's sound is [`crate::GameState`]'s to report ([`crate::Cue::Fall`]);
/// its draw hook is not modelled.
fn stumble(player: &mut Player, who: PlayerId, input: Input, left: bool) {
    if anim_tick(player) != AnimStep::Ended {
        return;
    }
    let (held, limit, step) = if left {
        (DirBits::LEFT, WALK_X_MIN, -STUMBLE_FALL_STEP)
    } else {
        (DirBits::RIGHT, WALK_X_MAX, STUMBLE_FALL_STEP)
    };
    if input.dir.has(held) && player.world_x != limit {
        player.world_x += step;
        player.state_index = STATE_FALLING;
        enter_anim(
            player,
            match (who, left) {
                (PlayerId::One, true) => ANIM_P1_STUMBLE_FALL_LEFT,
                (PlayerId::One, false) => ANIM_P1_STUMBLE_FALL_RIGHT,
                (PlayerId::Two, true) => ANIM_P2_STUMBLE_FALL_LEFT,
                (PlayerId::Two, false) => ANIM_P2_STUMBLE_FALL_RIGHT,
            },
        );
    } else {
        player.state_index = STATE_IDLE;
        enter_anim(player, idle_anim(who));
    }
}

/// Enter the turn transient. ST `$f27a`-`$f288`, `$f2ce`-`$f2dc`, `$f7c4`-`$f7d2`
/// and `$f9e0`-`$f9e8` for player 1 (one table, `$2f7e`, for both directions);
/// `$acf6`/`$ad4a` and their two walk-exit mirrors for player 2 (two tables,
/// picked by `dir` -- see [`turn_anim`], discr-rxx.2). Loads the sequence,
/// sets `$6ce2` from its hold, writes `$6cae = $14`, and falls into the
/// animation tail in the same tick -- which is the `- 1` here.
fn enter_turn(player: &mut Player, who: PlayerId, dir: u8) {
    player.state_index = STATE_TURN;
    enter_anim(player, turn_anim(who, dir));
    // $f292 / $f7d8: the entering tick falls straight into the tail, so the
    // count is already down one before the frame is sampled.
    anim_tick(player);
}

/// State 0, the idle path inlined in `$f104` rather than reached through the
/// jump table -- entry 0 of `$10e2c` is a null pointer.
///
/// The `$6cac` (defeat) and `$6cad` (victory, state 26) paths come first. Up
/// (`$f222` -> state 5), down (`$f240` -> state 6) and the two walks are
/// modelled. Player 1's fire (`$f21e bmi` -> `$f306`: throws and the shield)
/// is not, so this leaves `state_index` alone for it rather than entering a
/// state it cannot then run. `// UNKNOWN: see bd discr-75o`.
/// The idle path's own share of the shared tail: run it, and if the idle
/// sequence itself just ran out (`golden.ndjson`/`tile_damage.ndjson` both
/// wrap `ANIM_P1_IDLE`'s 16 cells back to cell 0 -- `tile_damage` frame 157
/// is the measured case, six full samples of the restarted cell 0, matching
/// `struck_down`'s no-discount ending rather than `turn`'s), reload it.
/// `$f202`'s fallback is idle's OWN table whenever nothing more specific is
/// queued, which is exactly what happens when idle's own copy of that table
/// is what just ended.
fn idle_tick(player: &mut Player, who: PlayerId) {
    if anim_tick(player) == AnimStep::Ended {
        enter_anim(player, idle_anim(who));
    }
}

fn idle(player: &mut Player, who: PlayerId, input: Input, own_bank: &[Tile; TILE_CELLS]) {
    // $f110-$f118 / $abbe-$abc6: consume the animation's X delta. Read, cleared,
    // and added to world_x -- and nothing recomputes grid_cell here, so the cell
    // a probe compares against is the one from the previous frame.
    player.world_x += player.x_delta;
    player.x_delta = 0;

    // $f11c: `tst.b $6cac; bne $f170` -- out of energy, so the idle path plays
    // the death sequence instead and never comes back. $f1b4 also sets $6d2d,
    // player 2's +$0d, which this crate does not model.
    if player.down {
        player.state_index = STATE_DEAD;
        enter_anim(
            player,
            match who {
                PlayerId::One => ANIM_DEAD,
                PlayerId::Two => seq::ANIM_P2_DEAD,
            },
        );
        // $f1b8 bra $f1c4: the tail runs on the entering tick too.
        anim_tick(player);
        return;
    }

    // $f122 / $abd0: the won flag (`+$0d`) sends an idle player into its
    // victory sequence, ahead of any input.
    if player.round_over {
        player.state_index = STATE_WON;
        enter_anim(
            player,
            match who {
                PlayerId::One => ANIM_P1_WON,
                PlayerId::Two => ANIM_P2_WON,
            },
        );
        // $f16c / $ac18: the tail runs on the entering tick too.
        anim_tick(player);
        return;
    }

    // $f1ba: `tst.b (a0); beq` -- a WHOLE-BYTE test, so $80 (fire held with no
    // direction) does not reach the clear at $f1c0. Getting that wrong makes a
    // player's +$09 drop to 0 on a frame the ST leaves it alone, which is what
    // tile_damage.ndjson frame 60 catches: the AI holds $80 there, and the
    // stamp from the throw it just finished stays put.
    if input.dir == DirBits(0) && !input.fire_held {
        player.facing = 0;
        // $f1c0 falls straight through to $f1c4 -- no branch between them, so
        // the tail runs even on a frame with nothing to react to.
        idle_tick(player, who);
        return;
    }

    // $ad82 onward for player 2: fire with a direction chooses a throw.
    // Player 1's `$f21e bmi $f306` never falls back to the walks or the depth
    // moves: with no disc to throw and DOWN clear, `$f306` only runs the tail.
    if input.fire_held {
        if who == PlayerId::Two {
            p2_throw_choice(player, input, own_bank);
        } else if p1_throw_choice(player, input, own_bank) != P1Fire::Threw {
            idle_tick(player, who);
        }
        return;
    }

    // $f222 / $f240 (player 1) and $ac9e / $acbc (player 2): UP then DOWN,
    // ahead of the two walks -- both direct dispatches, no turn transient, and
    // the tail runs on the entering tick (`$f23e`, `$f25c`, `$acba`, `$acd8`).
    let vertical = if input.dir.has(DirBits::UP) {
        Some(STATE_UP)
    } else if input.dir.has(DirBits::DOWN) {
        Some(STATE_DOWN)
    } else {
        None
    };
    if let Some(state) = vertical {
        player.state_index = state;
        enter_anim(player, vertical_anim(who, state));
        anim_tick(player);
        return;
    }

    let pending = if input.dir == DirBits::LEFT {
        STATE_WALK_LEFT
    } else if input.dir == DirBits::RIGHT {
        STATE_WALK_RIGHT
    } else {
        // Left and right together, which a joystick cannot send.
        idle_tick(player, who);
        return;
    };

    // Every walk entry writes the last side, `$6ca8` / `$6d28`, turn or not:
    // `clr.b` to the left ($f28e/$f2aa, $ad0a/$ad26), `st` to the right
    // ($f2e2/$f2fe, $ad5e/$ad7a). A later throw with no left or right reads it.
    player.threw_left = pending == STATE_WALK_RIGHT;

    // $f266 / $f2ba: `tst.b $6ca9; bne` skips the turn entirely and enters the
    // walk state directly. So the transient plays only from a standing start,
    // where the idle path has just cleared $6ca9 -- which is why the fixture
    // shows it on f11 (after ten idle frames) and again on f29.
    player.pending_state = pending;
    if player.facing == 0 {
        enter_turn(player, who, pending);
    } else {
        player.state_index = pending;
        // The skip-turn commit loads the walk's own sequence before falling
        // into the shared tail: `$f296` / `$f2ea` for player 1, `$ad12` /
        // `$ad66` for player 2 -- see [`walk_anim`].
        if let Some(anim) = walk_anim(who, pending) {
            enter_anim(player, anim);
        }
        anim_tick(player);
    }
}

/// State 20, the turn transient. ST `$1094a`.
///
/// Stamps `$6ca9`, runs the animation tail, and on the frame the `$2f7e`
/// sequence runs out writes `$6caa` into `$6cae` (`$1099a`).
fn turn(player: &mut Player, who: PlayerId) {
    player.facing = STATE_TURN;
    // $1099a: the sequence running out is what writes $6caa into $6cae.
    if anim_tick(player) == AnimStep::Ended {
        player.state_index = player.pending_state;
        // The turn's own sequence is spent, and landing in a walk state loads
        // THAT state's sequence in turn -- see [`walk_anim`].
        // Landing on idle is the SAME shape, not the asymmetric "reuse the
        // stale copy" this comment used to claim: that reading came from
        // `golden.ndjson` frame 71 (a STRUCK_DOWN player landing on idle,
        // `struck_down`'s own plain `enter_anim` with no follow-up tick,
        // correctly stale there) misattributed to turn's own ending, which
        // player 1's data alone cannot tell apart from a fresh tick --
        // `ANIM_TURN`'s hit box (`[-3, 11, -20, 18]`) happens to equal
        // `ANIM_P1_IDLE` cell 0's. Player 2's `ANIM_P2_TURN_RIGHT`
        // (`[-4, 11, -20, 18]`) does not share that coincidence, and
        // `golden.ndjson` frame 89 (turning out of a right walk, back to
        // idle) shows `hit_box` ALREADY at idle's `[-3, 11, -20, 18]` on the
        // very tick `state_index` changes -- discr-rxx.2, the first case that
        // disambiguates it. So both arms here are one shape: a fresh
        // dispatch that reruns the tail immediately, the same as
        // `enter_turn`'s own entry.
        if let Some(anim) = walk_anim(who, player.pending_state)
            .or_else(|| (player.pending_state == STATE_IDLE).then(|| idle_anim(who)))
            .or_else(|| shield::stance(who, player.pending_state))
        {
            enter_anim(player, anim);
            anim_tick(player);
        }
    }
}

/// State 21: the jump across a one-tile gap to the left. ST `$109aa`.
pub const STATE_SLIDE_LEFT: u8 = 0x15;

/// State 22: the same to the right. ST `$10a0e`.
pub const STATE_SLIDE_RIGHT: u8 = 0x16;

/// How far states 21 and 22 move each run. ST `$109b0 subq.w #3,$6ca2` /
/// `$10a14 addq.w #3,$6ca2`.
pub const SLIDE_STEP: i16 = 3;

/// States 21 and 22, the gap jumps: entered by [`walk_exit`]. ST `$109aa` /
/// `$10a0e`, player 2's `$c2a2` / `$c306`.
///
/// ```text
/// $109aa  move.b #$15,$6ca9
/// $109b0  subq.w #3,$6ca2          ; every run, no input, no clamp
/// $109b4  [the 20-byte tail copy]
/// $109f2  ; sequence ended: $2c78, $6cae = 0, no tail
/// ```
///
/// The sequence is 6 cells of 3 (54 units), or 8 (72) from the walk's first
/// cell. [`floor_check`] skips both states, so nothing is tested until landing.
fn jump(player: &mut Player, who: PlayerId, step: i16) {
    player.facing = player.state_index;
    player.world_x += step;
    run_out(player, who);
}

/// States 5 (UP) and 6 (DOWN): holding a vertical direction. ST `$fb6e` /
/// `$fe32` for player 1:
///
/// ```text
/// $fb74  btst #7,(a0) ; beq $fb94   ; no fire
/// $fb7c  btst #1,(a0) ; bne $f306   ; fire and DOWN: the shield
/// $fb84  $6d0a != $6d0c ; bne $f306 ; fire with the counters apart: a throw
/// $fb90  bclr #7,(a0)               ; otherwise the press is eaten
/// $fb94  btst #0,(a0) ; bne $fbb2
/// $fb9c  lea $2c78 ; $6cae = 0 ; rts ; released -> idle, no tail
/// $fbb2  addq.w #1,$6ca6            ; one row per frame (state 6: subq)
/// $fbb6  cmpi.w #$19,$6ca6 ; ble    ; past row 25 (state 6: below 2):
/// $fbc0  clamp ; $6cae = 24         ; (25) no sideways step that frame
/// $fbde  btst #3 / #2               ; one unit right or left, X in 8..152
/// ```
///
/// The move itself, what stops it and what it jumps is in [`depth`]. Player
/// 2's fire press never reaches this function: [`step_inner`] sends it to
/// `$ad82`.
fn vertical(
    player: &mut Player,
    who: PlayerId,
    input: Input,
    down: bool,
    own_bank: &[Tile; TILE_CELLS],
    other_bank: &[Tile],
) {
    // $fb74-$fb8c / $fe38-$fe50: `$f306`, with no row moved this frame.
    if who == PlayerId::One
        && input.fire_held
        && (input.dir.has(DirBits::DOWN) || player.discs_out != player.disc_cap)
    {
        if p1_throw_choice(player, input, own_bank) != P1Fire::Threw {
            anim_tick(player);
        }
        return;
    }
    let held = if down { DirBits::DOWN } else { DirBits::UP };
    if !input.dir.has(held) {
        player.state_index = STATE_IDLE;
        enter_anim(player, idle_anim(who));
        return;
    }
    depth::move_in_depth(player, who, input.dir, down, own_bank, other_bank);
}

/// State 11, knocked down. ST `$10554` for player 1, `$be54` for player 2.
///
/// ```text
/// $10554  move.b #$0b,$6ca9
/// $10560  d0 = the current cell's frame block
/// $10562  cmp.l $6ce4,d0 ; beq $f1c4    ; unchanged -> just run the tail
/// $1056a  cmpi.w #$02,$6ca6 ; ble       ; floor at 2
/// $10574  subq.w #1,$6ca6               ; else sink one row
/// ```
///
/// So the player sinks **one row per animation cell**, not per frame, which is
/// why `golden.ndjson` reads 18, 17, 17, 17, 17, 16, 16, 16 across frames
/// 63-70: the `$2d50` sequence is two cells of four frames each.
///
/// Player 2's copy at `$be54` is the same six instructions with **both signs
/// flipped** -- `cmpi.w #$45,$6d26; bge; addq.w #1` -- so it travels the other
/// way and stops at `$45` instead of `$02`. `p1_walk` frame 256 is where that
/// matters: player 2 goes 54 -> 55, and a shared `-1` left it at 54. Part 11i.
fn struck_down(player: &mut Player, who: PlayerId) {
    player.facing = STATE_STRUCK_DOWN;
    if anim_advanced(player) {
        match who {
            // $1056a/$10574
            PlayerId::One if player.world_y > STRUCK_Y_FLOOR => player.world_y -= 1,
            // $be6a/$be72
            PlayerId::Two if player.world_y < STRUCK_Y_CEILING_P2 => player.world_y += 1,
            _ => {}
        }
    }
    // $10578 bra $f1c4: the plain tail, so the sequence ending lands on state 0.
    if anim_tick(player) == AnimStep::Ended {
        player.state_index = STATE_IDLE;
        // `$f202`'s generic fallback: a plain `enter_anim` with no follow-up
        // tick, so `hit_box`/`x_delta` stay the OLD sequence's for this one
        // tick -- `state_index`/`anim_cursor` already show idle, but the copy
        // does not run again until idle's own tail invocation next frame.
        // Measured (`golden.ndjson` frames 71-77, six full samples of idle
        // cell 0 once it does). Unlike `turn`'s two endings (discr-rxx.2),
        // which both rerun the tail immediately -- this one genuinely does
        // not, and player 2's struck-down landing (`p1_walk` frame 256's
        // neighbourhood) does not contradict it.
        enter_anim(player, idle_anim(who));
    }
}

/// The handler shape states 23, 26 and 31 share. ST `$10a72`, `$10c38`,
/// `$10dda` and player 2's `$c36a`, `$c52c`, `$c69a`.
///
/// A **variant of the animation tail**: it tests for the terminator *before*
/// copying, and on reaching it changes no state. It adds 3 to `$6cab` (the
/// player's control byte, `$ff` until then) and 1 to `$6c83`, the count of
/// finished end sequences (`$10aba` / `$c3b2`). The draw hook then counts
/// `$6cab` down to 0, where the dispatcher skips the player for good
/// (`$10eb2 tst.b $6cab; bpl`): [`Player::end_done`].
fn end_sequence(player: &mut Player) {
    let cells = anim_for(player.anim_base).map(|a| a.holds.len());
    if cells == Some(usize::from(player.anim_cell)) {
        player.end_done = true;
    } else {
        anim_tick(player);
    }
}

/// State 31, falling. ST `$10dda` / `$c69a`: every run sets this player's
/// lost flag (`st $6cac`) and then plays the sequence out. The other player's
/// won flag (`st $6d2d`) is set by [`crate::GameState`]'s dispatch. No input is
/// read, so the fall cannot be interrupted.
fn falling(player: &mut Player) {
    player.down = true;
    end_sequence(player);
}

/// The floor check after the passes of one main-loop iteration: `$10f16` for
/// player 1, `$c76c` for player 2. `bank` is the player's own floor.
///
/// It stores the cell (`+$10`; the far row is Y > 14 for player 1 and Y <= 58
/// for player 2) and, unless the player is in state 21, 22, 29, 30 or 31, tests
/// that cell's walk copy. On a hole it enters state 31 with the falling
/// sequence; the frame block is not copied until the handler first runs.
/// Returns whether the fall started. The sound is the caller's to report
/// ([`crate::Cue::Fall`]); the draw hook (`$6cce` / `$6d4e`) it also installs
/// is presentation, not modelled.
pub fn floor_check(player: &mut Player, who: PlayerId, bank: &[Tile; TILE_CELLS]) -> bool {
    let far_row = match who {
        PlayerId::One => player.world_y > FAR_ROW_Y,
        PlayerId::Two => player.world_y <= FAR_ROW_Y_P2,
    };
    player.grid_cell =
        GRID_CELL_BASE + column(player.world_x) + if far_row { GRID_CELL_FAR_ROW } else { 0 };
    if matches!(
        player.state_index,
        0x15 | 0x16 | 0x1d | 0x1e | STATE_FALLING
    ) {
        return false;
    }
    if bank
        .get(usize::from(player.grid_cell))
        .is_some_and(|t| t.walkable())
    {
        return false;
    }
    player.state_index = STATE_FALLING;
    let anim = match who {
        PlayerId::One => ANIM_P1_FALL,
        PlayerId::Two => ANIM_P2_FALL,
    };
    enter_anim(player, anim);
    true
}

/// Player 2's row boundary. ST `$c77c cmpi.w #$3a,$6d26; bgt`.
const FAR_ROW_Y_P2: i16 = 58;

/// State 23, out of energy. ST `$10a72`: an [`end_sequence`], so it is
/// terminal and counts once.
fn dead(player: &mut Player) {
    player.facing = STATE_DEAD;
    end_sequence(player);
}

/// State 17. ST `$1089a` / `$c192`: `bra` to the shared animation tail and
/// nothing else -- no stamp, no movement, no decision.
///
/// So all it does is run whatever sequence the state that entered it had
/// loaded, and **the sequence running out is what leaves it**. After a serve
/// that sequence is `$45f0`, five cells of four, shared with the state 15 that
/// preceded it: `golden.ndjson` spends twelve frames in state 15 and seven in
/// state 17 and then falls back to state 0 on frame 59.
fn stub(player: &mut Player, who: PlayerId) {
    run_out(player, who);
}

/// State 18, stepping across to intercept. ST `$c196`.
///
/// ```text
/// $c196  move.b #$12,$6d29                    ; not modelled
/// $c19c  if $6d5a is $4624 or $4634 -> commit, else just run the animation
/// $c1b4  btst #$7,(a0) ; beq out              ; fire must still be HELD
/// $c1bc  btst #$1,(a0) ; bne out              ; and down must not be
/// $c1c4  if $6d8a == $6d8c -> out             ; already at the disc cap
/// $c1d0  subq.w #6,$6d22                      ; six units left, in one step
/// $c1d4  animation $45f0
/// $c1e2  move.b #$f,$6d2e                     ; and into state 15, the throw
/// ```
///
/// `golden.ndjson` frames 39 -> 40 are exactly this: the cursor reaches `$4624`
/// and player 2 goes from `x` 63 to 57, in state 15.
///
/// **`who` matters here, and it did not used to be a parameter.** Player 1's
/// own copy of this handler is at `$1089e` (four bytes past the state-17
/// stub, which is why nothing had gone looking for it): `$108a4`/`$108b0`
/// gate on `$2c10`/`$2c20` where player 2 gates on `$4624`/`$4634` -- two
/// entirely different sequence tables, since each player's animation data
/// lives at its own addresses. The step itself is the same `subq.w #6` for
/// both. Before this fix, `intercept()` used player 2's release constants
/// unconditionally, so player 1 could stamp `$6ca9`, hold the intercept pose
/// and never commit -- silently, because `p1_walk.ndjson`'s frame 272-274
/// window (`discs_out == disc_cap` there, so the commit gate would have
/// bailed either way) ends exactly where player 1 first reaches state 18 and
/// never reaches a frame that would have told the two constants apart.
/// `// retract: see docs/disc-notes.md, Part 12 (discr-75o)`.
fn intercept(player: &mut Player, who: PlayerId, input: Input) {
    let (release_a, release_b) = intercept_release(who);
    let committing = player.anim_cursor == release_a || player.anim_cursor == release_b;
    if committing
        && input.fire_held
        && !input.dir.has(DirBits::DOWN)
        && player.discs_out != player.disc_cap
    {
        player.world_x -= INTERCEPT_STEP;
        // $c1d4-$c1e2: the throw's own sequence, then the state, then $c1e8's
        // bra into the tail -- so the entering tick advances it once like
        // every other fresh dispatch.
        player.state_index = STATE_THROW_STANDING;
        // $108dc for player 1, $c1d4 for player 2.
        let commit = match who {
            PlayerId::One => offense::ANIM_P1_AFTER_INTERCEPT,
            PlayerId::Two => ANIM_AFTER_INTERCEPT,
        };
        enter_anim(player, commit);
        anim_tick(player);
        return;
    }
    // $c1b0/$c1b8/$c1cc: every one of the three gates that is NOT the commit
    // (cursor off the checkpoint, fire not held, down held, or the disc cap
    // already reached) is a `bne`/`beq` to `$ac40` -- the shared tail runs
    // regardless, and running off its end is what returns an uncommitted
    // intercept to idle ($ac78).
    run_out(player, who);
}

/// The two animation-cursor checkpoints state 18 commits on, per player. ST
/// `$c19c`/`$c1a8` for player 2, `$108a4`/`$108b0` for player 1.
///
/// Player 1's first checkpoint (`$2c10`) is exactly `ANIM_P1_INTERCEPT`'s
/// fourth cell (`$2bfe + 3*6`), matching how player 2's `$4624` is
/// `ANIM_INTERCEPT`'s fourth cell (`$4612 + 3*6`) -- the same shape, cited
/// separately because inferring one from the other would be a guess, not a
/// measurement. Read live: `dumps/state5_hunt` (below) confirms the write
/// sites this function's callers rely on; the two checkpoints themselves are
/// disassembly-only, since no fixture or Hatari probe has driven player 1's
/// intercept to commit.
#[must_use]
const fn intercept_release(who: PlayerId) -> (u32, u32) {
    match who {
        PlayerId::One => (0x2c10, 0x2c20),
        PlayerId::Two => (INTERCEPT_RELEASE_A, INTERCEPT_RELEASE_B),
    }
}

/// The four throw states, whose handlers -- `$b3ee`, `$b4a0`, `$c068`, `$c0fe` --
/// all end in `bra $ac40`, the shared tail.
///
/// What they *decide* (whether the animation cursor has reached the release
/// frame) is in [`crate::GameState::tick`], because it builds a disc record.
/// What is here is the part every handler shares: the animation runs, and the
/// sequence ending drops the state back to 0.
///
/// States 3 and 4 also move the thrower: see [`smashing`].
fn throwing(player: &mut Player, who: PlayerId) {
    run_out(player, who);
}

/// The commonest handler shape in either table: stamp `player+$09` (done for
/// every state in [`step`]), run the animation, and let the sequence running out
/// drop the state back to 0 through the tail's own ending (`$f202`-`$f210`, or
/// `$ac8c` for player 2).
///
/// States 17, 27 and the four throw states are all exactly this, which is why
/// they share one function. What distinguishes the interesting states is what
/// they do *besides* this -- sink a row, commit to a throw, damage a tile.
fn run_out(player: &mut Player, who: PlayerId) {
    if anim_tick(player) == AnimStep::Ended {
        enter_anim(player, idle_anim(who));
        player.state_index = STATE_IDLE;
    }
}

/// The rows a knock upward pushes a player off from. ST `$10592 cmpi.w
/// #$19,$6ca6; bge` and `$be90 cmpi.w #$32,$6d26; ble`.
const BACK_ROW: i16 = 25;
const BACK_ROW_P2: i16 = 50;

/// State 12, knocked upward. ST `$1057c`, the mirror of [`struck_down`].
///
/// Each new animation cell pushes the player one row back (`$1059c`); from the
/// last row the push is over the edge, into a fall ([`BACK_ROW`]). Player 2's
/// copy is `$be7a`, the same mirror as state 11's.
fn struck_up(player: &mut Player, who: PlayerId) {
    player.facing = STATE_STRUCK_UP;
    if anim_advanced(player) {
        // $10592 / $be90: a player pushed again on their last row goes over
        // the back of the floor.
        let (over, step, fall) = match who {
            PlayerId::One => (player.world_y >= BACK_ROW, 1, ANIM_P1_FALL),
            PlayerId::Two => (
                player.world_y <= BACK_ROW_P2,
                -1,
                depth::ANIM_P2_EDGE_UP_FALL,
            ),
        };
        player.world_y += step;
        if over {
            // $105d2 / $bece: state 31 and nothing else.
            player.state_index = STATE_FALLING;
            enter_anim(player, fall);
            return;
        }
    }
    if anim_tick(player) == AnimStep::Ended {
        player.state_index = STATE_IDLE;
        // Same measured shape as `struck_down`'s ending: no discount.
        enter_anim(player, idle_anim(who));
    }
}

/// Player 1's hit test. ST `$10fd8`, called from the disc loop at `$a652`
/// **between the integration and the write-back**, which is why it takes the
/// three candidate coordinates and returns a possibly-modified `world_z`.
///
/// A disc that crosses the player's depth is offered first, if it is player 1's
/// own, to the catch states 18, 19 and 27 (`$1100c`-`$1102c`, `offense.rs`),
/// then to the body box. [`anticipate`] models the third path, the tail at
/// `$112f4`-`$1147a` every non-crossing and non-strike falls into, which is what
/// installs the steering hooks. An own disc that strikes knocks the player down
/// and bounces but takes no energy (`$1116e`).
///
/// Not modelled here: **states 7..10 are the shield** (`$11030`-`$11096`), a
/// second, wider box built from `$6cc6`/`$6cc8`, with `$110a6` adding `$6cc4`
/// to the disc's `vel_x`. `// UNKNOWN: see bd discr-b6x`.
///
/// The strike, transcribed:
///
/// ```text
/// $10fd8  tst.b $6cac ; bne out          ; already down
/// $10fe4  did the disc CROSS $6ca6 this frame, in its direction of travel?
/// $11030  state 7..10 -> the racket path instead
/// $110fc  x candidate inside [px - 8 + b0, px - 8 + b0 + 8 + b1]?
/// $11118  y candidate inside [99 + b2, 99 + b2 + b3]?
/// $11174  one point to the other side
/// $11178  energy -= the disc's +$16; below 0 it is clamped and $6cac is set
/// $111ce  neg.w ($0a,a5) ; d2 += it ; clr.l ($12,a5)
/// $111da  and then a state, chosen by the state it interrupted
/// ```
///
/// The energy path has two bonus branches (`$1117c` skips the subtraction when
/// the struck side holds code 4, a shield, and `$11188` applies it twice when
/// the thrower holds code 1). The caller applies both to the disc's damage:
/// [`crate::powers`].
#[must_use]
// The disc loop's four coordinates, the floor and the score it can add to.
#[allow(clippy::too_many_arguments)]
pub fn hit_test(
    player: &mut Player,
    disc: &mut DiscSlot,
    x_cand: i16,
    y_cand: i16,
    z_before: i16,
    z_cand: i16,
    own_bank: &[Tile; TILE_CELLS],
    record: &mut MatchRecord,
    events: &mut Vec<Event>,
) -> i16 {
    // $10fd8: a player already down is not hit again.
    if player.down {
        return z_cand;
    }

    // $10fe4-$11008: the disc must have crossed the player's depth this frame,
    // in the direction it is travelling. Two separate comparisons, not a range
    // test: where it WAS on the near side and where it WILL BE on the far one.
    let crossed = if disc.dir_kind >= 0 {
        z_before < player.world_y && z_cand >= player.world_y
    } else {
        z_before > player.world_y && z_cand <= player.world_y
    };
    if !crossed {
        // $10fee/$10ff6/$11000/$11008 all branch to $112f4, the cascade.
        anticipate(player, PlayerId::One, disc, x_cand, z_cand, own_bank);
        return z_cand;
    }

    // $1100c-$1102c: a disc of its own is first offered to the catch states.
    if disc.aim == PlayerId::One && offense::catch_own(player, disc, x_cand) {
        return z_cand;
    }

    // $11030: in states 7..10 the shield is tried first; a disc it does not
    // cover goes to the body box.
    if let Some(z) = shield::deflect(
        player,
        PlayerId::One,
        disc,
        x_cand,
        z_cand,
        record.mode,
        events,
    ) {
        return z;
    }

    // $110fc-$1112c: the body box, whose four words come out of the current
    // animation cell (see Player::hit_box).
    let [b0, b1, b2, b3] = player.hit_box;
    let left = player.world_x - 8 + b0;
    let right = left + 8 + b1;
    let bottom = crate::disc::PLAYER_HEIGHT_REF + b2;
    // $11108/$11114/$11122 and the fourth: every miss goes to $112f4 too.
    if x_cand < left || x_cand > right || y_cand < bottom || y_cand > bottom + b3 {
        anticipate(player, PlayerId::One, disc, x_cand, z_cand, own_bank);
        return z_cand;
    }

    // $11130 beq $110ee: in the victory sequence the disc only comes back --
    // no damage, no point, no sound, no knock-down.
    if player.state_index == STATE_WON {
        return bounce(disc, z_cand);
    }
    events.push(Event::Sound(Cue::Struck)); // $1115e

    // $1116e-$111c6: only one owner value takes damage -- raw owner 0 docks
    // player 1, per discr-ovl.8's settled polarity that is PlayerId::Two.
    if disc.aim == PlayerId::Two {
        // $11174: player 2 scores, shield or not.
        record.award_point(PlayerId::Two);
        player.energy -= disc.damage;
        if player.energy < 0 {
            player.energy = 0;
            // $111ca st $6cac.
            player.down = true;
        }
    }

    // $111ce-$111d6: the disc bounces, and the bounce is applied to the
    // candidate the disc loop is about to write back.
    disc.dir_kind = disc.dir_kind.wrapping_neg();
    let z = z_cand + disc.dir_kind;
    disc.hook = crate::SteerHook::None;

    match player.state_index {
        // $111da-$11208: interrupting a walk or a turn keeps the state and only
        // touches two fields this crate does not model ($6cce, $6cd2)...
        1 | 2 | 3 | 4 | 0x15 | 0x16 => {
            // ...except $11256, which forces an outgoing disc to dir_kind +1.
            if disc.dir_kind >= 0 {
                disc.dir_kind = 1;
            }
        }
        // $11210: still travelling away -> knocked upward.
        _ if disc.dir_kind < 0 => {
            player.state_index = STATE_STRUCK_UP;
            enter_anim(player, ANIM_STRUCK_UP);
        }
        // $11226: knocked down, and the disc leaves at exactly +1.
        _ => {
            player.state_index = STATE_STRUCK_DOWN;
            enter_anim(player, ANIM_STRUCK_DOWN);
            // $1123a: move.w #$0001,($000a,a5).
            disc.dir_kind = 1;
        }
    }
    z
}

/// `$110ee` / `$c926`: the disc turns round off a body, and that is all.
fn bounce(disc: &mut DiscSlot, z_cand: i16) -> i16 {
    disc.dir_kind = disc.dir_kind.wrapping_neg();
    disc.hook = SteerHook::None;
    z_cand + disc.dir_kind
}

/// ST state 17: a four-byte stub, `$1089a bra $f1c4` / `$c192 bra $ac40`. Its
/// handler has no body at all.
pub const STATE_STUB: u8 = 0x11;

/// ST state 3: the running smash to the left (`$fa0c` / `$b3ee`).
pub const STATE_SMASH_LEFT: u8 = 3;

/// ST state 4: the running smash to the right (`$fabe` / `$b4a0`).
pub const STATE_SMASH_RIGHT: u8 = 4;

/// Does this state's handler stamp its own index into `player+$09`?
///
/// **Derived, not assumed.** Reading the first instruction of all 64 handlers --
/// 32 per player -- gives the same answer for both tables: 28 open with
/// `move.b #<their own index>,player+$09`, and exactly three do not.
///
/// | state | first instruction | why |
/// |---|---|---|
/// | 3 | `$fa0c` / `$b3ee` `cmpi.b #$3,player+$09` | it **reads** the byte as a latch: "have I already committed this smash?" |
/// | 4 | `$fabe` / `$b4a0` `cmpi.b #$4,player+$09` | the same, mirrored |
/// | 17 | `$1089a` / `$c192` `bra` | the stub, no body |
///
/// State 0 is not in either table at all -- its inline path *clears* the byte,
/// and only when the whole input byte is zero.
///
/// This was got wrong twice before it was measured: first as "every handler
/// stamps" (Part 10f), then as "every handler except 17" (Part 10g). Both were
/// right about most states and wrong about the ones the fixtures spend time in.
#[must_use]
pub const fn stamps_facing(state: u8) -> bool {
    !matches!(
        state,
        STATE_IDLE | STATE_SMASH_LEFT | STATE_SMASH_RIGHT | STATE_STUB
    )
}

/// The wind-up slide's per-frame step. ST `$b3f6 subq.w #1` / `$b4a8 addq.w #1`.
pub const SMASH_SLIDE: i16 = 1;

/// The jump it makes at one animation frame. ST `$b404 subi.w #$a` /
/// `$b4b6 addi.w #$a`.
pub const SMASH_LUNGE: i16 = 0x0a;

/// The animation cursor player 2's left smash lunges on. ST `$b3fa cmpi.l #$4742`.
pub const SMASH_LUNGE_LEFT_AT: u32 = 0x4742;

/// And a right one. ST `$b4ac cmpi.l #$4708`.
pub const SMASH_LUNGE_RIGHT_AT: u32 = 0x4708;

/// How much room a running smash needs in the direction it is already walking.
/// ST `$ae94 subi.w #$26` / `$aef4 addi.w #$26`.
pub const SMASH_PROBE: i16 = 0x26;

/// The two animation cursor values player 2's state 18 commits on. ST
/// `$c19c` / `$c1a8`. Player 1's own pair is different -- see
/// [`intercept_release`].
pub const INTERCEPT_RELEASE_A: u32 = 0x4624;
/// The other one.
pub const INTERCEPT_RELEASE_B: u32 = 0x4634;

/// How far the intercept steps, in one move. ST `$c1d0`: `subq.w #6,$6d22`.
pub const INTERCEPT_STEP: i16 = 6;

/// The throw state that steps RIGHT. ST `$c1e2` and `$ae1c`.
pub const STATE_THROW_STANDING: u8 = 0x0f;

/// The throw state that steps LEFT. ST `$ae7e`.
pub const STATE_THROW_LEFT: u8 = 0x10;

/// The catch window's half-width from `$6d22`, for state 18. ST `$ca9a`.
pub const CATCH_WIDTH_INTERCEPT: i16 = 0x1a;

/// State 27's is asymmetric: `$cb0a` subtracts `$10` and `$cb14` adds `$20`.
pub const CATCH_LOW_REACH: i16 = 0x10;
/// The other half of state 27's window. ST `$cb14`.
pub const CATCH_HIGH_REACH: i16 = 0x20;

/// Player 2's hit test, `$c826`. Called from the disc loop at `$a656`, right
/// after player 1's, and like it takes the candidate coordinates because it
/// runs before the write-back.
///
/// Structurally it is `$10fd8` with a tail. The head is the same crossing test
/// and the same owner check; what is different is that three of player 2's own
/// states get a **catch** window of their own before the body box is reached:
///
/// ```text
/// $c860  state $12 -> $ca96     ; the intercept's catch
/// $c86a  state $13 -> $cad0     ; (not modelled -- no fixture reaches it)
/// $c874  state $1b -> $cb06     ; the reach's catch
/// $c87e  states 7..10 -> the racket path, not modelled
/// $c934  otherwise the body box, the mirror of $110fc, not modelled
/// ```
///
/// A catch is two instructions: `addq.b #4,($10,a5)` retires the disc and
/// `subq.w #1,$6d8a` drops the thrower's live count. Missing it
/// (`$cab8`/`$cb28`) drops through to the strike instead -- which is the
/// game: reach for a disc, miss, and it hits you.
///
/// Returns the possibly-modified `world_z`. Only the catch and the anticipation
/// tail are modelled; everything else returns the candidate unchanged.
/// `// UNKNOWN: see bd discr-b6x`.
#[allow(clippy::too_many_arguments)]
pub fn p2_hit_test(
    player: &mut Player,
    disc: &mut DiscSlot,
    x_cand: i16,
    z_before: i16,
    z_cand: i16,
    own_bank: &[Tile; TILE_CELLS],
    record: &mut MatchRecord,
    events: &mut Vec<Event>,
) -> i16 {
    // $c826: a player already out does not catch.
    if player.down {
        return z_cand;
    }

    // $c82e-$c856: exactly $10fd8's crossing test against its own depth.
    let crossed = if disc.dir_kind >= 0 {
        z_before < player.world_y && z_cand >= player.world_y
    } else {
        z_before > player.world_y && z_cand <= player.world_y
    };
    if !crossed {
        // $cb2c: no crossing this frame, so try to anticipate one.
        anticipate(player, PlayerId::Two, disc, x_cand, z_cand, own_bank);
        return z_cand;
    }

    // $c85a-$c87a: only one owner value gets the catch states, and a state
    // that is not one of the three falls through to $c87e like the other
    // owner does. Raw owner 0 (player 2's own serve) is the one that opens a
    // catch window here, per discr-ovl.8's settled polarity PlayerId::Two.
    let catch_window = if disc.aim == PlayerId::Two {
        match player.state_index {
            // $ca96, the intercept's catch.
            STATE_INTERCEPT => {
                let lo = player.world_x - CATCH_WIDTH_INTERCEPT;
                Some((lo, lo + CATCH_WIDTH_INTERCEPT))
            }
            // $cb06, the reach's -- an asymmetric window, $10 below and $20 above.
            STATE_REACH => {
                let lo = player.world_x - CATCH_LOW_REACH;
                Some((lo, lo + CATCH_HIGH_REACH))
            }
            // $cad0, state 19's: to the right of the player only.
            STATE_CATCH19 => Some((player.world_x, player.world_x + CATCH_WIDTH_INTERCEPT)),
            _ => None,
        }
    } else {
        None
    };

    if let Some((lo, hi)) = catch_window {
        let caught = (lo..=hi).contains(&x_cand);
        if caught {
            // $caae / $cb1e, then $cab2 / $cb22.
            disc.active = disc.active.wrapping_add(crate::disc::ACTIVE_RETIRE_STEP);
            player.discs_out = player.discs_out.saturating_sub(1);
        } else {
            // $cab8 / $caee / $cb28: a missed catch goes on to the strike,
            // and states 18 and 19 load their recovery and state 17 on the way.
            let missed = match player.state_index {
                STATE_INTERCEPT => Some(ANIM_MISSED_CATCH),
                STATE_CATCH19 => Some(seq::ANIM_P2_MISSED_CATCH19),
                _ => None,
            };
            if let Some(anim) = missed {
                player.state_index = STATE_AFTER_CATCH;
                enter_anim(player, anim);
            }
            return strike(player, disc, x_cand, z_cand, own_bank, record, events);
        }
        return z_cand;
    }

    // $c87e: in states 7..10 the shield is tried first; a disc it does not
    // cover, and every other state, goes to the body box.
    if let Some(z) = shield::deflect(
        player,
        PlayerId::Two,
        disc,
        x_cand,
        z_cand,
        record.mode,
        events,
    ) {
        return z;
    }
    strike(player, disc, x_cand, z_cand, own_bank, record, events)
}

/// Player 2's strike, `$c934`-`$ca10`: the mirror of [`hit_test`]'s body box.
///
/// Same four comparisons against the same animation-derived hit box, and the
/// same bounce. Two asymmetries with player 1's, both real and both transcribed
/// rather than assumed:
///
/// * **the owner gate is inverted.** `$1116e tst.b ($11,a5); bne` skips player
///   1's energy when the owner byte is non-zero; `$c9a6 tst.b ($11,a5); beq`
///   skips player 2's when it is zero. So the owner says whose energy is at
///   risk -- 0 docks player 1, anything else docks player 2.
/// * **the energies are at different offsets**: `$11178` reads `player+$76` and
///   `$c9b0` reads `player+$74`. The records are otherwise mirrored, so this is
///   a trap; emitting `+$76` for both reported player 2's energy as a constant
///   0 for four parts of this project.
///
/// A miss falls through to `$cb2c`, the anticipation cascade -- so a disc that
/// crosses player 2's depth and neither is caught nor connects is one player 2
/// starts tracking instead.
fn strike(
    player: &mut Player,
    disc: &mut DiscSlot,
    x_cand: i16,
    z_cand: i16,
    own_bank: &[Tile; TILE_CELLS],
    record: &mut MatchRecord,
    events: &mut Vec<Event>,
) -> i16 {
    // $c934-$c964: the body box, from the current animation cell.
    let [b0, b1, b2, b3] = player.hit_box;
    let left = player.world_x - 8 + b0;
    let bottom = crate::disc::PLAYER_HEIGHT_REF + b2;
    if x_cand < left
        || x_cand > left + 8 + b1
        || disc.world_y < bottom
        || disc.world_y > bottom + b3
    {
        // $c940 and the three after it all branch to $cb2c.
        anticipate(player, PlayerId::Two, disc, x_cand, z_cand, own_bank);
        return z_cand;
    }

    // $c968 beq $c926: player 1's $110ee, for player 2.
    if player.state_index == STATE_WON {
        return bounce(disc, z_cand);
    }
    events.push(Event::Sound(Cue::Struck)); // $c996

    // $c9a6-$ca02, the inverted owner gate: raw owner non-zero docks player 2,
    // which is PlayerId::One under discr-ovl.8's settled polarity.
    if disc.aim != PlayerId::Two {
        // $c9ac: player 1 scores, shield or not.
        record.award_point(PlayerId::One);
        player.energy -= disc.damage;
        if player.energy < 0 {
            player.energy = 0;
            player.down = true;
        }
    }

    // $ca06-$ca0e: the bounce, applied to the candidate the loop writes back.
    disc.dir_kind = disc.dir_kind.wrapping_neg();
    disc.hook = SteerHook::None;
    let z = z_cand + disc.dir_kind;

    // $ca12-$ca78: the knock-down cascade, and it tests the ALREADY-NEGATED
    // dir_kind. The mirror of `$111da`'s, with the polarity flipped on both
    // arms -- player 1 goes UP on a negative dir_kind and player 2 goes DOWN.
    match player.state_index {
        // $ca12-$ca40 -> $ca7a: interrupting a walk, a turn or a throw keeps
        // the state and touches two fields this crate does not model ($6d4e,
        // $6d52) -- except $ca8e, the mirror of $11256.
        1 | 2 | 3 | 4 | 0x15 | 0x16 => {
            if disc.dir_kind < 0 {
                disc.dir_kind = -1;
            }
        }
        // $ca42 bmi $ca5e: still travelling away from player 1 -> state 11,
        // and the disc leaves at exactly -1 ($ca72).
        _ if disc.dir_kind < 0 => {
            player.state_index = STATE_STRUCK_DOWN;
            enter_anim(player, ANIM_P2_STRUCK_DOWN);
            disc.dir_kind = -1;
        }
        // $ca48: knocked the other way, and nothing is forced.
        _ => {
            player.state_index = STATE_STRUCK_UP;
            enter_anim(player, ANIM_P2_STRUCK_UP);
        }
    }
    z
}

/// The state a missed intercept drops into. ST `$cac6`: `move.b #$11,$6d2e` --
/// the same state a completed throw goes to, which is [`STATE_STUB`].
pub const STATE_AFTER_CATCH: u8 = STATE_STUB;

/// ST state 18: stepping across to intercept (`$c6ec` entry 18, `$c196`).
pub const STATE_INTERCEPT: u8 = 0x12;

/// ST state 27: reaching for a disc without moving (`$c6ec` entry 27).
pub const STATE_REACH: u8 = 0x1b;

/// ST state 19: stepping across to a disc on the RIGHT (`$108f4`), entered by
/// [`anticipate`]'s right-hand branch (`$cc98` / `$1145c`). The mirror of
/// [`STATE_INTERCEPT`]'s commit (`$1089e`/`$c196`): same four gates, but it
/// commits to [`STATE_THROW_LEFT`] (`$10940 move.b #$10,$6cae`) and steps
/// `world_x` the other way (`$1092e addq.w #6`).
pub const STATE_CATCH19: u8 = 0x13;

/// The two animation-cursor checkpoints state 19 commits on. ST
/// `$108fa`/`$10906`. Player 1's `STATE_INTERCEPT` checkpoints are `$2c10`/
/// `$2c20` -- a different pair again, confirming each committing state reads
/// its own two-cell window rather than sharing one.
pub const CATCH19_RELEASE_A: u32 = 0x2c3c;
/// The other one. ST `$10906`.
pub const CATCH19_RELEASE_B: u32 = 0x2c4c;

/// How far state 19 steps on commit, and which way. ST `$1092e addq.w #6,$6ca2`
/// -- the opposite sign from `INTERCEPT_STEP`'s `subq.w #6`.
pub const CATCH19_STEP: i16 = 6;

/// State 19, the other catch/commit state. ST `$108f4`, `$c1ec` for player 2.
///
/// ```text
/// $108fa  if $6cda is $2c3c or $2c4c -> commit    ($c1f2: $4650 / $4660)
/// $10912  btst #$7,(a0) ; beq tail        ; fire must be HELD
/// $1091a  btst #$1,(a0) ; bne tail        ; down must not be
/// $10922  if $6d0a == $6d0c -> tail       ; a disc must be available
/// $1092e  addq.w #6,$6ca2                 ; six units RIGHT, in one step
/// $10932  animation $2bb4                 ($c22a: $45c8)
/// $10940  move.b #$10,$6cae               ; and straight into state 16
/// ```
///
/// Gate-for-gate the same shape as [`intercept`]. Every exit runs the tail, so
/// a pose that does not commit ends in state 0.
fn catch19(player: &mut Player, who: PlayerId, input: Input) {
    let (release_a, release_b, commit) = match who {
        PlayerId::One => (CATCH19_RELEASE_A, CATCH19_RELEASE_B, ANIM_P1_CATCH19_COMMIT),
        PlayerId::Two => (0x4650, 0x4660, seq::ANIM_P2_CATCH19_COMMIT),
    };
    if (player.anim_cursor == release_a || player.anim_cursor == release_b)
        && input.fire_held
        && !input.dir.has(DirBits::DOWN)
        && player.discs_out != player.disc_cap
    {
        player.world_x += CATCH19_STEP;
        player.state_index = STATE_THROW_LEFT;
        enter_anim(player, commit);
        anim_tick(player);
        return;
    }
    run_out(player, who);
}

/// The reach the bonus code 5 substitutes for [`Player::reach`]. ST `$cb5e`.
pub const BONUS_REACH: i16 = 0x32;

/// The anticipation cascade: `$cb2c`-`$cc9a` for player 2, `$112f4`-`$1147a`
/// for player 1. The tail of both hit tests, and **what installs all four
/// steering hooks** -- bd discr-ovl.1 from both sides.
///
/// Every non-crossing and every body-box miss branches here (`$10fee`, `$10ff6`,
/// `$11000`, `$11008`, `$11108`, `$11114`, `$11122`, ... all `-> $112f4`), so a
/// disc that fails to hit a player is a disc that player starts tracking.
///
/// ```text
/// player 2 ($cb2c)                      player 1 ($112f4)
/// -----------------------------------   -----------------------------------
/// only from state 0, facing != 7, and   the same two gates ($112f4, $112fc)
///   a disc owned by the other value
/// dir_kind > 0 (bmi/beq exit)           dir_kind < 0 (bpl exit)
/// owner byte == 0 (bne exit)            owner byte != 0 (beq exit)
/// d5 = depth - reach   ($cb52)          d5 = depth + reach   ($11316)
///   or - $32 under bonus code 5           or + $32, on $6d1c not $6d9a
/// exit if the disc is shallower         exit if the disc is DEEPER ($11330)
/// INSTALL $a7d8  ($cb70)                INSTALL $a78e  ($11334)
/// narrow window [depth-$c, depth-$a]    narrow window [depth+$a, depth+$c]
/// REACH:     $466a, state $1b ($cbae)   REACH:     $2c56, state $1b ($11372)
/// INTERCEPT: $4612, state $12 ($cc1e)   INTERCEPT: $2bfe, state $12 ($113e2)
///                                                  and hook $a71a
/// ```
///
/// So the **depth axis mirrors and the X axis does not**. The ladder on the
/// disc's X relative to `own_x - 3` is the same seven constants for both
/// players -- `$c`/`$18` to the right, `$f`/`$22` to the left, a `$c` probe
/// either way -- because X is the same direction for both of them and depth is
/// not. Reading player 1's half after transcribing player 2's, that was the only
/// surprise: three sign flips and a different bonus word, and everything else
/// byte for byte.
///
/// The choice between the two responses is a genuine little decision: **step
/// across only if the cell twelve units over is somewhere you could stand** --
/// either it is the cell you are already on, or its type is non-zero in your own
/// bank (`$cc02`/`$cc10`, `$113c6`/`$113d4`). Otherwise just reach.
///
/// `--watch` over `tests/fixtures/tile_damage.ndjson` counts player 2's three
/// outcomes: `$cb70` installs [`SteerHook::AtP2Wide`] 28 times, `$cbae` reaches
/// once, `$cc1e` steps across once. Player 1's first observed use is `p1_walk`
/// frame 272.
///
/// Not modelled: `$cc3a clr.b $6d28` and its player-1 counterpart.
/// `// UNKNOWN: see bd discr-b6x`.
pub fn anticipate(
    player: &mut Player,
    who: PlayerId,
    disc: &mut DiscSlot,
    x_cand: i16,
    z_cand: i16,
    own_bank: &[Tile; TILE_CELLS],
) {
    // $cb2c-$cb4e / $112f4-$11312: four gates, all of them exits.
    if player.state_index != STATE_IDLE || player.facing == RACKET_FACING {
        return;
    }
    // $cb3e/$cb46 vs $11306: the disc must be travelling AWAY from this player,
    // and "away" is the opposite sign for each of them.
    let away = match who {
        PlayerId::One => disc.dir_kind < 0,
        PlayerId::Two => disc.dir_kind > 0,
    };
    // $cb4a bne vs $1130e beq: and the disc must still be charged to this
    // player's OWN ledger (raw owner, not who is about to touch it -- see
    // reports/part12-owner.md). Before discr-ovl.8's flip this was two
    // hand-tuned arms (`aim != One` / `aim == One`) because `disc.aim` and
    // `who` disagreed on what `PlayerId::One` meant; now both are
    // real-player-consistent and the gate collapses to one comparison.
    let theirs = disc.aim == who;
    if !away || !theirs {
        return;
    }

    // $cb52-$cb6a / $11316-$11330: the tracking window's near edge. Long reach
    // (`$6d9a`/`$6d1c` == 5) is already in `reach`: [`crate::powers::reach`].
    let reach = player.reach;
    let (sign, near) = match who {
        PlayerId::One => (1, player.world_y + reach),
        PlayerId::Two => (-1, player.world_y - reach),
    };
    // The disc must be at least this deep, measured along each player's own
    // sense of deep: $cb6a exits when shallower, $11330 when deeper.
    if (z_cand - near) * sign > 0 {
        return;
    }

    // $cb70 / $11334: from here on the disc is tracked, whatever else happens.
    disc.hook = match who {
        PlayerId::One => SteerHook::AtP1Wide,
        PlayerId::Two => SteerHook::AtP2Wide,
    };

    // $cb78-$cb9a / $1133c-$1135e: and a narrow window inside that, two units
    // deep, on the near side of the player.
    let inner = near - sign * reach + sign * 0x0c;
    if (z_cand - inner) * sign > 0 {
        return;
    }
    if (z_cand - (inner - sign * 2)) * sign < 0 {
        return;
    }

    // $cb9e-$cc9a / $11362-$1147a: the X ladder, mirrored either side of
    // own_x - 3 and IDENTICAL for the two players.
    let pivot = player.world_x - 3;
    let step_across = if x_cand > pivot {
        // $cc40 / $11404: the right-hand half. Untested for player 2 -- neither
        // fixture puts a disc to its right at the moment it starts tracking.
        if x_cand <= pivot + 0x0c {
            false
        } else if x_cand > pivot + 0x0c + 0x18 {
            return;
        } else {
            let probe = player.world_x + 0x0c;
            probe <= 0x98 && can_stand(player, who, probe, own_bank)
        }
    } else if x_cand == pivot {
        // $cbaa / $1136e: dead on the pivot -- reach, do not step.
        false
    } else {
        // $cbcc / $11390: the left-hand half, which is the one every observed
        // case takes.
        if x_cand >= pivot - 0x0f {
            false
        } else if x_cand < pivot - 0x0f - 0x22 {
            return;
        } else {
            let probe = player.world_x - 0x0c;
            probe >= 8 && can_stand(player, who, probe, own_bank)
        }
    };

    if step_across && x_cand > pivot {
        // $cc98-$ccb8 / $1145c-$11478: a disc on the RIGHT is state 19, not 18.
        let (hook, anim) = match who {
            PlayerId::One => (SteerHook::AtP1Right, offense::ANIM_P1_CATCH19),
            PlayerId::Two => (SteerHook::AtP2Right, seq::ANIM_P2_CATCH19),
        };
        disc.hook = hook;
        player.state_index = STATE_CATCH19;
        player.threw_left = true;
        enter_anim(player, anim);
    } else if step_across {
        // $cc1e-$cc34 / $113e2-$113fe.
        // $cc3a / $113fe.
        player.threw_left = false;
        disc.hook = match who {
            PlayerId::One => SteerHook::AtP1,
            PlayerId::Two => SteerHook::AtP2Deep,
        };
        player.state_index = STATE_INTERCEPT;
        enter_anim(player, intercept_anim(who));
        // $cc3e: `rts`, NOT a `bra $ac40` -- this dispatch (called from the
        // disc loop, `$a4ea`, ahead of the player control dispatch in the
        // same VBL: `GameState::update` mirrors that order) does not itself
        // run the tail. `intercept`'s own per-frame handler does, on the very
        // same tick (state_index is already 18 by the time `player::step`
        // runs), which is what performs the `$f1ca` copy -- adding a second
        // tick here double-advances the hold. Measured: `golden.ndjson`
        // frame 22 (discr-rxx.2).
    } else {
        // $cbae-$cbc4 / $11372-$11388: the wide hook stays installed. Same
        // reasoning as the intercept arm: `run_out` (state 27's own handler)
        // ticks unconditionally on the same tick, so this needs no tick of
        // its own.
        player.state_index = STATE_REACH;
        enter_anim(player, reach_anim(who));
    }
}

/// The `facing` value that locks a player out of anticipating. ST `$cb34
/// cmpi.b #$7,$6d29` / `$112fc cmpi.b #$7,$6ca9`.
pub const RACKET_FACING: u8 = 7;

/// The sequence [`STATE_INTERCEPT`] enters. ST `$cc26` / `$113ea`.
const fn intercept_anim(who: PlayerId) -> Anim {
    match who {
        PlayerId::One => ANIM_P1_INTERCEPT,
        PlayerId::Two => ANIM_INTERCEPT,
    }
}

/// The sequence [`STATE_REACH`] enters. ST `$cbb6` / `$1137a`.
const fn reach_anim(who: PlayerId) -> Anim {
    match who {
        PlayerId::One => ANIM_P1_REACH,
        PlayerId::Two => ANIM_REACH,
    }
}

/// May this player step onto the cell `probe_x` units along? ST `$f60a`-`$f64a`
/// for player 1 and `$afea`-`$b022` for player 2.
///
/// The two are the same shape and differ in exactly three constants, worth
/// tabulating because guessing at any of them gets it wrong:
///
/// | | player 1 (`$f60a`) | player 2 (`$afea`) |
/// |---|---|---|
/// | probe distance | `-$18` = 24 | the same |
/// | off-arena bail | `cmp.w #$8; blt` -> **blocked** | the same |
/// | far-row test | `+4` when `$6ca6` **>** `$e` (14) | `+4` when `$6d26` **<=** `$3a` (58) |
/// | own-cell shortcut | `cmp.w $6cb0; beq` -> walkable | `cmp.w $6d30` |
/// | bank | `$7616` | `$7596` |
///
/// The far-row test's **polarity is inverted** between them, and both happen to
/// add 4 for the depths the fixtures use -- player 1 at 18, player 2 at 54 -- so
/// it is invisible in the data and would only bite a player at an unusual depth.
///
/// Two things this crate used to get wrong, both of which mattered:
///
/// * it **clamped** the probe into the walkable range instead of bailing, so an
///   off-arena probe read a cell rather than blocking;
/// * it had **no own-cell shortcut**, so a player standing on a collapsed cell
///   could not step off it -- which is why switching to the right bank on its
///   own made two fixtures worse instead of better.
///
/// The answer is the walk handlers' `d2` flag. It does not stop the player:
/// its only consumer is the animation tail, which holds the current cell while
/// the spot is blocked (`$f78e`, `$f9a4`, `$b170`, `$b386`).
///
/// Cell 16 (far row, rightmost column) is the bank's last entry, tile 8's walk
/// copy: `$7696` for player 1, `$7616` for player 2 (see [`TILE_CELLS`]).
#[must_use]
pub fn walk_probe(
    player: &Player,
    who: PlayerId,
    probe_x: i16,
    own_bank: &[Tile; TILE_CELLS],
) -> bool {
    // $f612 / $aff2: off the arena is blocked, not clamped.
    // $f826 / $b208: `cmp.w #$98; bgt` -- 152 itself is still on the floor.
    if !(WALK_X_MIN..=WALK_X_MAX).contains(&probe_x) {
        return false;
    }
    let mut cell = usize::from(column(probe_x)) + GRID_CELL_BASE as usize;
    let far = match who {
        // $f624: cmpi.w #$e,$6ca6 ; ble skip.
        PlayerId::One => player.world_y > FAR_ROW_Y,
        // $b004: cmpi.w #$3a,$6d26 ; bgt skip -- the other way round.
        PlayerId::Two => player.world_y <= 0x3a,
    };
    if far {
        cell += GRID_CELL_FAR_ROW as usize;
    }
    // $f630 / $b010: the cell you are already on is always steppable.
    if cell == player.grid_cell as usize {
        return true;
    }
    // $f63e / $b01e: tst.w on that player's OWN bank.
    own_bank.get(cell).is_some_and(|t| t.walkable())
}

/// `$cc02`/`$cc10`: is the cell over there one this player could stand on?
///
/// True when it is the cell they are already on, or when its type word is
/// non-zero in their own bank. `$cc16` (0) means reach, `$cc1a` (-1) step.
fn can_stand(player: &Player, who: PlayerId, probe_x: i16, own_bank: &[Tile; TILE_CELLS]) -> bool {
    // $add2 / $ae36: the probe is rejected outright outside the arena.
    if !(8..=0x98).contains(&probe_x) {
        return false;
    }
    let mut cell = usize::from(column(probe_x)) + GRID_CELL_BASE as usize;
    // The far-row threshold, and the two players disagree on the number and on
    // the direction: player 1 adds the row when `$6ca6 > 14` ($113ba `ble`
    // skips), player 2 when `$6d26 <= 58` ($ade4, $cbf6 `bgt` skips).
    let far = match who {
        PlayerId::One => player.world_y > FAR_ROW_Y,
        PlayerId::Two => player.world_y <= FAR_ROW_Y_P2,
    };
    if far {
        cell += GRID_CELL_FAR_ROW as usize;
    }
    cell == player.grid_cell as usize
        || own_bank
            .get(cell)
            .is_some_and(|t| t.tile_type != TILE_TYPE_DESTROYED)
}

/// How far the idle-path throw steps before it throws. ST `$ae84` / `$ae22`.
pub const THROW_SIDESTEP: i16 = 4;

/// How far to either side it probes. ST `$adce` / `$ae32`.
pub const THROW_PROBE: i16 = 0x0d;

/// Player 2's idle-path throw decision. ST `$ad82`-`$ae2a`.
///
/// ```text
/// $ad82  cmpi.b #$80,(a0) ; beq out    ; fire ALONE does nothing
/// $ad8a  btst #$1,(a0) ; bne $af50     ; down+fire goes elsewhere
/// $ad92  if $6d8a >= $6d8c -> out      ; already at the disc cap
/// $ad9e  if $6d29 is 1 or 2 -> $ae90 / $aef0
/// $adb2  btst #$2,(a0) ; bne $adca     ; LEFT held  -> probe RIGHT
/// $adba  btst #$3,(a0) ; bne $ae2e     ; RIGHT held -> probe LEFT
/// $adc2  tst.b $6d28 ; bne $ae2e       ; neither: the last throw's side picks
/// $ae70  state 16: sequence $45c2, x -= 4, st  $6d28      ; step LEFT
/// $ae0e  state 15: sequence $45ea, x += 4, clr $6d28      ; step RIGHT
/// ```
///
/// The two probe arms reach state 16 from **opposite** outcomes, which reads as
/// one rule rather than two: probing right and finding nowhere to go means go
/// left, and probing left and finding somewhere to go also means go left.
///
/// The row threshold inside [`can_stand`] is `$3a` = 58, and `$ade4 bgt` skips
/// the `+4`: at player 2's usual depth of 54 the probe looks at the cell
/// `4` further on than `player+$10`. Reading that threshold as the movement
/// code's 14 made an earlier attempt at this disagree with the trace.
///
/// `$af50` (down+fire) is the shield, and a `$6d29` of 1 or 2 is the running
/// smash (`$ae90`/`$aef0`).
fn p2_throw_choice(player: &mut Player, input: Input, own_bank: &[Tile; TILE_CELLS]) {
    // $ad82: exactly $80 -- fire with no direction -- picks no throw, but
    // still falls through to `bra $ac40` (the tail runs regardless). Missing
    // this left `hit_box`/`x_delta` frozen at whatever the last throw left
    // them for any all-fire frame -- `tile_damage.ndjson` frame 60 (the AI
    // holding `$80` right after a throw, Part 10j) is where discr-rxx.2
    // caught it: `world_x` moved correctly (idle's own `x_delta` consumption
    // is a separate, already-correct step above this handler in `idle`) but
    // `hit_box` stayed stale.
    if input.dir == DirBits(0) {
        run_out(player, PlayerId::Two);
        return;
    }
    // $ad8a: fire+down raises the shield.
    if input.dir.has(DirBits::DOWN) {
        shield::enter(player, PlayerId::Two, input, own_bank);
        return;
    }
    // $ad92: already at the disc cap -- `bge $ac40`, the tail still runs.
    if player.discs_out >= player.disc_cap {
        run_out(player, PlayerId::Two);
        return;
    }
    // $ad9e/$ada8: a walk's stamp still in $6d29 picks the running smash.
    let walking = matches!(player.facing, FACING_LEFT | FACING_RIGHT).then_some(player.facing);
    if walking.is_some_and(|w| smash_choice(player, w, own_bank)) {
        return;
    }

    // With no room to run, $aed0 goes to $adca (walking left) and $af30 to
    // $ae2e (walking right).
    let probe_right = if let Some(w) = walking {
        w == FACING_LEFT
    } else if input.dir.has(DirBits::LEFT) {
        true
    } else if input.dir.has(DirBits::RIGHT) {
        false
    } else {
        !player.threw_left
    };
    let offset = if probe_right {
        THROW_PROBE
    } else {
        -THROW_PROBE
    };
    let standable = can_stand(player, PlayerId::Two, player.world_x + offset, own_bank);

    if standable != probe_right {
        // $ae70: step left and throw.
        player.world_x -= THROW_SIDESTEP;
        player.state_index = STATE_THROW_LEFT;
        player.threw_left = true;
        enter_anim(player, ANIM_P2_THROW_LEFT);
    } else {
        // $ae0e: step right and throw.
        player.world_x += THROW_SIDESTEP;
        player.state_index = STATE_THROW_STANDING;
        player.threw_left = false;
        enter_anim(player, ANIM_P2_THROW_RIGHT);
    }
    // $ae2a / $ae8c: bra $ac40 -- the tail runs on the entering tick.
    anim_tick(player);
}

/// What player 1's fire did. See [`p1_throw_choice`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum P1Fire {
    /// State 15, 16 or a shield stance was entered and its tail already ran.
    Threw,
    /// Nothing was chosen: the caller runs the plain animation tail.
    Tail,
}

/// Player 1's fire with a direction. ST `$f306`-`$f4d0`.
///
/// ```text
/// $f306  cmpi.b #$80,(a0) ; beq tail     ; fire ALONE does nothing
/// $f30e  btst #$1,(a0) ; bne $f4d4       ; down+fire: the shield
/// $f316  if $6d0a >= $6d0c -> tail       ; already at the disc cap
/// $f322  if $6ca9 is 1 or 2 -> $f414 / $f474, probe 38 ahead
/// $f458  room, left walk:  state 3, sequence $2d16, clr $6ca8
/// $f4b8  room, right walk: state 4, sequence $2cdc, st  $6ca8
///        no room -> $f34e (from a left walk) or $f3b2 (from a right walk)
/// $f336  LEFT -> $f34e   RIGHT -> $f3b2   neither: $6ca8 clear -> $f34e
/// $f34e  probe x+13: room -> state 15, else state 16
/// $f3b2  probe x-13: room -> state 16, else state 15
/// $f392  state 15: sequence $2bd6, x += 4, clr $6ca8
/// $f3f4  state 16: sequence $2bae, x -= 4, st  $6ca8
/// ```
///
/// **ST bug**, kept: when the probe fails the other side is not probed.
///
/// The shield (`$f4d4`) is [`shield`]'s.
fn p1_throw_choice(player: &mut Player, input: Input, own_bank: &[Tile; TILE_CELLS]) -> P1Fire {
    if input.dir == DirBits::NONE {
        return P1Fire::Tail;
    }
    // $f30e: down raises the shield, discs or none.
    if input.dir.has(DirBits::DOWN) {
        shield::enter(player, PlayerId::One, input, own_bank);
        return P1Fire::Threw;
    }
    if player.discs_out >= player.disc_cap {
        return P1Fire::Tail;
    }
    let room = |player: &Player, ahead: i16| {
        can_stand(player, PlayerId::One, player.world_x + ahead, own_bank)
    };
    // $f414 / $f474: a walk with room for the whole run starts a running throw.
    let run = match player.facing {
        STATE_WALK_LEFT if room(player, -SMASH_PROBE) => {
            Some((STATE_SMASH_LEFT, false, offense::ANIM_P1_RUN_LEFT))
        }
        STATE_WALK_RIGHT if room(player, SMASH_PROBE) => {
            Some((STATE_SMASH_RIGHT, true, offense::ANIM_P1_RUN_RIGHT))
        }
        _ => None,
    };
    if let Some((state, threw_left, anim)) = run {
        player.state_index = state;
        player.threw_left = threw_left;
        enter_anim(player, anim);
        // $f470 / $f4d0: bra $f1c4.
        anim_tick(player);
        return P1Fire::Threw;
    }
    let probe_right = match player.facing {
        STATE_WALK_LEFT => true,
        STATE_WALK_RIGHT => false,
        _ if input.dir.has(DirBits::LEFT) => true,
        _ if input.dir.has(DirBits::RIGHT) => false,
        _ => !player.threw_left,
    };
    let ahead = if probe_right {
        THROW_PROBE
    } else {
        -THROW_PROBE
    };
    if room(player, ahead) == probe_right {
        player.world_x += THROW_SIDESTEP;
        player.state_index = STATE_THROW_STANDING;
        player.threw_left = false;
        enter_anim(player, ANIM_P1_THROW_RIGHT);
    } else {
        player.world_x -= THROW_SIDESTEP;
        player.state_index = STATE_THROW_LEFT;
        player.threw_left = true;
        enter_anim(player, ANIM_P1_THROW_LEFT);
    }
    // $f3ae / $f410: bra $f1c4 -- the tail runs on the entering tick.
    anim_tick(player);
    P1Fire::Threw
}

/// `$ae90` and `$aef0`: which running smash a walking player commits to.
///
/// One probe, `$26` = 38 units in the direction already being walked -- far
/// enough that it is asking whether there is room for the whole run. If there
/// is, commit (state 3 left, state 4 right); if there is not, fall back to the
/// standing throw's own probe, `$adca` or `$ae2e`.
fn smash_choice(player: &mut Player, walking: u8, own_bank: &[Tile; TILE_CELLS]) -> bool {
    let left = walking == FACING_LEFT;
    let probe = if left { -SMASH_PROBE } else { SMASH_PROBE };
    if can_stand(player, PlayerId::Two, player.world_x + probe, own_bank) {
        if left {
            // $aed4-$aee8.
            player.state_index = STATE_SMASH_LEFT;
            player.threw_left = false;
            enter_anim(player, ANIM_P2_SMASH_LEFT);
        } else {
            // $af34-$af48.
            player.state_index = STATE_SMASH_RIGHT;
            player.threw_left = true;
            enter_anim(player, ANIM_P2_SMASH_RIGHT);
        }
        anim_tick(player);
        return true;
    }
    // $af30 / $aece: no room for the run falls through to the standing throw's
    // probe ([`p2_throw_choice`]).
    false
}

/// The animation cursor the lunge happens on: the fifth cell of the sequence.
/// ST `$fa18` / `$faca` for player 1, `$b3fa` / `$b4ac` for player 2.
const fn smash_lunge_at(who: PlayerId, left: bool) -> u32 {
    match (who, left) {
        (PlayerId::One, true) => 0x2d2e,
        (PlayerId::One, false) => 0x2cf4,
        (PlayerId::Two, true) => SMASH_LUNGE_LEFT_AT,
        (PlayerId::Two, false) => SMASH_LUNGE_RIGHT_AT,
    }
}

/// The running smash, states 3 and 4. ST `$b3ee` and `$b4a0` for player 2,
/// `$fa0c` and `$fabe` for player 1: the same code mirrored.
///
/// ```text
/// $b4a0  cmpi.b #$4,$6d29 ; beq $b4c2   ; already committed -> skip the slide
/// $b4a8  addq.w #1,$6d22                ; otherwise slide one unit a frame
/// $b4ac  cmpi.l #$4708,$6d5a ; bne      ; at one animation frame:
/// $b4b6  addi.w #$a,$6d22               ;   lunge ten more
/// $b4bc  move.b #$4,$6d29               ;   and latch, which stops the slide
/// $b4c2  cmpi.l #$471a,$6d5a            ; the release frame -- see
///                                       ; crate::disc::THROW_STATES
/// ```
///
/// So `player+$09` is doing double duty here: for 28 of the 31 handlers it is a
/// stamp, and for these two it is the latch that says the lunge has happened.
/// That is why they are the exceptions in [`stamps_facing`].
///
/// The release itself lives in [`crate::GameState::tick`], because it builds a
/// disc record.
fn smashing(player: &mut Player, who: PlayerId, step: i16, lunge_at: u32) {
    if player.facing != player.state_index {
        // $b4a8 / $b3f6: the wind-up slide.
        player.world_x += step;
        if player.anim_cursor == lunge_at {
            // $b4b6 / $b404, then $b4bc / $b40a's latch.
            player.world_x += SMASH_LUNGE * step;
            player.facing = player.state_index;
        }
    }
    run_out(player, who);
}

/// Advance one player by one frame.
///
/// `tiles` is read-only here: the movement code only `tst.w`s `tile+$00` as a
/// walkability gate. Only the disc loop writes tiles.
///
/// The one event it pushes is [`Event::FireUsed`].
///
/// Part 10 made `state_index` an **output** for the four states the fixtures
/// exercise on player 1 -- idle, the turn transient, and the two walks. The
/// other 28 entries are still opaque pass-throughs: their handler addresses are
/// known and their behaviour is not, so entering one would mean running a state
/// this crate cannot simulate. `// UNKNOWN: see bd discr-75o`.
pub fn step(
    player: &mut Player,
    who: PlayerId,
    input: Input,
    own_bank: &[Tile; TILE_CELLS],
    events: &mut Vec<Event>,
) {
    step_on(player, who, input, own_bank, &[], events);
}

/// [`step`] with the other player's bank, which player 2's diagonal jump reads
/// by mistake (see [`depth`]).
pub fn step_on(
    player: &mut Player,
    who: PlayerId,
    input: Input,
    own_bank: &[Tile; TILE_CELLS],
    other_bank: &[Tile],
    events: &mut Vec<Event>,
) {
    // $10eb2 / $10ec0: `tst.b $6cab; bpl` -- a player whose end sequence has
    // finished is not dispatched again.
    if player.end_done {
        return;
    }
    // See stamps_facing: 28 of the 31 handlers in either table open by stamping
    // their own index into player+$09, and the three that do not are 3, 4 and
    // 17. Historical note kept because it was got wrong twice:
    // $f5e2 writes 1, $f7f6 writes 2, $10554 writes $0b, $1057c writes $0c,
    // $1094a writes $14, $109aa writes $15, $10a72 writes $17, $10ac4 writes
    // $18, and player 2's $c196 writes $12 into $6d29. So the stamp is done
    // here, once, for all 32 entries including the ones whose behaviour is not
    // modelled. Two states are different, and both are measured rather than
    // assumed:
    //
    // * state 0 is the inline idle path, which *clears* the byte, and only when
    //   the joystick reads zero ($f1c0);
    // * state 17's handler is a four-byte stub that does nothing but jump to
    //   the shared animation tail -- `$1089a bra $f1c4` for player 1 and
    //   `$c192 bra $ac40` for player 2 -- so it never stamps. Comparing each
    //   table entry with the next handler in address order finds exactly one
    //   such stub per player, and it is state 17 in both.
    if stamps_facing(player.state_index) {
        player.facing = player.state_index;
    }

    // $f5ea-$f606, $f802-$f81a, $fb74-$fb90, $fe38-$fe54 and player 2's
    // $afca-$afe6, $b1e0-$b1fc, $b556-$b572, $b7fc-$b818: a walk or depth
    // handler with fire present, DOWN clear and no disc to throw clears the
    // fire bit before anything reads it. The only `bclr #7` on either byte.
    let mut input = input;
    if input.fire_held
        && matches!(
            player.state_index,
            STATE_WALK_LEFT | STATE_WALK_RIGHT | STATE_UP | STATE_DOWN
        )
        && !input.dir.has(DirBits::DOWN)
        && player.discs_out == player.disc_cap
    {
        input.fire_held = false;
        events.push(Event::FireUsed { player: who });
    }

    // ST $f108: `tst.b $6cae; bne $f5d0` -- state 0 is the inline idle path and
    // everything else dispatches through the 32-entry table at $10e2c.
    // $afca / $b1e0 / $b556 / $b7fc: fire inside player 2's walks and depth
    // moves goes to $ad82 when down is held or a disc is available.
    if who == PlayerId::Two
        && matches!(
            player.state_index,
            STATE_WALK_LEFT | STATE_WALK_RIGHT | STATE_UP | STATE_DOWN
        )
        && input.fire_held
        && (input.dir.has(DirBits::DOWN) || player.discs_out != player.disc_cap)
    {
        p2_throw_choice(player, input, own_bank);
        return;
    }

    // $f5ea-$f606 / $f7fe-$f81a: fire inside player 1's walk goes to `$f306`
    // only when its two disc counters differ. The walk has already stamped
    // `$6ca9`, which is what picks the running throw there.
    if who == PlayerId::One
        && matches!(player.state_index, STATE_WALK_LEFT | STATE_WALK_RIGHT)
        && input.fire_held
        && (input.dir.has(DirBits::DOWN) || player.discs_out != player.disc_cap)
    {
        if p1_throw_choice(player, input, own_bank) != P1Fire::Threw {
            run_out(player, who);
        }
        return;
    }

    match player.state_index {
        STATE_IDLE => idle(player, who, input, own_bank),
        crate::match_setup::STATE_ENTRANCE => crate::match_setup::entrance(player, who),
        STATE_TURN => turn(player, who),
        STATE_STRUCK_DOWN => struck_down(player, who),
        STATE_STRUCK_UP => struck_up(player, who),
        STATE_DEAD => dead(player),
        STATE_INTERCEPT => intercept(player, who, input),
        STATE_CATCH19 => catch19(player, who, input),
        STATE_STUB => stub(player, who),
        STATE_SHIELD_SWING => run_out(player, who),
        STATE_SHIELD_UP..=STATE_SHIELD_RIGHT => shield::step(player, who, input, own_bank),
        15 | 16 => throwing(player, who),
        STATE_SMASH_LEFT => smashing(player, who, -SMASH_SLIDE, smash_lunge_at(who, true)),
        STATE_SMASH_RIGHT => smashing(player, who, SMASH_SLIDE, smash_lunge_at(who, false)),
        // $c6ec entry 27, the reach: run the $466a sequence out and fall back.
        // Whether its handler does anything else is not decoded, but the
        // fixture's twenty-three frames in it match the sequence exactly.
        // // UNKNOWN: see bd discr-b6x.
        STATE_REACH => run_out(player, who),
        1 => walk(
            player,
            who,
            input,
            FACING_LEFT,
            DirBits::LEFT,
            -WALK_STEP,
            own_bank,
        ),
        2 => walk(
            player,
            who,
            input,
            FACING_RIGHT,
            DirBits::RIGHT,
            WALK_STEP,
            own_bank,
        ),
        STATE_SLIDE_LEFT => jump(player, who, -SLIDE_STEP),
        STATE_SLIDE_RIGHT => jump(player, who, SLIDE_STEP),
        STATE_STUMBLE_LEFT => stumble(player, who, input, true),
        STATE_STUMBLE_RIGHT => stumble(player, who, input, false),
        // Tier-1 states: the handler address is known, the behaviour is not.
        // Opaque pass-through -- moving a field we cannot justify would only
        // make a trace comparison diverge on the fields these do not touch.
        // Decoded in full (docs/disc-notes.md, Part 12) but not implemented:
        // each one either falls into a subroutine this crate does not carry
        // ($f306's aerial throw commit, or $aae8's parabola calculation) or
        // -- state 24 -- hands over to state 31 with a draw hook.
        // See bd discr-75o.
        // Depth movement -- see [`vertical`].
        STATE_UP => vertical(player, who, input, false, own_bank, other_bank),
        STATE_DOWN => vertical(player, who, input, true, own_bank, other_bank),
        STATE_EDGE_UP => depth::edge(player, who, input.dir, false),
        STATE_EDGE_DOWN => depth::edge(player, who, input.dir, true),
        STATE_DIAG_UP => depth::diagonal(player, who, false),
        STATE_DIAG_DOWN => depth::diagonal(player, who, true),
        STATE_WON => end_sequence(player),
        STATE_FALLING => falling(player),
        // States 16 and 17 used to sit here under bd discr-rf9, "never observed
        // in Hatari"; player 2 spends much of both fixtures in them and they
        // are modelled above. Every other index is still unattested.
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every entry walkable, as the floor is before any disc lands.
    const FLOOR: [Tile; TILE_CELLS] = [Tile {
        tile_type: 1,
        hp: 4,
    }; TILE_CELLS];

    fn walking(state_index: u8, world_x: i16) -> Player {
        Player {
            world_x,
            world_y: 18,
            state_index,
            ..Player::default()
        }
    }

    fn press(dir: DirBits) -> Input {
        Input {
            dir,
            fire_held: false,
        }
    }

    fn run(player: &mut Player, input: Input, tiles: &[Tile; TILE_CELLS]) {
        step(player, PlayerId::One, input, tiles, &mut Vec::new());
    }

    /// The four `$6cb0` observations of the Part-4 `player_x_hunt` and
    /// `player_y_hunt` runs -- idle, Right, Left and Down -- recorded
    /// independently of each other and of the formula.
    #[test]
    fn grid_cell_matches_the_four_measured_samples() {
        assert_eq!(grid_cell(117, 18), 15); // idle
        assert_eq!(grid_cell(152, 18), 16); // Right
        assert_eq!(grid_cell(8, 18), 13); // Left
        assert_eq!(grid_cell(117, 2), 11); // Down
    }

    #[test]
    fn column_table_boundaries_match_7bfe() {
        // $7bfe: X 0-39 -> 1, 40-79 -> 2, 80-119 -> 3, 120-159 -> 4, 160+ -> 0.
        assert_eq!((column(0), column(39)), (1, 1));
        assert_eq!((column(40), column(79)), (2, 2));
        assert_eq!((column(80), column(119)), (3, 3));
        assert_eq!((column(120), column(159)), (4, 4));
        assert_eq!((column(160), column(-1)), (0, 0));
    }

    #[test]
    fn far_row_adds_four_at_y_fifteen_not_fourteen() {
        // $f838: cmp.w #$000e,$6ca6 -- strictly greater than 14.
        assert_eq!(grid_cell(117, FAR_ROW_Y), 11);
        assert_eq!(grid_cell(117, FAR_ROW_Y + 1), 15);
    }

    #[test]
    fn walking_steps_three_units_and_sets_facing() {
        // The handler moves; only `$10f32`, in the floor check after the
        // passes, stores the cell.
        for (state, dir, x, facing, cell) in [
            (1, DirBits::LEFT, 114, FACING_LEFT, 15),
            (2, DirBits::RIGHT, 120, FACING_RIGHT, 16),
        ] {
            let mut p = walking(state, 117);
            let before = p.grid_cell;
            run(&mut p, press(dir), &FLOOR);
            assert_eq!((p.world_x, p.facing, p.grid_cell), (x, facing, before));
            floor_check(&mut p, PlayerId::One, &FLOOR);
            assert_eq!(p.grid_cell, cell);
        }
    }

    #[test]
    fn walking_clamps_to_the_measured_extremes() {
        // Right from 150 lands on 152, not 153; Left from 9 lands on 8, not 6.
        let mut p = walking(2, 150);
        run(&mut p, press(DirBits::RIGHT), &FLOOR);
        assert_eq!(p.world_x, WALK_X_MAX);

        let mut p = walking(1, 9);
        run(&mut p, press(DirBits::LEFT), &FLOOR);
        assert_eq!(p.world_x, WALK_X_MIN);
    }

    #[test]
    fn walking_into_a_wall_does_not_move() {
        let mut p = walking(2, WALK_X_MAX);
        run(&mut p, press(DirBits::RIGHT), &FLOOR);
        assert_eq!(p.world_x, WALK_X_MAX);

        let mut p = walking(1, WALK_X_MIN);
        run(&mut p, press(DirBits::LEFT), &FLOOR);
        assert_eq!(p.world_x, WALK_X_MIN);
    }

    #[test]
    fn a_destroyed_destination_cell_does_not_block_the_step() {
        // This test used to assert the opposite, and both committed fixtures
        // agreed with it -- because in neither does a walking player ever probe
        // a destroyed cell. $f658's `subq.w #3` is unconditional once $f650's
        // direction compare passes; the probe's answer goes into d2 and what
        // reads it is further down the handler. p1_walk frame 100 is the frame
        // that tells the two models apart, and it says the player moves.
        //
        // The destroyed cell here is 16, tile 8's walk copy, probed from a step
        // that itself lands on cell 15.
        let mut tiles = FLOOR;
        tiles[16].tile_type = TILE_TYPE_DESTROYED;
        let mut p = walking(2, 100);
        run(&mut p, press(DirBits::RIGHT), &tiles);
        assert_eq!(p.world_x, 103, "the step is not gated on the probe");
        assert_eq!(p.facing, FACING_RIGHT);

        // A step that would land ON it leaves the walk instead: state 14, the
        // step taken back (tests/fixtures/gap_side.ndjson).
        let mut p = walking(2, 117);
        run(&mut p, press(DirBits::RIGHT), &tiles);
        assert_eq!((p.world_x, p.state_index), (117, STATE_STUMBLE_RIGHT));
    }

    /// The probe itself, which nothing gates on but which is decoded exactly.
    /// `$f60a`-`$f64a` against `$afea`-`$b022`: the same shape with the far-row
    /// test's polarity inverted between the players.
    #[test]
    fn walk_probe_reads_each_player_own_bank_and_threshold() {
        let mut bank = FLOOR;
        // From X = 93 probing right, 117 -> column 3 -> +8 -> 11, +4 -> 15.
        bank[15] = Tile {
            tile_type: 0,
            hp: 0,
        };
        let p1 = Player {
            world_x: 93,
            world_y: 18,
            grid_cell: 14,
            ..Player::default()
        };
        assert!(!walk_probe(&p1, PlayerId::One, 117, &bank));
        assert!(walk_probe(&p1, PlayerId::One, 117, &FLOOR));

        // $f630 / $b010: the cell you are standing on is always steppable, even
        // destroyed -- which is what lets a player leave a collapsing tile.
        let standing = Player {
            grid_cell: 15,
            ..p1
        };
        assert!(walk_probe(&standing, PlayerId::One, 117, &bank));

        // Off the arena is blocked, not clamped ($f612 / $aff2).
        assert!(!walk_probe(&p1, PlayerId::One, 7, &FLOOR));

        // Cell 16 -- from X = 117 probing right, 141 -> column 4 -> 12, +4 --
        // is tile 8's walk copy, the bank's last entry: standable while the
        // tile is intact, not once it is gone.
        let at_the_edge = Player {
            world_x: 117,
            world_y: 18,
            grid_cell: 15,
            ..Player::default()
        };
        assert!(walk_probe(&at_the_edge, PlayerId::One, 141, &FLOOR));
        let mut holed = FLOOR;
        holed[16].tile_type = TILE_TYPE_DESTROYED;
        assert!(!walk_probe(&at_the_edge, PlayerId::One, 141, &holed));
        // $f826: 152 is inside, 153 is off the floor.
        assert!(walk_probe(&at_the_edge, PlayerId::One, 152, &FLOOR));
        assert!(!walk_probe(&at_the_edge, PlayerId::One, 153, &FLOOR));
        // ...unless the player is already standing on 16 -- the own-cell
        // shortcut fires before the bank read, exactly as on the ST.
        let standing_on_it = Player {
            grid_cell: 16,
            ..at_the_edge
        };
        assert!(walk_probe(&standing_on_it, PlayerId::One, 141, &holed));

        // Player 2 at its own depth takes the far row through the OTHER test:
        // $b004 adds 4 when world_y <= $3a, where $f624 adds it when > $e.
        let p2 = Player {
            world_x: 93,
            world_y: 54,
            grid_cell: 14,
            ..Player::default()
        };
        assert!(!walk_probe(&p2, PlayerId::Two, 117, &bank));
    }

    #[test]
    fn only_the_bare_direction_bit_walks() {
        // $f650/$f864 are cmp.b, not btst: a diagonal is not equal to $04/$08.
        for dir in [DirBits::NONE, DirBits::RIGHT, DirBits::LEFT.or(DirBits::UP)] {
            let mut p = walking(1, 117);
            run(&mut p, press(dir), &FLOOR);
            assert_eq!(p.world_x, 117, "dir {dir:?} must not walk left");
        }
    }

    #[test]
    fn fire_does_not_change_a_walk() {
        // bclr #7 at $f606/$f81a consumes the bit before the cmp.b.
        let mut p = walking(1, 117);
        step(
            &mut p,
            PlayerId::One,
            Input {
                dir: DirBits::LEFT,
                fire_held: true,
            },
            &FLOOR,
            &mut Vec::new(),
        );
        assert_eq!(p.world_x, 114);
    }

    #[test]
    fn opaque_states_move_nothing() {
        // 0, 11, 12, 18, 19, 20, 21 and 23 left the list as Part 10/12
        // modelled them. What is left changes exactly one field: every
        // handler stamps $6ca9 with its own index as its first instruction,
        // modelled or not -- with 17 the single exception, a four-byte stub
        // that stamps nothing. 5 left the list with depth movement.
        for state in [14, 16, 24] {
            let before = walking(state, 117);
            let mut p = before;
            run(&mut p, press(DirBits::LEFT), &FLOOR);
            assert_eq!(p.facing, state, "every handler stamps $6ca9");
            assert_eq!(
                Player { facing: 0, ..p },
                before,
                "state {state} must otherwise be a pass-through"
            );
        }

        // $1089a / $c192: state 17's handler is `bra` and nothing else.
        let before = walking(STATE_STUB, 117);
        let mut p = before;
        run(&mut p, press(DirBits::LEFT), &FLOOR);
        assert_eq!(p, before, "the state-17 stub touches nothing at all");
    }

    /// State 19, off its release frame: a pass-through exactly like the
    /// states `opaque_states_move_nothing` covers, tested separately because
    /// this file also proves the release frame itself commits. ST `$108fa`/
    /// `$10906` gate on `$2c3c`/`$2c4c`; `player.anim_cursor` starts at 0 via
    /// `Player::default`, which is neither.
    #[test]
    fn state19_is_a_pass_through_off_its_release_frame() {
        let before = Player {
            discs_out: 0,
            disc_cap: 1, // a disc IS available -- only the anim gate should block it
            ..walking(STATE_CATCH19, 117)
        };
        let mut p = before;
        let fire = Input {
            dir: DirBits::NONE,
            fire_held: true,
        };
        run(&mut p, fire, &FLOOR);
        assert_eq!(p.facing, STATE_CATCH19, "every handler stamps $6ca9");
        assert_eq!(
            Player { facing: 0, ..p },
            Player {
                facing: 0,
                ..before
            },
            "off the release frame, state 19 touches nothing else"
        );
    }

    /// State 19's commit, ST `$10922`-`$10940`: fire held, down not held, a
    /// disc available, and `anim_cursor` at one of its two checkpoints ends
    /// in six units RIGHT (the opposite sign from `STATE_INTERCEPT`'s left
    /// step) and state 16, not 15.
    #[test]
    fn state19_commits_on_its_release_frame_with_fire_and_a_disc() {
        for release in [CATCH19_RELEASE_A, CATCH19_RELEASE_B] {
            let mut p = Player {
                discs_out: 0,
                disc_cap: 1,
                anim_cursor: release,
                ..walking(STATE_CATCH19, 117)
            };
            let fire = Input {
                dir: DirBits::NONE,
                fire_held: true,
            };
            run(&mut p, fire, &FLOOR);
            assert_eq!(p.world_x, 117 + CATCH19_STEP, "checkpoint {release:#x}");
            assert_eq!(p.state_index, STATE_THROW_LEFT);
            assert_eq!(p.anim_base, ANIM_P1_CATCH19_COMMIT.start);
        }

        // The same frame, but with no disc available: the cap gate still
        // wins over the anim gate, exactly like STATE_INTERCEPT's.
        let mut p = Player {
            discs_out: 1,
            disc_cap: 1,
            anim_cursor: CATCH19_RELEASE_A,
            ..walking(STATE_CATCH19, 117)
        };
        let fire = Input {
            dir: DirBits::NONE,
            fire_held: true,
        };
        run(&mut p, fire, &FLOOR);
        assert_eq!(p.world_x, 117, "no disc available -> no commit");
        assert_eq!(p.state_index, STATE_CATCH19);
    }

    /// State 21, ST `$109aa`: `world_x` moves left by exactly
    /// [`SLIDE_STEP`] on every single call, whether or not any input is
    /// held, and the sequence loaded on entry ending lands directly on idle
    /// -- unlike state 20, which redirects through `pending_state`.
    #[test]
    fn state21_slides_unconditionally_and_ends_at_idle() {
        let mut p = walking(STATE_SLIDE_LEFT, 117);
        enter_anim(&mut p, ANIM_TURN); // one cell, hold 4 -- reused for its shape only
        let none = Input::default();

        for expected_x in [114, 111, 108] {
            run(&mut p, none, &FLOOR);
            assert_eq!(p.world_x, expected_x, "unconditional, no input needed");
            assert_eq!(p.state_index, STATE_SLIDE_LEFT);
        }
        run(&mut p, none, &FLOOR);
        assert_eq!(p.world_x, 117 - 4 * SLIDE_STEP);
        assert_eq!(
            p.state_index, STATE_IDLE,
            "the sequence ending lands on idle directly, not via pending_state"
        );
    }

    /// golden.ndjson f10-f14, the whole start-walking sequence. Idle with Left
    /// pressed enters the turn transient ($f274/$f288), which holds for exactly
    /// three sampled frames off the `$2f7e` hold of 4, and then becomes the
    /// pending walk state ($1099a).
    #[test]
    fn pressing_left_from_idle_turns_for_three_frames_then_walks() {
        let mut p = walking(STATE_IDLE, 117);
        let left = press(DirBits::LEFT);

        // f10 -> f11: enter the transient. The entering tick runs the animation
        // tail too, so the count is already 3.
        run(&mut p, left, &FLOOR);
        assert_eq!(
            (p.state_index, p.pending_state, p.anim_hold),
            (STATE_TURN, STATE_WALK_LEFT, 3)
        );
        assert_eq!(p.world_x, 117, "the transient does not move");

        // f11 -> f13: three more handler runs, the last of which transitions.
        for expected in [2, 1] {
            run(&mut p, left, &FLOOR);
            assert_eq!((p.state_index, p.anim_hold), (STATE_TURN, expected));
            assert_eq!(p.facing, STATE_TURN, "$1094a stamps $6ca9 on entry");
        }
        run(&mut p, left, &FLOOR);
        assert_eq!(p.state_index, STATE_WALK_LEFT);
        assert_eq!(p.world_x, 117, "and still has not moved");

        // f14 -> f15: now it walks, three units a frame.
        run(&mut p, left, &FLOOR);
        assert_eq!(
            (p.state_index, p.world_x, p.facing),
            (STATE_WALK_LEFT, 114, 1)
        );
    }

    /// golden.ndjson f28-f32: releasing the stick leaves the walk through the
    /// same transient, with a pending state of 0 ($f7b8 clr.b $6caa).
    #[test]
    fn releasing_the_stick_turns_back_to_idle() {
        let mut p = walking(STATE_WALK_LEFT, 75);
        let none = Input::default();

        run(&mut p, none, &FLOOR);
        assert_eq!(
            (p.state_index, p.pending_state, p.anim_hold),
            (STATE_TURN, STATE_IDLE, 3)
        );
        for _ in 0..2 {
            run(&mut p, none, &FLOOR);
            assert_eq!(p.state_index, STATE_TURN);
        }
        run(&mut p, none, &FLOOR);
        assert_eq!(p.state_index, STATE_IDLE);
        assert_eq!(p.world_x, 75, "leaving a walk does not move");
    }

    #[test]
    fn no_walk_produces_an_event() {
        let mut events = Vec::new();
        let mut p = walking(2, 117);
        step(
            &mut p,
            PlayerId::One,
            press(DirBits::RIGHT),
            &FLOOR,
            &mut events,
        );
        assert!(events.is_empty());
    }

    /// States 11 and 12 are mirrored between the two tables: `$1056a` bounds
    /// player 1 below at `$02` and subtracts, `$be6a` bounds player 2 above at
    /// `$45` and adds. Getting this shared was `p1_walk`'s frame-256 wall.
    #[test]
    fn the_knockdown_is_mirrored_between_the_players() {
        for (who, from, want, bound) in [
            (PlayerId::One, 18i16, 17i16, STRUCK_Y_FLOOR),
            (PlayerId::Two, 54, 55, STRUCK_Y_CEILING_P2),
        ] {
            let mut p = Player {
                world_y: from,
                state_index: STATE_STRUCK_DOWN,
                ..Player::default()
            };
            enter_anim(&mut p, ANIM_STRUCK_DOWN);
            p.anim_shown = NO_CELL; // force anim_advanced on this pass
            struck_down(&mut p, who);
            assert_eq!(p.world_y, want, "{who:?} moves one row on a cell change");

            // At the bound it stops, and the two bounds are on opposite sides.
            let mut q = Player {
                world_y: bound,
                state_index: STATE_STRUCK_DOWN,
                ..Player::default()
            };
            enter_anim(&mut q, ANIM_STRUCK_DOWN);
            q.anim_shown = NO_CELL;
            struck_down(&mut q, who);
            assert_eq!(q.world_y, bound, "{who:?} stops at its own bound");
        }
    }
}
