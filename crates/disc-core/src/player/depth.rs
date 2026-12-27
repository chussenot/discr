//! States 5 and 6, moving in depth, and what they run into: states 24, 25, 29
//! and 30. OpenSpec change `falling-and-floor-loss`, group 5; measured on
//! `tests/fixtures/drop_*.ndjson`.
//!
//! ```text
//! $fbb2 / $fe76   player 1 up / down      $b594 / $b83a   player 2
//! one row; past the limit -> clamp, state 24 (up) or 25 (down)
//! one X unit with the stick sideways; past 8..152 -> stumble 14 or 13
//! a hole in a new cell:
//!     straight            -> the row step is undone, state 24 or 25
//!     diagonal, sound     -> jump, state 29 (up) or 30 (down)
//!     diagonal, no floor  -> only the row changed: as straight;
//!                            else the X step is undone, state 14 or 13
//! $10ac4 / $10b7a, $c3bc / $c478    24 and 25: held at the end -> fall
//! $10cb6 / $10d48, $c5aa / $c622    29 and 30: the diagonal jump
//! ```
//!
//! Player 1 moves up towards the far row (`$6ca6` 2..25), player 2 towards the
//! near one (`$6d26` 50..69), so the limit each can fall over is the one that
//! faces the other player.

use super::{
    ANIM_P1_FALL, ANIM_P2_FALL, Anim, AnimStep, FAR_ROW_Y, FAR_ROW_Y_P2, Frame, GRID_CELL_BASE,
    GRID_CELL_FAR_ROW, STATE_FALLING, STATE_IDLE, WALK_X_MAX, WALK_X_MIN, anim_tick, column,
    enter_anim, enter_stumble, idle_anim, run_out,
};
use crate::{DirBits, Player, PlayerId, TILE_CELLS, Tile};

/// ST state 24: stopped at the edge ahead in depth after moving up.
pub const STATE_EDGE_UP: u8 = 0x18;
/// ST state 25: the same after moving down.
pub const STATE_EDGE_DOWN: u8 = 0x19;
/// ST state 29: the diagonal jump over a hole, moving up.
pub const STATE_DIAG_UP: u8 = 0x1d;
/// ST state 30: the same moving down.
pub const STATE_DIAG_DOWN: u8 = 0x1e;

/// X units a diagonal jump covers per pass: `$6cd4` / `$6d54`, 2 or -2.
pub const DIAG_STEP: i16 = 2;

const fn f(x_delta: i16, hit_box: [i16; 4]) -> Frame {
    Frame { x_delta, hit_box }
}

// $2a22 (player 1, state 24) and $4436 (player 2, state 25).
const FRAMES_EDGE_A: [Frame; 8] = [
    f(0, [-4, 11, -19, 16]),
    f(0, [-6, 11, -18, 16]),
    f(0, [-7, 16, -18, 16]),
    f(0, [-7, 11, -21, 18]),
    f(0, [-7, 16, -18, 16]),
    f(0, [-4, 11, -21, 18]),
    f(0, [-7, 11, -19, 17]),
    f(0, [-4, 11, -19, 16]),
];

// $2a56 (player 1, state 25) and $446a (player 2, state 24).
const FRAMES_EDGE_B: [Frame; 8] = [
    f(0, [-7, 11, -17, 15]),
    f(0, [-7, 11, -16, 14]),
    f(0, [-7, 16, -15, 13]),
    f(0, [-7, 11, -17, 15]),
    f(0, [-7, 16, -15, 13]),
    f(0, [-4, 11, -17, 15]),
    f(0, [-7, 11, -17, 15]),
    f(0, [-5, 11, -17, 15]),
];

// $2b36 (player 1, state 29) and $454a (player 2, state 30).
const FRAMES_DIAG_A: [Frame; 6] = [
    f(0, [-4, 11, -19, 14]),
    f(0, [-3, 11, -18, 9]),
    f(0, [-3, 11, -21, 9]),
    f(0, [-4, 11, -25, 12]),
    f(0, [-3, 11, -21, 10]),
    f(0, [-4, 11, -18, 8]),
];

// $2b5e (player 1, state 30) and $4572 (player 2, state 29).
const FRAMES_DIAG_B: [Frame; 6] = [
    f(0, [-4, 11, -18, 8]),
    f(0, [-3, 11, -21, 10]),
    f(0, [-4, 11, -25, 12]),
    f(0, [-3, 11, -21, 9]),
    f(0, [-3, 11, -18, 9]),
    f(0, [-4, 11, -19, 14]),
];

// $2fba (player 1, out of state 25) and $49ce (player 2, out of state 24).
const FRAMES_EDGE_FALL: [Frame; 6] = [
    f(0, [-7, 11, -21, 18]),
    f(0, [-4, 11, -20, 18]),
    f(0, [-6, 11, -20, 18]),
    f(0, [-3, 11, -21, 18]),
    f(0, [-6, 11, -20, 18]),
    f(0, [-4, 11, -20, 18]),
];

macro_rules! depth_anims {
    ($($name:ident = $addr:literal, $holds:expr, $frames:expr, $doc:literal;)*) => {
        $(
            #[doc = $doc]
            pub const $name: Anim = Anim { start: $addr, holds: &$holds, frames: &$frames };
        )*
        /// The sequences of this module, for [`super::anim_for`].
        pub const ANIMS: &[Anim] = &[$($name),*];
    };
}

depth_anims! {
    ANIM_P1_EDGE_UP = 0x2a22, [4; 8], FRAMES_EDGE_A, "Player 1, state 24 (`$fbc6`).";
    ANIM_P1_EDGE_DOWN = 0x2a56, [4; 8], FRAMES_EDGE_B, "Player 1, state 25 (`$fe8a`).";
    ANIM_P2_EDGE_UP = 0x446a, [4; 8], FRAMES_EDGE_B, "Player 2, state 24 (`$b5a8`).";
    ANIM_P2_EDGE_DOWN = 0x4436, [4; 8], FRAMES_EDGE_A, "Player 2, state 25 (`$b84e`).";
    ANIM_P1_DIAG_UP = 0x2b36, [3; 6], FRAMES_DIAG_A, "Player 1, state 29 (`$fd48`, `$fdde`).";
    ANIM_P1_DIAG_DOWN = 0x2b5e, [3; 6], FRAMES_DIAG_B, "Player 1, state 30 (`$1001e`, `$100ac`).";
    ANIM_P2_DIAG_UP = 0x4572, [3; 6], FRAMES_DIAG_B, "Player 2, state 29 (`$b728`, `$b7a2`).";
    ANIM_P2_DIAG_DOWN = 0x454a, [3; 6], FRAMES_DIAG_A, "Player 2, state 30 (`$b9c6`, `$ba48`).";
    ANIM_P1_EDGE_DOWN_FALL = 0x2fba, [4; 6], FRAMES_EDGE_FALL,
        "Player 1, the fall out of state 25 (`$10bfa`).";
    ANIM_P2_EDGE_UP_FALL = 0x49ce, [4; 6], FRAMES_EDGE_FALL,
        "Player 2, the fall out of state 24 (`$c43a`).";
}

/// `$10f26` / `$c77c`: the cell under `(x, y)`, by the player's own row rule.
fn cell_at(who: PlayerId, x: i16, y: i16) -> u16 {
    let far = match who {
        PlayerId::One => y > FAR_ROW_Y,
        PlayerId::Two => y <= FAR_ROW_Y_P2,
    };
    GRID_CELL_BASE + column(x) + if far { GRID_CELL_FAR_ROW } else { 0 }
}

/// The word `tst.w (a1,cell*8)` reads: the player's own bank, and past its end
/// the hp records at the start of the other one (`$7596 + 8*17` = `$761e`).
fn sound_floor(cell: u16, own: &[Tile; TILE_CELLS], other: &[Tile]) -> bool {
    let cell = usize::from(cell);
    own.get(cell)
        .or_else(|| other.get(cell + 1 - TILE_CELLS))
        .is_some_and(|t| t.walkable())
}

/// Where a diagonal step onto a hole may jump to, from `cell`: the offset the
/// handler adds, or `None` if it does not try.
///
/// **ST bugs**, kept. Player 2's copy takes player 1's offsets for the wrong
/// way round: up and left from the far row tests `cell + 3` (`$b78e`), three
/// cells into the *other* bank's hp records, where `cell - 5` was meant; down
/// tests its own hp records (`$b9b2`, `$ba34`), not the walk copies.
const fn jump_offset(who: PlayerId, down: bool, right: bool, cell: u16) -> Option<i16> {
    match (who, down, right) {
        // $fd10 / $fd94
        (PlayerId::One, false, true) if cell < 12 => Some(5),
        (PlayerId::One, false, false) if cell != 9 && cell < 13 => Some(3),
        // $ffd4 / $1006a
        (PlayerId::One, true, true) if cell != 16 && cell >= 13 => Some(-3),
        (PlayerId::One, true, false) if cell > 13 => Some(-5),
        // $b6f2 / $b774
        (PlayerId::Two, false, true) if cell != 16 && cell > 12 => Some(-3),
        (PlayerId::Two, false, false) if cell > 13 => Some(3),
        // $b998 / $ba12
        (PlayerId::Two, true, true) if cell < 12 => Some(-3),
        (PlayerId::Two, true, false) if cell != 9 && cell < 13 => Some(-5),
        _ => None,
    }
}

/// One pass of states 5 and 6 with the direction still held. ST `$fbb2`-`$100fc`
/// for player 1, `$b594`-`$ba98` for player 2.
pub(super) fn move_in_depth(
    player: &mut Player,
    who: PlayerId,
    dir: DirBits,
    down: bool,
    own: &[Tile; TILE_CELLS],
    other: &[Tile],
) {
    let (low, high) = row_limits(who);
    let row_step = if down { -1 } else { 1 };
    let row = player.world_y + row_step;
    player.world_y = row.clamp(low, high);
    if player.world_y != row {
        // $fbc0 / $fe84: the clamping pass leaves before the sideways step.
        enter_edge(player, who, down);
    } else if dir.has(DirBits::RIGHT) || dir.has(DirBits::LEFT) {
        let right = dir.has(DirBits::RIGHT);
        let step = if right { 1 } else { -1 };
        player.world_x += step;
        if !(WALK_X_MIN..=WALK_X_MAX).contains(&player.world_x) {
            // $fbf4 / $fc74: the side limit; the row step is kept.
            player.world_x = player.world_x.clamp(WALK_X_MIN, WALK_X_MAX);
            enter_stumble(player, who, !right);
        } else {
            step_aside(player, who, down, right, own, other);
        }
    } else {
        step_straight(player, who, down, own);
    }
    // $10f16 rewrites $6cb0 after the passes; player 2's is left to it.
    if who == PlayerId::One {
        player.grid_cell = cell_at(who, player.world_x, player.world_y);
    }
}

/// `$fdf6` / `$100c4`: the step straight ahead, or what is left of a diagonal
/// one that changed the row only.
fn step_straight(player: &mut Player, who: PlayerId, down: bool, own: &[Tile; TILE_CELLS]) {
    let cell = cell_at(who, player.world_x, player.world_y);
    if cell != player.grid_cell && !sound_floor(cell, own, &[]) {
        player.world_y += if down { 1 } else { -1 };
        enter_edge(player, who, down);
    } else {
        run_out(player, who);
    }
}

/// `$fcdc` / `$fd60`: the step with the stick pushed sideways too.
fn step_aside(
    player: &mut Player,
    who: PlayerId,
    down: bool,
    right: bool,
    own: &[Tile; TILE_CELLS],
    other: &[Tile],
) {
    let cell = cell_at(who, player.world_x, player.world_y);
    let from = player.grid_cell;
    if cell == from || sound_floor(cell, own, &[]) {
        run_out(player, who);
        return;
    }
    let offset = jump_offset(who, down, right, from);
    if let Some(offset) = offset
        && sound_floor(from.wrapping_add_signed(offset), own, other)
    {
        player.diag_step = if right { DIAG_STEP } else { -DIAG_STEP };
        player.state_index = if down { STATE_DIAG_DOWN } else { STATE_DIAG_UP };
        enter_anim(player, diag_anim(who, down));
        anim_tick(player);
        return;
    }
    // The cells a row adds to the index: up is towards player 1's far row (+4)
    // and player 2's near one (-4).
    let row_cells: i16 = if (who == PlayerId::One) == down {
        -4
    } else {
        4
    };
    // $fd10: player 1, up and right, from cell 12 or beyond, does not ask.
    let ask = !(who == PlayerId::One && !down && right && offset.is_none());
    if ask && cell.wrapping_add_signed(-row_cells) == from {
        step_straight(player, who, down, own);
    } else {
        player.world_x -= if right { 1 } else { -1 };
        enter_stumble(player, who, !right);
    }
}

/// The rows a player can stand on: 2..25 for player 1, 50..69 for player 2.
const fn row_limits(who: PlayerId) -> (i16, i16) {
    match who {
        PlayerId::One => (super::DEPTH_ROW_MIN, super::DEPTH_ROW_MAX),
        PlayerId::Two => (super::RISE_Y_FLOOR_P2, super::STRUCK_Y_CEILING_P2),
    }
}

/// `$fbc6` / `$fe8a`: stop at the edge. Unlike the sideways stumble, the pass
/// that enters it runs the tail.
fn enter_edge(player: &mut Player, who: PlayerId, down: bool) {
    player.state_index = if down { STATE_EDGE_DOWN } else { STATE_EDGE_UP };
    enter_anim(
        player,
        match (who, down) {
            (PlayerId::One, false) => ANIM_P1_EDGE_UP,
            (PlayerId::One, true) => ANIM_P1_EDGE_DOWN,
            (PlayerId::Two, false) => ANIM_P2_EDGE_UP,
            (PlayerId::Two, true) => ANIM_P2_EDGE_DOWN,
        },
    );
    anim_tick(player);
}

const fn diag_anim(who: PlayerId, down: bool) -> Anim {
    match (who, down) {
        (PlayerId::One, false) => ANIM_P1_DIAG_UP,
        (PlayerId::One, true) => ANIM_P1_DIAG_DOWN,
        (PlayerId::Two, false) => ANIM_P2_DIAG_UP,
        (PlayerId::Two, true) => ANIM_P2_DIAG_DOWN,
    }
}

/// States 24 and 25. ST `$10ac4` / `$10b7a`, player 2's `$c3bc` / `$c478`.
///
/// The sequence runs out with no tail of its own. The direction still held
/// (`btst`, so a diagonal counts) takes the player one row over the edge into a
/// fall; otherwise idle. Only the edge facing the other player gives way: player
/// 1's state 25 stays on row 2 and player 2's state 24 on row 69 (`$10bc4`,
/// `$c404`), and the other two have no such test.
pub(super) fn edge(player: &mut Player, who: PlayerId, dir: DirBits, down: bool) {
    if anim_tick(player) != AnimStep::Ended {
        return;
    }
    let (low, high) = row_limits(who);
    let (held, step) = if down {
        (DirBits::DOWN, -1)
    } else {
        (DirBits::UP, 1)
    };
    let held_back = match who {
        PlayerId::One => down && player.world_y == low,
        PlayerId::Two => !down && player.world_y == high,
    };
    if dir.has(held) && !held_back {
        player.world_y += step;
        player.state_index = STATE_FALLING;
        enter_anim(
            player,
            match (who, down) {
                (PlayerId::One, false) => ANIM_P1_FALL,
                (PlayerId::One, true) => ANIM_P1_EDGE_DOWN_FALL,
                (PlayerId::Two, false) => ANIM_P2_EDGE_UP_FALL,
                (PlayerId::Two, true) => ANIM_P2_FALL,
            },
        );
    } else {
        player.state_index = STATE_IDLE;
        enter_anim(player, idle_anim(who));
    }
}

/// States 29 and 30, the diagonal jumps. ST `$10cb6` / `$10d48`, player 2's
/// `$c5aa` / `$c622`.
///
/// X moves [`DIAG_STEP`] on every pass, the last one included. Player 1 moves a
/// row on every pass but the last, within its limits. Player 2 moves a row only
/// when the sequence changes cell (`cmpa.l a1,a3`), and neither its X nor its
/// row is clamped.
pub(super) fn diagonal(player: &mut Player, who: PlayerId, down: bool) {
    player.facing = player.state_index;
    player.world_x += player.diag_step;
    if who == PlayerId::One {
        player.world_x = player.world_x.clamp(WALK_X_MIN, WALK_X_MAX);
    }
    let cell = player.anim_cell;
    if anim_tick(player) == AnimStep::Ended {
        player.state_index = STATE_IDLE;
        enter_anim(player, idle_anim(who));
        return;
    }
    let step = if down { -1 } else { 1 };
    match who {
        PlayerId::One => {
            let (low, high) = row_limits(who);
            player.world_y = (player.world_y + step).clamp(low, high);
        }
        PlayerId::Two if player.anim_cell != cell => player.world_y += step,
        PlayerId::Two => {}
    }
}
