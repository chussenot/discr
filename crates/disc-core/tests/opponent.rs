//! The simulation plays the computer's side itself: OpenSpec change
//! `main-loop-pacing`, simulation-tick / "Seeded randomness" and opponent-ai /
//! "The opponent decides inside each game pass". What the AI decides is checked
//! against the original by `ai_calls.rs`; this checks who calls it and with
//! what.

use disc_core::ai::Surroundings;
use disc_core::{DirBits, GameState, Input, Opponent, Player, Tile};

/// A court the opponent can act on, started at frame counter `vbl`.
fn start(vbl: u32) -> GameState {
    let mut st = GameState {
        frame: vbl,
        opponent: Some(Opponent::new(15)),
        ..GameState::default()
    };
    st.seed_rng();
    for p in &mut st.players {
        p.world_x = 80;
        p.energy = 5;
        p.disc_cap = 4;
    }
    st.players[1].world_y = 0x40;
    st.players[1].grid_cell = 10;
    st.players[1].throw_dir_kind = -3;
    let floor = Tile {
        tile_type: 1,
        hp: 4,
    };
    st.tiles = [floor; disc_core::TILE_CELLS];
    st.tiles_far = [floor; disc_core::TILE_CELLS];
    st
}

fn run(mut st: GameState, frames: usize) -> Vec<GameState> {
    (0..frames)
        .map(|_| {
            st.tick([Input::default(); 2]);
            st.clone()
        })
        .collect()
}

#[test]
fn the_same_start_gives_the_same_match() {
    let a = run(start(0x1c45), 400);
    assert_eq!(a, run(start(0x1c45), 400));
    let other = run(start(0x1c46), 400);
    assert!(
        a.iter().zip(&other).any(|(a, b)| a.rng != b.rng),
        "another start value draws another sequence"
    );
    assert!(
        a.iter().any(|s| s.opponent.unwrap().stick != 0),
        "the opponent acted"
    );
}

/// `$968a` takes the low byte only.
#[test]
fn the_generator_starts_from_the_low_byte_of_the_frame_counter() {
    let mut st = GameState {
        frame: 0x1234,
        ..GameState::default()
    };
    st.seed_rng();
    assert_eq!(st.rng, 0x34);
}

#[test]
fn the_computer_takes_no_player_2_input_from_outside() {
    let pushed = Input {
        dir: DirBits::LEFT,
        fire_edge: true,
        fire_held: true,
    };
    let (mut a, mut b) = (start(7), start(7));
    for _ in 0..200 {
        a.tick([Input::default(); 2]);
        b.tick([Input::default(), pushed]);
        assert_eq!(a, b);
    }
}

#[test]
fn a_human_opponent_costs_no_random_draw() {
    let mut st = start(7);
    st.opponent = None;
    for state in run(st, 100) {
        assert_eq!(state.rng, 7);
    }
}

/// Standing on a destroyed cell the escape rule fires whatever is drawn, so the
/// byte of a pass is known from a call of the same routine on the same state.
#[test]
fn each_pass_of_a_frame_decides_with_that_frame_s_stride() {
    let mut st = start(100);
    st.players[1].grid_cell = 9;
    st.tiles_far[1].hp = 0;

    // Two passes in one frame: the escape is latched by the first decision and
    // carried out by the second, both with the stride of frame 101.
    let mut ai = st.opponent.unwrap().ai;
    let mut env = Surroundings {
        rng: st.rng,
        stride: 101,
        ..Surroundings::default()
    };
    let mut probe = st.clone();
    probe.frame = 101;
    let first = ai.p2_policy(&probe, &mut env);
    assert_ne!(first, 0, "the escape fires");

    let mut one = st.clone();
    one.tick([Input::default(); 2]);
    assert_eq!(one.opponent.unwrap().stick, first);
    assert_eq!(one.rng, env.rng);

    let mut two = st.clone();
    two.tick_frame(&[[Input::default(); 2]; 2], 1);
    assert_ne!(
        two.players[1], one.players[1],
        "the second decision drove its own pass"
    );
}

/// `$10ec0`: out of play, the original runs neither `$d2cc` nor `$abb2`.
#[test]
fn an_opponent_out_of_play_neither_decides_nor_moves() {
    let mut st = start(7);
    st.players[1].grid_cell = 9;
    st.tiles_far[1].hp = 0;
    st.opponent.as_mut().unwrap().in_play = false;
    let before = st.players[1];
    for state in run(st, 50) {
        assert_eq!(state.rng, 7);
        // `$c76c` still stores the cell (`+$10`) of a player that is not
        // dispatched; here (80, 64), column 3 of the near row.
        let expected = Player {
            grid_cell: 11,
            ..before
        };
        assert_eq!(state.players[1], expected);
    }
}

/// A saved state resumes as the same match: the generator and the maneuver in
/// progress are part of it.
#[cfg(feature = "serde")]
#[test]
fn a_saved_match_resumes_identically() {
    let mut st = start(0x1c45);
    let mut mid_maneuver = false;
    for _ in 0..400 {
        st.tick([Input::default(); 2]);
        if st.opponent.unwrap().ai.latch.is_some() {
            mid_maneuver = true;
            break;
        }
    }
    assert!(mid_maneuver, "nothing latched to save");
    let json = serde_json::to_string(&st).unwrap();
    let back: GameState = serde_json::from_str(&json).unwrap();
    assert_eq!(back, st);
    assert_eq!(run(back, 200), run(st, 200));
}
