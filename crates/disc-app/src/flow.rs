//! What surrounds a match: the game type in progress
//! ([`disc_core::career::Career`]), the two values that run on from one match
//! to the next, and what the front end shows between matches.
//!
//! No game rule is decided here. The one thing this module chooses is which
//! values `$11782` and `$116ac` get for the random draw (see [`Session`]).

use disc_core::career::{Career, GameType, MatchResult, Step, TOURNAMENT_MATCHES};
use disc_core::{GameState, MatchConfig};

/// Video frames from the match loop's exit (`$97ea`) to `$11782`: the screen
/// wipe and one more VBL (`$97ee`-`$980e`). Measured on the idle match:
/// `$6ab4` is `$1fa9` at `$97ea` and `$1fbd` at `$11782`, `$6c5d` unchanged.
pub const WIPE_VBLS: u8 = 20;

/// How long a result is shown before the next match starts by itself. The
/// original goes straight on; the pause is the front end's.
pub const BANNER_VBLS: u16 = 100;

/// The character a lone player has until there is a selection screen
/// (`game-modes-and-progression` group 4).
pub const CHARACTER: u8 = 0;

/// The challenge opponent until there is a ranked list to pick from: EAGLE,
/// whose AI table the committed traces were recorded against.
pub const CHALLENGE_OPPONENT: u8 = 15;

/// What the front end keeps from one match to the next, menus included: the
/// ratings, the frame counter `$6ab4` and the random byte `$6c5d`.
///
/// The counter runs at 50 Hz through menus and matches alike, so how long the
/// player takes seeds each match, as on the ST. A draw from the menus takes the
/// byte the last match left (0 before the first).
#[derive(Clone, Copy, Debug, Default)]
pub struct Session {
    /// Ratings and the game in progress.
    pub career: Career,
    /// `$6ab4`.
    pub vbl: u32,
    /// `$6c5d`.
    pub rng: u8,
}

impl Session {
    /// Begin a game of `kind` and return its first match. `None` for a two
    /// player series, which needs a second joystick the front end has not.
    pub fn start(&mut self, kind: GameType) -> Option<MatchConfig> {
        match kind {
            GameType::Training => self.career.start_training(CHARACTER),
            GameType::Challenge => self.career.start_challenge(CHARACTER, CHALLENGE_OPPONENT),
            GameType::Championship => self.career.start_championship(CHARACTER),
            GameType::Tournament => {
                let (career, rng) = (&mut self.career, &mut self.rng);
                draw_until_free(self.vbl as u8, |stride| {
                    career.start_tournament(CHARACTER, rng, stride)
                })
            }
            GameType::TwoPlayers => None,
        }
    }

    /// Apply the match `state` has finished, `$11782`: the generator as the
    /// match left it and the frame counter's low byte. Call it [`WIPE_VBLS`]
    /// ticks after the result appears.
    ///
    /// `None` while the match has no result.
    pub fn finish(&mut self, state: &GameState) -> Option<Step> {
        let result = MatchResult::from_record(&state.match_record)?;
        let before = self.career;
        // Only a tournament match that is won and not the final needs its
        // draw to succeed.
        let must_draw = before
            .game
            .is_some_and(|g| g.kind == GameType::Tournament && g.match_number < TOURNAMENT_MATCHES)
            && result.won
            && !result.abandoned;
        draw_until_free(state.frame as u8, |stride| {
            let mut career = before;
            let mut rng = state.rng;
            let step = career.finish(result, &mut rng, stride);
            (!must_draw || step.next.is_some()).then(|| {
                self.career = career;
                self.rng = rng;
                step
            })
        })
    }
}

/// Retry a draw with the next frame counter value until it succeeds.
///
/// `$11744` rereads `$6ab5` on every turn of its loop while the VBL interrupt
/// keeps counting, so a stride that cannot reach a free number (0, 16, ..) only
/// holds the original up until a later frame.
fn draw_until_free<T>(first: u8, mut draw: impl FnMut(u8) -> Option<T>) -> Option<T> {
    (0..=u8::MAX).find_map(|later| draw(first.wrapping_add(later)))
}
