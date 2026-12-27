//! The opponent's throw in play: a match is set up as the original sets it up,
//! player 1 holds nothing, and the simulation alone decides when a disc leaves
//! player 2's hand. No field is fed after [`GameState::new_match`].
//!
//! The release frames against the original are
//! `src/player/replay.rs`; the numbers asserted here are the original's:
//! `$c084` (world Y 81), `$c068`/`$c0fe`/`$b3ee`/`$b4a0` (the X offsets), and
//! the kind and damage the match recordings show opponent 15 serving.

use disc_core::match_setup::{MatchConfig, Mode};
use disc_core::{Event, GameState, Input, PlayerId};

/// ST `$6ab4` at setup in `seeds/match_challenge.seed`'s match; any value does.
const VBL: u32 = 6949;

/// `(state, x offset)` of player 2's four throws.
const THROWS: [(u8, i16); 4] = [(3, -11), (4, 4), (15, -9), (16, 3)];

fn new_match() -> GameState {
    GameState::new_match(MatchConfig::new(Mode::Challenge, 15), VBL)
}

#[test]
fn the_opponent_serves_on_its_own() {
    let mut st = new_match();
    for _ in 0..1000 {
        let before = st.players[1];
        let slots = st.discs;
        let events = st.tick([Input::default(); 2]);
        let Some(slot) = events.iter().find_map(|e| match *e {
            Event::DiscServed { slot } if st.discs[slot].aim == PlayerId::Two => Some(slot),
            _ => None,
        }) else {
            continue;
        };

        assert!(!slots[slot].occupied(), "the disc is a new one");
        let (_, offset) = *THROWS
            .iter()
            .find(|t| t.0 == before.state_index)
            .expect("released from a throw state");
        let disc = st.discs[slot];
        assert_eq!(disc.world_x, st.players[1].world_x + offset);
        assert_eq!(disc.world_y, 81);
        assert_eq!(disc.world_z, st.players[1].world_y - 1);
        assert_eq!((disc.dir_kind, disc.damage), (-3, 3));
        assert_eq!(st.players[1].state_index, 17, "the follow-through");
        assert_eq!(st.players[1].discs_out, before.discs_out + 1);
        return;
    }
    panic!("no serve in 1000 frames");
}

/// `$ad92`, `$c1c4`: with no disc to spare no throw starts.
#[test]
fn an_opponent_with_no_disc_never_starts_a_throw() {
    let mut st = new_match();
    st.players[1].disc_cap = 0;
    for _ in 0..1000 {
        let events = st.tick([Input::default(); 2]);
        assert!(!events.iter().any(|e| matches!(e, Event::DiscServed { .. })));
        let state = st.players[1].state_index;
        assert!(THROWS.iter().all(|t| t.0 != state), "state {state}");
    }
}
