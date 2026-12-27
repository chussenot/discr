//! falling-and-floor-loss group 3. The frame-exact behaviour is gated by
//! `tests/fixtures/fall_p1.ndjson` and `fall_p2.ndjson` (`mise run
//! core-check`); these cover what those two recordings do not reach.

use disc_core::player::{self, STATE_FALLING, floor_check};
use disc_core::{Cue, DirBits, Event, GameState, Input, Player, PlayerId, TILE_CELLS, Tile};

const SOLID: Tile = Tile {
    tile_type: 1,
    hp: 1,
};
const HOLE: [Tile; TILE_CELLS] = [Tile {
    tile_type: 0,
    hp: 0,
}; TILE_CELLS];

fn standing(state_index: u8, world_y: i16) -> Player {
    Player {
        world_x: 117,
        world_y,
        state_index,
        ..Player::default()
    }
}

/// `$10f36`-`$10f64` / `$c78c`-`$c7b4`: a jump (21, 22, 29, 30) and a fall are
/// not tested; the check runs again once the jump is over.
#[test]
fn a_jump_is_checked_only_after_landing() {
    for state in [0x15, 0x16, 0x1d, 0x1e, STATE_FALLING] {
        let mut p = standing(state, 18);
        assert!(!floor_check(&mut p, PlayerId::One, &HOLE));
        assert_eq!(p.state_index, state);
        assert_eq!(p.grid_cell, 15, "the cell is still stored");
    }
    let mut p = standing(0, 18);
    assert!(floor_check(&mut p, PlayerId::One, &HOLE));
    assert_eq!(p.state_index, STATE_FALLING);
}

/// `$10f26 cmpi.w #$e; ble` for player 1, `$c77c cmpi.w #$3a; bgt` for player 2.
#[test]
fn each_player_has_its_own_row_boundary() {
    let cell = |who, y| {
        let mut p = standing(0, y);
        floor_check(&mut p, who, &[SOLID; TILE_CELLS]);
        p.grid_cell
    };
    assert_eq!((cell(PlayerId::One, 14), cell(PlayerId::One, 15)), (11, 15));
    assert_eq!((cell(PlayerId::Two, 58), cell(PlayerId::Two, 59)), (15, 11));
}

/// The handler reads no input, and the sequence is counted once however long
/// the match goes on (`$6c83`, then `$6cab` stops the dispatch).
#[test]
fn a_fall_cannot_be_steered_and_counts_once() {
    let mut st = GameState {
        players: [standing(0, 18), standing(0, 54)],
        tiles_far: [SOLID; TILE_CELLS],
        ..GameState::default()
    };
    for p in &mut st.players {
        player::enter_anim(p, player::ANIM_P1_IDLE);
    }
    let push = Input {
        dir: DirBits::LEFT,
        fire_held: true,
    };
    let events = st.tick([Input::default(); 2]);
    assert!(events.contains(&Event::PlayerFell {
        player: PlayerId::One
    }));
    // `$10f92`, the floor gone.
    assert!(events.contains(&Event::Sound(Cue::Fall(PlayerId::One))));
    for _ in 0..400 {
        st.tick([push, Input::default()]);
    }
    let [loser, winner] = st.players;
    assert_eq!((loser.state_index, loser.world_x), (STATE_FALLING, 117));
    assert!(loser.down && !loser.round_over);
    assert!(winner.round_over && !winner.down);
    assert_eq!(st.finished, 2, "the fall, then the winner's sequence");
}
