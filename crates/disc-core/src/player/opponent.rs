//! States only the opponent reaches: the shield (7 to 10), the right-hand
//! catch (19), and the sequences those and player 2's state 23 run. OpenSpec change `live-opponent-animation`, group 2; measured on
//! `tests/fixtures/match_p2*.ndjson`.
//!
//! ```text
//! $af50  fire+down           -> left $4882 state 9, right $4896 state 10, else $4864 state 8
//! $baa6  state 8             hold $82 ; $86 turns to 9, $8a to 10
//! $bbf8  state 9             hold $86 ; $82/$8a turn back to 8
//! $bd26  state 10            hold $8a ; $82/$86 turn back to 8
//! $ba9c  state 7             the swing: run the sequence out
//! ```
//!
//! The disc loop reads the box the stances write to `$6d44`-`$6d48`: see
//! [`deflect`].

use super::{
    Anim, DiscSlot, Frame, STATE_STUB, STATE_TURN, anim_tail, anim_tick, enter_anim, run_out,
};
use crate::{DirBits, Input, Player, PlayerId, SteerHook};

/// ST state 7: the shield swing.
pub const STATE_SHIELD_SWING: u8 = 7;
/// ST state 8: shield held up.
pub const STATE_SHIELD_UP: u8 = 8;
/// ST state 9: shield held left.
pub const STATE_SHIELD_LEFT: u8 = 9;
/// ST state 10: shield held right.
pub const STATE_SHIELD_RIGHT: u8 = 10;
/// How close in depth a disc must be for a stance to swing. ST `$bb06`.
const SWING_REACH: i16 = 10;
/// Disc height from which the high swing is picked. ST `$bb12`.
const SWING_HIGH_Y: i16 = 0x50;

/// The held pose of a stance state.
pub(super) const fn stance(state: u8) -> Option<Anim> {
    match state {
        STATE_SHIELD_UP => Some(seq::ANIM_P2_SHIELD_UP),
        STATE_SHIELD_LEFT => Some(seq::ANIM_P2_SHIELD_LEFT),
        STATE_SHIELD_RIGHT => Some(seq::ANIM_P2_SHIELD_RIGHT),
        _ => None,
    }
}

/// `$af50`-`$afac`: fire with down raises the shield.
pub(super) fn enter_shield(player: &mut Player, input: Input) {
    let state = if input.dir.has(DirBits::LEFT) {
        player.threw_left = false;
        STATE_SHIELD_LEFT
    } else if input.dir.has(DirBits::RIGHT) {
        player.threw_left = true;
        STATE_SHIELD_RIGHT
    } else {
        STATE_SHIELD_UP
    };
    if let Some(anim) = stance(state) {
        player.state_index = state;
        enter_anim(player, anim);
        run_out(player, PlayerId::Two);
    }
}

/// States 8, 9 and 10, apart from the swing (see [`shield_watch`]).
///
/// While the turn into the stance is over and the held pose shows, the stance
/// compares the whole joystick byte. Its own value keeps the pose without
/// ever storing the cursor, another stance's value starts a turn to it, and
/// anything else drops the shield into state 17.
pub(super) fn shield(player: &mut Player, input: Input) {
    let state = player.state_index;
    let Some(pose) = stance(state) else { return };
    if player.anim_cursor != pose.start {
        run_out(player, PlayerId::Two);
        return;
    }
    let byte = input.dir.0 | if input.fire_held { 0x80 } else { 0 };
    let turn = match (state, byte) {
        (STATE_SHIELD_UP, 0x82) | (STATE_SHIELD_LEFT, 0x86) | (STATE_SHIELD_RIGHT, 0x8a) => {
            // $bb72: the tail without the cursor store.
            anim_tail(player, true);
            return;
        }
        (STATE_SHIELD_UP, 0x86) => Some((STATE_SHIELD_LEFT, seq::ANIM_P2_UP_TO_LEFT)),
        (STATE_SHIELD_UP, 0x8a) => Some((STATE_SHIELD_RIGHT, seq::ANIM_P2_UP_TO_RIGHT)),
        (STATE_SHIELD_LEFT, 0x82 | 0x8a) => Some((STATE_SHIELD_UP, seq::ANIM_P2_LEFT_TO_UP)),
        (STATE_SHIELD_RIGHT, 0x82 | 0x86) => Some((STATE_SHIELD_UP, seq::ANIM_P2_RIGHT_TO_UP)),
        _ => None,
    };
    if let Some((pending, anim)) = turn {
        player.pending_state = pending;
        player.state_index = STATE_TURN;
        enter_anim(player, anim);
        anim_tick(player);
    } else {
        // $bb5c / $bcb0 / $bdde: `rts`, so the tail waits for state 17.
        player.state_index = STATE_STUB;
        enter_anim(
            player,
            match state {
                STATE_SHIELD_LEFT => super::ANIM_P2_TURN_LEFT,
                STATE_SHIELD_RIGHT => super::ANIM_P2_TURN_RIGHT,
                _ => seq::ANIM_P2_SHIELD_EXIT,
            },
        );
    }
}

/// Should player 2's held shield swing this pass? ST `$babc`-`$bb46` and its
/// two copies.
///
/// The test runs inside the stance's handler, on the cursor as it stands
/// before the tail, so call this before [`super::step`] and hand the answer to
/// [`shield_swing`] after it. The disc looked for is the deepest one still
/// approaching that has not passed the player.
#[must_use]
pub fn shield_watch(player: &Player, discs: &[DiscSlot]) -> Option<Anim> {
    let pose = stance(player.state_index)?;
    if player.anim_cursor != pose.start {
        return None;
    }
    let mut best: Option<&DiscSlot> = None;
    for d in discs {
        if d.occupied()
            && d.dir_kind >= 0
            && d.world_z <= player.world_y
            && d.world_z > best.map_or(-1, |b| b.world_z)
        {
            best = Some(d);
        }
    }
    let disc = best.filter(|d| d.world_z + SWING_REACH >= player.world_y)?;
    let high = disc.world_y >= SWING_HIGH_Y;
    Some(match (player.state_index, high) {
        (STATE_SHIELD_UP, true) => seq::ANIM_P2_SWING_UP_HIGH,
        (STATE_SHIELD_UP, false) => seq::ANIM_P2_SWING_UP_LOW,
        (STATE_SHIELD_LEFT, true) => seq::ANIM_P2_SWING_LEFT_HIGH,
        (STATE_SHIELD_LEFT, false) => seq::ANIM_P2_SWING_LEFT_LOW,
        (_, true) => seq::ANIM_P2_SWING_RIGHT_HIGH,
        (_, false) => seq::ANIM_P2_SWING_RIGHT_LOW,
    })
}

/// Start the swing [`shield_watch`] chose: state 7, and the tail once.
pub fn shield_swing(player: &mut Player, anim: Anim) {
    player.state_index = STATE_SHIELD_SWING;
    enter_anim(player, anim);
    anim_tick(player);
}

/// What a stance writes to `$6d44`, `$6d46` and `$6d48`: the velocity it adds
/// to a disc and the two ends of the box, from the player's X. A swing keeps
/// the values of the stance it came from, which its sequence names.
fn shield_box(player: &Player) -> Option<(i16, i16, i16)> {
    const UP: (i16, i16, i16) = (0, -6, 6);
    const LEFT: (i16, i16, i16) = (-2, -25, -10);
    const RIGHT: (i16, i16, i16) = (2, 10, 25);
    match player.state_index {
        STATE_SHIELD_UP => Some(UP),
        STATE_SHIELD_LEFT => Some(LEFT),
        STATE_SHIELD_RIGHT => Some(RIGHT),
        STATE_SHIELD_SWING => Some(match player.anim_base {
            a if a == seq::ANIM_P2_SWING_LEFT_HIGH.start => LEFT,
            a if a == seq::ANIM_P2_SWING_LEFT_LOW.start => LEFT,
            a if a == seq::ANIM_P2_SWING_RIGHT_HIGH.start => RIGHT,
            a if a == seq::ANIM_P2_SWING_RIGHT_LOW.start => RIGHT,
            _ => UP,
        }),
        _ => None,
    }
}

/// Player 2's shield against a disc that has just crossed its depth. ST
/// `$c87e`-`$c924`.
///
/// Returns the disc's new `world_z` if the shield takes it: the disc turns
/// round, picks up the stance's sideways push and belongs to player 2, and the
/// defender is pushed one step back. The caller moves the four possession
/// counters when the owner changes (`$c8fe`-`$c90a`).
pub(super) fn deflect(
    player: &mut Player,
    disc: &mut DiscSlot,
    x_cand: i16,
    z_cand: i16,
) -> Option<i16> {
    let (push, low, high) = shield_box(player)?;
    let x = player.world_x;
    // $c892-$c8b6: the box, and only a disc still approaching.
    if x_cand < x + low - 8 || x_cand > x + high + 4 || disc.dir_kind < 0 {
        return None;
    }
    disc.hook = SteerHook::None;
    disc.dir_kind = disc.dir_kind.wrapping_neg();
    disc.vel_x += push;
    disc.aim = PlayerId::Two;
    player.world_y = (player.world_y + 2).min(super::STRUCK_Y_CEILING_P2);
    Some(z_cand + disc.dir_kind)
}

/// The frame-block values of one cell.
const fn f(x_delta: i16, hit_box: [i16; 4]) -> Frame {
    Frame { x_delta, hit_box }
}

/// The sequences, read out of the image at the addresses named.
pub mod seq {
    use super::{Anim, f};

    /// ST `$4784`, loaded at `$ac1c`: player 2 out of energy (state 23). Terminal.
    pub const ANIM_P2_DEAD: Anim = Anim {
        start: 0x4784,
        holds: &[4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4],
        frames: &[
            f(0, [-4, 11, -14, 12]),
            f(0, [-4, 11, -11, 10]),
            f(0, [-4, 11, -11, 9]),
            f(0, [-4, 11, -11, 9]),
            f(0, [-4, 11, -11, 9]),
            f(0, [-4, 11, -11, 9]),
            f(0, [-4, 11, -11, 9]),
            f(0, [-4, 11, -11, 9]),
            f(0, [-4, 11, -11, 9]),
            f(0, [-4, 11, -11, 9]),
            f(0, [-4, 11, -13, 12]),
            f(0, [-3, 11, -13, 12]),
            f(0, [-3, 5, -16, 14]),
            f(0, [-2, 5, -14, 12]),
            f(0, [-1, 5, -13, 12]),
            f(0, [0, 5, -11, 9]),
        ],
    };
    /// ST `$499c`, loaded at `$bb5c`: letting go of an upward shield, run by state 17.
    pub const ANIM_P2_SHIELD_EXIT: Anim = Anim {
        start: 0x499c,
        holds: &[4],
        frames: &[f(0, [-4, 11, -19, 16])],
    };
    /// ST `$4864`, loaded at `$af98`: shield held up (state 8).
    pub const ANIM_P2_SHIELD_UP: Anim = Anim {
        start: 0x4864,
        holds: &[4],
        frames: &[f(0, [-3, 11, -17, 15])],
    };
    /// ST `$4882`, loaded at `$af58`: shield held left (state 9).
    pub const ANIM_P2_SHIELD_LEFT: Anim = Anim {
        start: 0x4882,
        holds: &[4],
        frames: &[f(0, [-12, 11, -18, 15])],
    };
    /// ST `$4896`, loaded at `$af7c`: shield held right (state 10).
    pub const ANIM_P2_SHIELD_RIGHT: Anim = Anim {
        start: 0x4896,
        holds: &[4],
        frames: &[f(0, [2, 11, -18, 15])],
    };
    /// ST `$486e`, loaded at `$bbba`: the turn from state 8 to 9.
    pub const ANIM_P2_UP_TO_LEFT: Anim = Anim {
        start: 0x486e,
        holds: &[4],
        frames: &[f(0, [-6, 11, -18, 15])],
    };
    /// ST `$4878`, loaded at `$bbe0`: the turn from state 8 to 10.
    pub const ANIM_P2_UP_TO_RIGHT: Anim = Anim {
        start: 0x4878,
        holds: &[4],
        frames: &[f(0, [-3, 11, -18, 15])],
    };
    /// ST `$488c`, loaded at `$bd0e`: the turn from state 9 to 8.
    pub const ANIM_P2_LEFT_TO_UP: Anim = Anim {
        start: 0x488c,
        holds: &[4],
        frames: &[f(0, [-6, 11, -18, 15])],
    };
    /// ST `$48a0`, loaded at `$be3c`: the turn from state 10 to 8.
    pub const ANIM_P2_RIGHT_TO_UP: Anim = Anim {
        start: 0x48a0,
        holds: &[4],
        frames: &[f(0, [-3, 11, -18, 15])],
    };
    /// ST `$48aa`, loaded at `$bb32`: swing from state 8, disc at height 80 or more.
    pub const ANIM_P2_SWING_UP_HIGH: Anim = Anim {
        start: 0x48aa,
        holds: &[4, 4, 4, 4, 4],
        frames: &[
            f(0, [-2, 11, -17, 15]),
            f(0, [-3, 11, -18, 15]),
            f(0, [-4, 11, -19, 16]),
            f(0, [-3, 11, -16, 14]),
            f(0, [-3, 11, -19, 16]),
        ],
    };
    /// ST `$48cc`, loaded at `$bb1a`: swing from state 8, disc below 80.
    pub const ANIM_P2_SWING_UP_LOW: Anim = Anim {
        start: 0x48cc,
        holds: &[4, 4, 4, 4, 4, 4],
        frames: &[
            f(0, [-3, 11, -20, 17]),
            f(0, [-3, 11, -25, 20]),
            f(0, [-4, 11, -29, 21]),
            f(0, [-3, 5, -23, 18]),
            f(0, [-3, 11, -15, 13]),
            f(0, [-3, 11, -19, 16]),
        ],
    };
    /// ST `$48f4`, loaded at `$bc86`: the same from state 9, high.
    pub const ANIM_P2_SWING_LEFT_HIGH: Anim = Anim {
        start: 0x48f4,
        holds: &[4, 4, 4, 4, 4],
        frames: &[
            f(0, [-15, 11, -17, 15]),
            f(0, [-15, 11, -17, 15]),
            f(0, [-16, 16, -19, 16]),
            f(0, [-12, 11, -17, 15]),
            f(0, [-13, 11, -20, 17]),
        ],
    };
    /// ST `$4916`, loaded at `$bc6e`: the same from state 9, low.
    pub const ANIM_P2_SWING_LEFT_LOW: Anim = Anim {
        start: 0x4916,
        holds: &[4, 4, 4, 4, 4, 4],
        frames: &[
            f(0, [-14, 11, -22, 19]),
            f(0, [-17, 16, -26, 21]),
            f(0, [-22, 16, -29, 21]),
            f(0, [-14, 11, -21, 17]),
            f(0, [-12, 11, -17, 15]),
            f(0, [-13, 11, -20, 17]),
        ],
    };
    /// ST `$493e`, loaded at `$bdb4`: the same from state 10, high.
    pub const ANIM_P2_SWING_RIGHT_HIGH: Anim = Anim {
        start: 0x493e,
        holds: &[4, 4, 4, 4, 4],
        frames: &[
            f(0, [2, 11, -17, 15]),
            f(0, [2, 11, -17, 15]),
            f(0, [3, 16, -19, 16]),
            f(0, [5, 11, -17, 15]),
            f(0, [2, 11, -20, 17]),
        ],
    };
    /// ST `$4960`, loaded at `$bd9c`: the same from state 10, low.
    pub const ANIM_P2_SWING_RIGHT_LOW: Anim = Anim {
        start: 0x4960,
        holds: &[4, 4, 4, 4, 4, 4],
        frames: &[
            f(0, [1, 11, -22, 19]),
            f(0, [3, 16, -26, 21]),
            f(0, [4, 16, -29, 21]),
            f(0, [4, 11, -21, 17]),
            f(0, [5, 11, -17, 15]),
            f(0, [2, 11, -20, 17]),
        ],
    };
    /// ST `$463e`, loaded at `$cca0`: player 2 stepping across to a disc on its right (state 19).
    pub const ANIM_P2_CATCH19: Anim = Anim {
        start: 0x463e,
        holds: &[6, 6, 6, 6],
        frames: &[
            f(0, [-4, 11, -20, 18]),
            f(0, [2, 11, -20, 18]),
            f(0, [3, 16, -19, 17]),
            f(0, [2, 11, -20, 18]),
        ],
    };
    /// ST `$45c8`, loaded at `$c22a` when state 19 commits: `$45c2`'s second cell on.
    pub const ANIM_P2_CATCH19_COMMIT: Anim = Anim {
        start: 0x45c8,
        holds: &[4, 4, 4, 4, 4],
        frames: &[
            f(0, [-10, 11, -19, 17]),
            f(0, [-8, 11, -20, 17]),
            f(0, [-5, 16, -19, 17]),
            f(0, [1, 11, -20, 18]),
            f(4, [-1, 11, -20, 18]),
        ],
    };
    /// ST `$465a`, loaded at `$caee`: state 19's catch missed.
    pub const ANIM_P2_MISSED_CATCH19: Anim = Anim {
        start: 0x465a,
        holds: &[6, 6],
        frames: &[f(0, [3, 16, -19, 17]), f(0, [2, 11, -20, 17])],
    };

    /// Every sequence above, for [`super::anim_for`].
    pub const ANIMS: &[Anim] = &[
        ANIM_P2_DEAD,
        ANIM_P2_SHIELD_EXIT,
        ANIM_P2_SHIELD_UP,
        ANIM_P2_SHIELD_LEFT,
        ANIM_P2_SHIELD_RIGHT,
        ANIM_P2_UP_TO_LEFT,
        ANIM_P2_UP_TO_RIGHT,
        ANIM_P2_LEFT_TO_UP,
        ANIM_P2_RIGHT_TO_UP,
        ANIM_P2_SWING_UP_HIGH,
        ANIM_P2_SWING_UP_LOW,
        ANIM_P2_SWING_LEFT_HIGH,
        ANIM_P2_SWING_LEFT_LOW,
        ANIM_P2_SWING_RIGHT_HIGH,
        ANIM_P2_SWING_RIGHT_LOW,
        ANIM_P2_CATCH19,
        ANIM_P2_CATCH19_COMMIT,
        ANIM_P2_MISSED_CATCH19,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::{ANIM_P2_TURN_LEFT, STATE_INTERCEPT, intercept};

    fn stance_on_its_pose(state: u8) -> Player {
        let mut p = Player {
            state_index: state,
            ..Player::default()
        };
        enter_anim(&mut p, stance(state).expect("a stance"));
        p
    }

    fn byte(value: u8) -> Input {
        Input {
            dir: DirBits(value & 0x0f),
            fire_edge: false,
            fire_held: value & 0x80 != 0,
        }
    }

    /// The turns between stances, and letting go of a left one, are read from
    /// `$bb4a`, `$bc9e` and `$bdcc`: the recordings never show them.
    #[test]
    fn a_held_shield_turns_or_lets_go_by_the_whole_joystick_byte() {
        for (state, value, pending) in [
            (STATE_SHIELD_UP, 0x86, STATE_SHIELD_LEFT),
            (STATE_SHIELD_UP, 0x8a, STATE_SHIELD_RIGHT),
            (STATE_SHIELD_LEFT, 0x82, STATE_SHIELD_UP),
            (STATE_SHIELD_LEFT, 0x8a, STATE_SHIELD_UP),
            (STATE_SHIELD_RIGHT, 0x82, STATE_SHIELD_UP),
            (STATE_SHIELD_RIGHT, 0x86, STATE_SHIELD_UP),
        ] {
            let mut p = stance_on_its_pose(state);
            shield(&mut p, byte(value));
            assert_eq!((p.state_index, p.pending_state), (STATE_TURN, pending));
        }
        let mut p = stance_on_its_pose(STATE_SHIELD_LEFT);
        shield(&mut p, byte(0));
        assert_eq!(
            (p.state_index, p.anim_cursor),
            (STATE_STUB, ANIM_P2_TURN_LEFT.start)
        );
    }

    /// `$c196`'s tail ends in state 0 at `$ac78`; `$1089e` is the same for
    /// player 1. Both poses are four cells of six.
    #[test]
    fn an_intercept_without_fire_ends_in_idle_for_both_players() {
        for who in [PlayerId::One, PlayerId::Two] {
            let mut p = Player {
                state_index: STATE_INTERCEPT,
                disc_cap: 4,
                ..Player::default()
            };
            enter_anim(&mut p, crate::player::intercept_anim(who));
            for _ in 0..23 {
                intercept(&mut p, who, Input::default());
            }
            assert_eq!(p.state_index, STATE_INTERCEPT, "{who:?}");
            intercept(&mut p, who, Input::default());
            assert_eq!(p.state_index, crate::player::STATE_IDLE, "{who:?}");
        }
    }
}
