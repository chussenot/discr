//! States only the opponent reaches: the right-hand catch (19), and the
//! sequences it and player 2's state 23 run. OpenSpec change
//! `live-opponent-animation`, group 2; measured on
//! `tests/fixtures/match_p2*.ndjson`. The shields are in [`super::shield`].

use super::{Anim, Frame};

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
    use crate::player::{STATE_INTERCEPT, enter_anim, intercept};
    use crate::{Input, Player, PlayerId};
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
