//! Player 1's catches and running throws: the sequences of states 3, 4, 18
//! and 19 and the catch windows of its hit test. OpenSpec change
//! `player-one-offense`, groups 3 and 4; measured on
//! `tests/fixtures/p1_run.ndjson` and `p1_catch.ndjson`.

use super::{Anim, Frame, STATE_CATCH19, STATE_INTERCEPT, STATE_REACH, STATE_STUB, enter_anim};
use crate::disc::ACTIVE_RETIRE_STEP;
use crate::{DiscSlot, Player};

const fn f(x_delta: i16, hit_box: [i16; 4]) -> Frame {
    Frame { x_delta, hit_box }
}

macro_rules! sequences {
    ($($name:ident = $addr:literal, $holds:expr, $frames:expr, $doc:literal;)*) => {
        $(
            #[doc = $doc]
            pub const $name: Anim = Anim { start: $addr, holds: &$holds, frames: &$frames };
        )*
        /// Every sequence of this module, for [`super::anim_for`].
        pub const ANIMS: &[Anim] = &[$($name),*];
    };
}

sequences! {
    ANIM_P1_RUN_LEFT = 0x2d16, [4; 9], [
        f(0, [-6, 11, -19, 16]),
        f(0, [-9, 16, -17, 15]),
        f(0, [-10, 16, -17, 15]),
        f(0, [-11, 16, -17, 15]),
        f(0, [-2, 11, -19, 17]),
        f(0, [-3, 11, -20, 17]),
        f(0, [-8, 16, -19, 17]),
        f(0, [-8, 11, -20, 18]),
        f(-4, [-8, 11, -20, 18]),
    ], "ST `$2d16`, loaded at `$f458`: player 1's running throw to the left \
        (state 3). Lunges on its fifth cell and releases on its eighth.";
    ANIM_P1_RUN_RIGHT = 0x2cdc, [4; 9], [
        f(0, [-7, 11, -19, 16]),
        f(0, [-7, 16, -17, 15]),
        f(0, [-5, 16, -17, 15]),
        f(0, [-4, 16, -17, 15]),
        f(0, [-10, 11, -19, 17]),
        f(0, [-8, 11, -20, 17]),
        f(0, [-5, 16, -19, 17]),
        f(0, [1, 11, -20, 18]),
        f(4, [-1, 11, -20, 18]),
    ], "ST `$2cdc`, loaded at `$f4b8`: the same to the right (state 4).";
    ANIM_P1_AFTER_INTERCEPT = 0x2bdc, [4, 4, 4, 4, 4], [
        f(0, [-2, 11, -19, 17]),
        f(0, [-3, 11, -20, 17]),
        f(0, [-8, 16, -19, 17]),
        f(0, [-8, 11, -20, 18]),
        f(-4, [-8, 11, -20, 18]),
    ], "ST `$2bdc`, loaded at `$108dc` when state 18 commits: `ANIM_P1_THROW_RIGHT` \
        from its second cell.";
    ANIM_P1_MISSED_CATCH = 0x2c1a, [6, 6], [
        f(0, [-19, 16, -19, 17]),
        f(0, [-11, 11, -20, 17]),
    ], "ST `$2c1a`, loaded at `$11280` when state 18's catch misses.";
    ANIM_P1_CATCH19 = 0x2c2a, [6, 6, 6, 6], [
        f(0, [-4, 11, -20, 18]),
        f(0, [2, 11, -20, 18]),
        f(0, [3, 16, -19, 17]),
        f(0, [2, 11, -20, 18]),
    ], "ST `$2c2a`, loaded at `$11464`: stepping across to the right (state 19).";
    ANIM_P1_MISSED_CATCH19 = 0x2c46, [6, 6], [
        f(0, [3, 16, -19, 17]),
        f(0, [2, 11, -20, 17]),
    ], "ST `$2c46`, loaded at `$112b6` when state 19's catch misses.";
}

/// State 18 catches up to this far left of the player. ST `$11262` / `$1126c`.
const INTERCEPT_WINDOW: i16 = 0x1a;
/// State 19 catches up to this far right. ST `$112a2`.
const CATCH19_WINDOW: i16 = 0x1a;
/// State 27 catches this far to either side. ST `$112d2` / `$112dc`.
const REACH_WINDOW: i16 = 0x10;

/// Offer player 1 a disc of its own that crosses its depth at `x_cand`. ST
/// `$11012`-`$1102c`, `$1125e`-`$112f0`. True when it is caught, which retires
/// the disc and ends the hit test.
///
/// A miss in state 18 or 19 loads the recovery and state 17 and goes on to the
/// body box (`$11294`, `$112ca`); state 27 goes on unchanged (`$112f0`).
pub(super) fn catch_own(player: &mut Player, disc: &mut DiscSlot, x_cand: i16) -> bool {
    let x = player.world_x;
    let (window, missed) = match player.state_index {
        STATE_INTERCEPT => (x - INTERCEPT_WINDOW..=x, Some(ANIM_P1_MISSED_CATCH)),
        STATE_CATCH19 => (x..=x + CATCH19_WINDOW, Some(ANIM_P1_MISSED_CATCH19)),
        STATE_REACH => (x - REACH_WINDOW..=x + REACH_WINDOW, None),
        _ => return false,
    };
    if window.contains(&x_cand) {
        // $11276, $1127a.
        disc.active = disc.active.wrapping_add(ACTIVE_RETIRE_STEP);
        player.discs_out = player.discs_out.saturating_sub(1);
        return true;
    }
    if let Some(anim) = missed {
        player.state_index = STATE_STUB;
        enter_anim(player, anim);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::{STATE_IDLE, hit_test};
    use crate::{MatchRecord, PlayerId, TILE_CELLS, Tile};

    /// One disc crossing player 1's depth, 18, at `x` and below the body box.
    fn cross(state: u8, aim: PlayerId, x: i16) -> (Player, DiscSlot) {
        let mut player = Player {
            world_x: 100,
            world_y: 18,
            state_index: state,
            discs_out: 1,
            ..Player::default()
        };
        let mut disc = DiscSlot {
            active: crate::disc::ACTIVE_LIVE,
            aim,
            dir_kind: -1,
            ..DiscSlot::default()
        };
        let bank = [Tile::default(); TILE_CELLS];
        let record = &mut MatchRecord::default();
        let _ = hit_test(
            &mut player,
            &mut disc,
            x,
            0,
            19,
            18,
            &bank,
            record,
            &mut Vec::new(),
        );
        (player, disc)
    }

    /// The three windows' edges, `$1125e`-`$112f0`.
    #[test]
    fn each_pose_has_its_own_window() {
        for (state, lo, hi) in [
            (STATE_INTERCEPT, 74, 100),
            (STATE_CATCH19, 100, 126),
            (STATE_REACH, 84, 116),
        ] {
            for x in [lo - 1, lo, hi, hi + 1] {
                let (player, disc) = cross(state, PlayerId::One, x);
                let caught = (lo..=hi).contains(&x);
                assert_eq!(player.discs_out, i16::from(!caught), "state {state} x {x}");
                assert_eq!(disc.active != crate::disc::ACTIVE_LIVE, caught);
            }
        }
    }

    /// `$1100c tst.b ($11,a5); beq $11030`: the opponent's disc is not caught,
    /// and no pose is broken by it.
    #[test]
    fn an_opponents_disc_is_not_caught() {
        for state in [STATE_INTERCEPT, STATE_CATCH19, STATE_REACH, STATE_IDLE] {
            let (player, disc) = cross(state, PlayerId::Two, 100);
            assert_eq!(player.discs_out, 1);
            assert_eq!(player.state_index, state);
            assert_eq!(disc.active, crate::disc::ACTIVE_LIVE);
        }
    }
}
