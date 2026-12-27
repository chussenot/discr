//! The shields, states 7 to 10, for both players. OpenSpec change
//! `player-one-offense`, groups 5 and 6; measured on
//! `tests/fixtures/shield_stance.ndjson`, `shield_deflect.ndjson` and
//! `match_p2*.ndjson` (player 2 came with `live-opponent-animation`).
//!
//! | | player 1 | player 2 |
//! |---|---|---|
//! | fire+down | `$f4d4`: left `$2e6e` state 9, right `$2e82` state 10, else `$2e50` state 8 | `$af50`: `$4882`, `$4896`, `$4864` |
//! | state 8 | `$1010a`: hold `$82` ; `$86` turns to 9, `$8a` to 10 | `$baa6` |
//! | state 9 | `$102f8`: hold `$86` ; `$82`/`$8a` turn back to 8 | `$bbf8` |
//! | state 10 | `$10426`: hold `$8a` ; `$82`/`$86` turn back to 8 | `$bd26` |
//! | state 7 | `$10100`: the swing, run the sequence out | `$ba9c` |
//! | deflection | `$11030`-`$110ec` | `$c87e`-`$c924` |
//!
//! Player 1's cells carry the same frame blocks as player 2's. What differs:
//! player 1's side stances and turns need room beside the player, player 2's
//! do not.
//!
//! **ST bug**, kept: the box a disc is tested against is three words
//! ([`Player::shield_box`]) that only the stances' handlers write, and the
//! disc loop runs first. A disc that crosses on the first pass in a stance is
//! tested against the box of the last one, or against zeroes at the start of
//! a match.

use super::{
    ANIM_P1_TURN_RIGHT, ANIM_P2_TURN_LEFT, ANIM_P2_TURN_RIGHT, ANIM_TURN, Anim, DiscSlot,
    STATE_STUB, STATE_TURN, STRUCK_Y_CEILING_P2, STRUCK_Y_FLOOR, anim_tail, anim_tick, can_stand,
    enter_anim, run_out, seq,
};
use crate::{
    Cue, DirBits, Event, Input, MatchRecord, Player, PlayerId, SteerHook, TILE_CELLS, Tile,
};

/// ST state 7: the shield swing.
pub const STATE_SHIELD_SWING: u8 = 7;
/// ST state 8: shield held up.
pub const STATE_SHIELD_UP: u8 = 8;
/// ST state 9: shield held left.
pub const STATE_SHIELD_LEFT: u8 = 9;
/// ST state 10: shield held right.
pub const STATE_SHIELD_RIGHT: u8 = 10;

/// How close in depth a disc must be for a stance to swing. ST `$1016a`,
/// `$bb06`.
const SWING_REACH: i16 = 10;
/// Disc height from which the high swing is picked, and, for player 1, the
/// depth at which the scan starts. ST `$10176`, `$bb12`; `$10134`.
const SWING_HIGH_Y: i16 = 0x50;
const P1_SCAN_DEPTH: i16 = 0x50;
/// How far to the side player 1 looks for floor before taking a side stance
/// (`$f4e0`, `$10216`), and the X values it needs to be inside (`$f520`,
/// `$f592`). The floor test itself is [`can_stand`]'s.
const P1_PROBE: i16 = 0x0d;
const P1_LEFT_OF: i16 = 0x1c;
const P1_RIGHT_OF: i16 = 0x84;
/// Rows a deflection pushes the defender back. ST `$110da`, `$c912`.
const PUSH_BACK: i16 = 2;

/// Player 1's sequences: player 2's frame blocks at its own addresses.
mod p1 {
    use super::{Anim, seq};

    macro_rules! same_cells {
        ($($name:ident = $start:literal as $p2:ident;)*) => {
            $(pub const $name: Anim = Anim { start: $start, ..seq::$p2 };)*
            pub const ANIMS: &[Anim] = &[$($name),*];
        };
    }

    same_cells! {
        UP = 0x2e50 as ANIM_P2_SHIELD_UP;
        UP_TO_LEFT = 0x2e5a as ANIM_P2_UP_TO_LEFT;
        UP_TO_RIGHT = 0x2e64 as ANIM_P2_UP_TO_RIGHT;
        LEFT = 0x2e6e as ANIM_P2_SHIELD_LEFT;
        LEFT_TO_UP = 0x2e78 as ANIM_P2_LEFT_TO_UP;
        RIGHT = 0x2e82 as ANIM_P2_SHIELD_RIGHT;
        RIGHT_TO_UP = 0x2e8c as ANIM_P2_RIGHT_TO_UP;
        SWING_UP_HIGH = 0x2e96 as ANIM_P2_SWING_UP_HIGH;
        SWING_UP_LOW = 0x2eb8 as ANIM_P2_SWING_UP_LOW;
        SWING_LEFT_HIGH = 0x2ee0 as ANIM_P2_SWING_LEFT_HIGH;
        SWING_LEFT_LOW = 0x2f02 as ANIM_P2_SWING_LEFT_LOW;
        SWING_RIGHT_HIGH = 0x2f2a as ANIM_P2_SWING_RIGHT_HIGH;
        SWING_RIGHT_LOW = 0x2f4c as ANIM_P2_SWING_RIGHT_LOW;
        EXIT = 0x2f88 as ANIM_P2_SHIELD_EXIT;
    }
}

/// Player 1's sequences, for [`super::anim_for`].
pub(super) const P1_ANIMS: &[Anim] = p1::ANIMS;

/// The held pose of a stance state.
pub(super) const fn stance(who: PlayerId, state: u8) -> Option<Anim> {
    Some(match (who, state) {
        (PlayerId::One, STATE_SHIELD_UP) => p1::UP,
        (PlayerId::One, STATE_SHIELD_LEFT) => p1::LEFT,
        (PlayerId::One, STATE_SHIELD_RIGHT) => p1::RIGHT,
        (PlayerId::Two, STATE_SHIELD_UP) => seq::ANIM_P2_SHIELD_UP,
        (PlayerId::Two, STATE_SHIELD_LEFT) => seq::ANIM_P2_SHIELD_LEFT,
        (PlayerId::Two, STATE_SHIELD_RIGHT) => seq::ANIM_P2_SHIELD_RIGHT,
        _ => return None,
    })
}

/// May this side stance be taken? Player 1 probes the floor beside it and
/// keeps away from the court's edge; player 2 does neither.
fn room(player: &Player, who: PlayerId, side: u8, own_bank: &[Tile; TILE_CELLS]) -> bool {
    if who == PlayerId::Two {
        return true;
    }
    let (offset, inside) = if side == STATE_SHIELD_LEFT {
        (-P1_PROBE, player.world_x > P1_LEFT_OF)
    } else {
        (P1_PROBE, player.world_x < P1_RIGHT_OF)
    };
    inside && can_stand(player, who, player.world_x + offset, own_bank)
}

/// `$f4d4` / `$af50`: fire with down raises the shield. A side with no room
/// gives the upward one.
pub(super) fn enter(
    player: &mut Player,
    who: PlayerId,
    input: Input,
    own_bank: &[Tile; TILE_CELLS],
) {
    let side = if input.dir.has(DirBits::LEFT) {
        STATE_SHIELD_LEFT
    } else if input.dir.has(DirBits::RIGHT) {
        STATE_SHIELD_RIGHT
    } else {
        STATE_SHIELD_UP
    };
    let state = if side != STATE_SHIELD_UP && room(player, who, side, own_bank) {
        player.threw_left = side == STATE_SHIELD_RIGHT;
        side
    } else {
        STATE_SHIELD_UP
    };
    if let Some(anim) = stance(who, state) {
        player.state_index = state;
        enter_anim(player, anim);
        run_out(player, who);
    }
}

/// States 8, 9 and 10, apart from the swing (see [`shield_watch`]).
///
/// While the turn into the stance is over and the held pose shows, the stance
/// compares the whole joystick byte. Its own value keeps the pose without
/// ever storing the cursor, another stance's value starts a turn to it, and
/// anything else drops the shield into state 17.
pub(super) fn step(
    player: &mut Player,
    who: PlayerId,
    input: Input,
    own_bank: &[Tile; TILE_CELLS],
) {
    let state = player.state_index;
    let Some(pose) = stance(who, state) else {
        return;
    };
    // $10110-$1011a: written first, on every run of the handler.
    player.shield_box = match state {
        STATE_SHIELD_LEFT => [-2, -25, -10],
        STATE_SHIELD_RIGHT => [2, 10, 25],
        _ => [0, -6, 6],
    };
    if player.anim_cursor != pose.start {
        run_out(player, who);
        return;
    }
    let byte = input.dir.0 | if input.fire_held { 0x80 } else { 0 };
    let turn = match (state, byte) {
        (STATE_SHIELD_UP, 0x82) | (STATE_SHIELD_LEFT, 0x86) | (STATE_SHIELD_RIGHT, 0x8a) => None,
        (STATE_SHIELD_UP, 0x86) => Some(STATE_SHIELD_LEFT),
        (STATE_SHIELD_UP, 0x8a) => Some(STATE_SHIELD_RIGHT),
        (STATE_SHIELD_LEFT, 0x82 | 0x8a) | (STATE_SHIELD_RIGHT, 0x82 | 0x86) => {
            Some(STATE_SHIELD_UP)
        }
        _ => {
            // $101c2 / $bb5c: `rts`, so the tail waits for state 17.
            player.state_index = STATE_STUB;
            enter_anim(player, exit(who, state));
            return;
        }
    };
    let turn = turn.filter(|&to| to == STATE_SHIELD_UP || room(player, who, to, own_bank));
    let Some(to) = turn else {
        // $101d8 / $bb72: the tail without the cursor store.
        anim_tail(player, true);
        return;
    };
    player.pending_state = to;
    player.state_index = STATE_TURN;
    enter_anim(player, turn_between(who, state, to));
    anim_tick(player);
}

/// The one-cell sequence of a turn between two stances.
const fn turn_between(who: PlayerId, from: u8, to: u8) -> Anim {
    match (who, from, to) {
        (PlayerId::One, _, STATE_SHIELD_LEFT) => p1::UP_TO_LEFT,
        (PlayerId::One, _, STATE_SHIELD_RIGHT) => p1::UP_TO_RIGHT,
        (PlayerId::One, STATE_SHIELD_LEFT, _) => p1::LEFT_TO_UP,
        (PlayerId::One, _, _) => p1::RIGHT_TO_UP,
        (PlayerId::Two, _, STATE_SHIELD_LEFT) => seq::ANIM_P2_UP_TO_LEFT,
        (PlayerId::Two, _, STATE_SHIELD_RIGHT) => seq::ANIM_P2_UP_TO_RIGHT,
        (PlayerId::Two, STATE_SHIELD_LEFT, _) => seq::ANIM_P2_LEFT_TO_UP,
        (PlayerId::Two, _, _) => seq::ANIM_P2_RIGHT_TO_UP,
    }
}

/// The sequence state 17 runs after a stance is let go.
const fn exit(who: PlayerId, state: u8) -> Anim {
    match (who, state) {
        (PlayerId::One, STATE_SHIELD_LEFT) => ANIM_TURN,
        (PlayerId::One, STATE_SHIELD_RIGHT) => ANIM_P1_TURN_RIGHT,
        (PlayerId::One, _) => p1::EXIT,
        (PlayerId::Two, STATE_SHIELD_LEFT) => ANIM_P2_TURN_LEFT,
        (PlayerId::Two, STATE_SHIELD_RIGHT) => ANIM_P2_TURN_RIGHT,
        (PlayerId::Two, _) => seq::ANIM_P2_SHIELD_EXIT,
    }
}

/// Should this player's held shield swing this pass? ST `$1012e`-`$101aa` and
/// `$baca`-`$bb46`, and their two copies each.
///
/// The test runs inside the stance's handler, on the cursor as it stands
/// before the tail, so call this before [`super::step`] and hand the answer to
/// [`shield_swing`] after it. The disc looked for is the one nearest the far
/// side of the player, among those still approaching that have not passed it.
#[must_use]
pub fn shield_watch(player: &Player, who: PlayerId, discs: &[DiscSlot]) -> Option<Anim> {
    let state = player.state_index;
    let pose = stance(who, state)?;
    if player.anim_cursor != pose.start {
        return None;
    }
    let y = player.world_y;
    // `min_by_key` and `rev().max_by_key` both keep the first of equals, as
    // the strict compare at $1014e / $baea does.
    let live = discs.iter().filter(|d| d.occupied());
    let disc = match who {
        PlayerId::One => live
            .filter(|d| d.dir_kind < 0 && d.world_z >= y && d.world_z < P1_SCAN_DEPTH)
            .min_by_key(|d| d.world_z)
            .filter(|d| d.world_z - SWING_REACH <= y),
        PlayerId::Two => live
            .rev()
            .filter(|d| d.dir_kind >= 0 && d.world_z <= y && d.world_z >= 0)
            .max_by_key(|d| d.world_z)
            .filter(|d| d.world_z + SWING_REACH >= y),
    }?;
    let high = disc.world_y >= SWING_HIGH_Y;
    let (up, left, right) = match (who, high) {
        (PlayerId::One, true) => (p1::SWING_UP_HIGH, p1::SWING_LEFT_HIGH, p1::SWING_RIGHT_HIGH),
        (PlayerId::One, false) => (p1::SWING_UP_LOW, p1::SWING_LEFT_LOW, p1::SWING_RIGHT_LOW),
        (PlayerId::Two, true) => (
            seq::ANIM_P2_SWING_UP_HIGH,
            seq::ANIM_P2_SWING_LEFT_HIGH,
            seq::ANIM_P2_SWING_RIGHT_HIGH,
        ),
        (PlayerId::Two, false) => (
            seq::ANIM_P2_SWING_UP_LOW,
            seq::ANIM_P2_SWING_LEFT_LOW,
            seq::ANIM_P2_SWING_RIGHT_LOW,
        ),
    };
    Some(match state {
        STATE_SHIELD_LEFT => left,
        STATE_SHIELD_RIGHT => right,
        _ => up,
    })
}

/// Start the swing [`shield_watch`] chose: state 7, and the tail once.
pub fn shield_swing(player: &mut Player, anim: Anim) {
    player.state_index = STATE_SHIELD_SWING;
    enter_anim(player, anim);
    anim_tick(player);
}

/// A player's shield against a disc that has just crossed its depth. ST
/// `$11030`-`$110ec` and `$c87e`-`$c924`.
///
/// Returns the disc's new `world_z` if the shield takes it: the disc turns
/// round, picks up the stance's sideways push, and the defender is pushed one
/// step back. An opponent's disc becomes the defender's, except for player 1
/// in training (`$110b0`; player 2's copy has no such test). The caller moves
/// the four possession counters when the owner changes. In training's third
/// stage player 1's return of the opponent's disc scores a point (`$110d6`).
///
/// A disc outside the box is left for the body box. Height is not tested.
pub(super) fn deflect(
    player: &mut Player,
    who: PlayerId,
    disc: &mut DiscSlot,
    x_cand: i16,
    z_cand: i16,
    record: &mut MatchRecord,
    events: &mut Vec<Event>,
) -> Option<i16> {
    if !(STATE_SHIELD_SWING..=STATE_SHIELD_RIGHT).contains(&player.state_index) {
        return None;
    }
    let [push, low, high] = player.shield_box;
    let x = player.world_x;
    let approaching = match who {
        PlayerId::One => disc.dir_kind < 0,
        PlayerId::Two => disc.dir_kind >= 0,
    };
    if x_cand < x + low - 8 || x_cand > x + high + 4 || !approaching {
        return None;
    }
    events.push(Event::Sound(Cue::Parry)); // $11086 / $c8d4
    disc.hook = SteerHook::None;
    disc.dir_kind = disc.dir_kind.wrapping_neg();
    disc.vel_x += push;
    // $110aa: only the other side's disc changes hands or scores.
    let training = record.training_stage().filter(|_| who == PlayerId::One);
    if training.is_none() {
        disc.aim = who;
    } else if training == Some(2) && disc.aim == PlayerId::Two {
        // $110ce-$110d6.
        record.award_point(PlayerId::One);
    }
    player.world_y = match who {
        PlayerId::One => (player.world_y - PUSH_BACK).max(STRUCK_Y_FLOOR),
        PlayerId::Two => (player.world_y + PUSH_BACK).min(STRUCK_Y_CEILING_P2),
    };
    Some(z_cand + disc.dir_kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stance_on_its_pose(who: PlayerId, state: u8) -> Player {
        let mut p = Player {
            state_index: state,
            world_x: 80,
            ..Player::default()
        };
        enter_anim(&mut p, stance(who, state).expect("a stance"));
        p
    }

    fn byte(value: u8) -> Input {
        Input {
            dir: DirBits(value & 0x0f),
            fire_held: value & 0x80 != 0,
        }
    }

    /// Every turn, of which the recordings show a few per player.
    #[test]
    fn a_held_shield_turns_or_lets_go_by_the_whole_joystick_byte() {
        let floor = [Tile {
            tile_type: 1,
            hp: 1,
        }; TILE_CELLS];
        for who in [PlayerId::One, PlayerId::Two] {
            for (state, value, pending) in [
                (STATE_SHIELD_UP, 0x86, STATE_SHIELD_LEFT),
                (STATE_SHIELD_UP, 0x8a, STATE_SHIELD_RIGHT),
                (STATE_SHIELD_LEFT, 0x82, STATE_SHIELD_UP),
                (STATE_SHIELD_LEFT, 0x8a, STATE_SHIELD_UP),
                (STATE_SHIELD_RIGHT, 0x82, STATE_SHIELD_UP),
                (STATE_SHIELD_RIGHT, 0x86, STATE_SHIELD_UP),
            ] {
                let mut p = stance_on_its_pose(who, state);
                step(&mut p, who, byte(value), &floor);
                assert_eq!((p.state_index, p.pending_state), (STATE_TURN, pending));
            }
            let mut p = stance_on_its_pose(who, STATE_SHIELD_LEFT);
            step(&mut p, who, byte(0), &floor);
            assert_eq!(
                (p.state_index, p.anim_cursor),
                (STATE_STUB, exit(who, STATE_SHIELD_LEFT).start)
            );
        }
    }
}
