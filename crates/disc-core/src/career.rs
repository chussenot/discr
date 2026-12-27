//! The roster, the players' ratings, the choice of opponent and what follows a
//! match (game-modes, `$116ac`-`$11a3e`).
//!
//! [`Career`] is what the front end holds: start a game, play the
//! [`MatchConfig`] it returns, hand the [`MatchResult`] to [`Career::finish`]
//! and play what that returns, until it returns no next match.
//!
//! What a rating is worth inside a match is
//! [`crate::match_setup::strength_values`] (`$11542`). What is checked against
//! the original: `tests/career.rs`.

use crate::match_setup::{Carried, MatchConfig, Mode, TRAINING_OPPONENT, tables};
use crate::round::Outcome;
use crate::{GameState, MatchRecord, PlayerId};

/// Roster opponents, `$6c60` = 1 (WEIRD) to 15 (EAGLE).
pub const OPPONENTS: u8 = 15;

/// Player characters.
pub const CHARACTERS: usize = tables::CHARACTER_NAMES.len();

/// A champion's rating, `$4010` (`$1195a`). Matches no longer change it.
pub const CHAMPION: u16 = 0x4010;

/// What gains and training stop at, `$3fff`.
pub const RATING_CAP: u16 = 0x3fff;

/// Matches of a tournament.
pub const TOURNAMENT_MATCHES: u16 = 4;

/// What winning a tournament adds (`$118c4`).
pub const TOURNAMENT_BONUS: u16 = 1000;

/// Training stages, against opponents 16, 17 and 18.
pub const TRAINING_STAGES: u16 = 3;

/// The name of roster opponent `number` (1..=15).
#[must_use]
pub fn opponent_name(number: u8) -> Option<&'static str> {
    let i = usize::from(number).checked_sub(1)?;
    tables::ROSTER_NAMES.get(i).copied()
}

/// The rating of roster opponent `number` (1..=15). Nothing writes it.
#[must_use]
pub fn opponent_rating(number: u8) -> Option<u16> {
    let i = usize::from(number).checked_sub(1)?;
    tables::ROSTER_STRENGTH.get(i).copied()
}

/// The name of player character `index` (0..8).
#[must_use]
pub fn character_name(index: usize) -> Option<&'static str> {
    tables::CHARACTER_NAMES.get(index).copied()
}

/// A random opponent, 1..=15, that is not in `drawn`; it is marked there.
/// `drawn[n - 1]` is the byte `$6c86 + n - 1`.
///
/// `rng` is `$6c5d`, advanced by `stride` (`$6ab5`, the frame counter's low
/// byte) until its low four bits name a free number. This is `$11744`, the
/// tournament's draw; with nothing drawn it is `$11716`, the draw of a
/// two-player series.
///
/// The original rereads `$6ab5` on every turn of its loop while the VBL
/// interrupt keeps counting, so a stride that reaches no free number only holds
/// it until a later frame. The sequence for one stride repeats within 256
/// steps and this returns `None` then: the caller retries with the next value.
pub fn draw_opponent(rng: &mut u8, stride: u8, drawn: &mut [bool; 16]) -> Option<u8> {
    for _ in 0..256 {
        *rng = rng.wrapping_add(stride);
        let n = usize::from(*rng & 15);
        if n < usize::from(OPPONENTS) && !drawn[n] {
            drawn[n] = true;
            return Some(*rng % 16 + 1);
        }
    }
    None
}

/// A rating after a match against an opponent rated `opponent`, `$117dc` and
/// `$1184a`. `on_time` is `$6c82`; `loss_costs` is true only in challenge (the
/// other game types leave before their penalty, `$11846` and `$118e0`).
#[must_use]
pub fn rating_after(rating: u16, opponent: u16, won: bool, on_time: bool, loss_costs: bool) -> u16 {
    // The comparisons are signed words; no rating or table value is negative.
    if rating == CHAMPION {
        rating
    } else if won && opponent > rating {
        let gain = opponent >> if on_time { 3 } else { 2 };
        rating.saturating_add(gain).min(RATING_CAP)
    } else if !won && loss_costs && rating > opponent {
        rating - (rating >> if on_time { 2 } else { 3 })
    } else {
        rating
    }
}

/// The game type, `$6ca0` and `$6c96`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum GameType {
    /// `$6ca0` = 1: three stages.
    Training,
    /// `$6ca0` = 2: one match against a chosen opponent.
    Challenge,
    /// `$6ca0` = 3: a knockout of four matches.
    Tournament,
    /// `$6ca0` = 4: all fifteen opponents in order.
    Championship,
    /// `$6c96` set: matches until one side leads by two wins.
    TwoPlayers,
}

/// A game type in progress.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Game {
    /// Which game.
    pub kind: GameType,
    /// The character (0..8) in each seat, `$6d18` and `$6d96`. One player
    /// games use the first only. A series exchanges them after every match.
    pub seats: [u8; 2],
    /// ST `$6c60`.
    pub opponent: u8,
    /// ST `$6c9e`, the training stage from 0.
    pub stage: u16,
    /// ST `$6c84`, the tournament match from 1.
    pub match_number: u16,
    /// ST `$6c86`, the opponents a tournament has drawn.
    pub drawn: [bool; 16],
    /// ST `$6c98` and `$6c9a`: series wins of the player who started in the
    /// first seat, and of the other.
    pub wins: [u16; 2],
    /// ST `$6c97`: the seats are exchanged.
    pub swapped: bool,
}

/// What a finished match reports.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MatchResult {
    /// ST `$6cad`: the player in the first seat won.
    pub won: bool,
    /// ST `$6c82`.
    pub time_up: bool,
    /// ST `$6d14`: the first seat's points of this match, in binary.
    pub points: u16,
    /// The match was left with escape (`$6c5a`, `$97d0`).
    pub abandoned: bool,
}

impl MatchResult {
    /// The result of the match `record` belongs to, once it has one.
    #[must_use]
    pub fn from_record(record: &MatchRecord) -> Option<Self> {
        let outcome = record.result?;
        let [tens, ones] = record.score[0].to_be_bytes();
        Some(MatchResult {
            won: outcome == Outcome::Winner(PlayerId::One),
            time_up: record.time_up,
            points: u16::from(tens) * 10 + u16::from(ones),
            abandoned: outcome == Outcome::Abandoned,
        })
    }
}

/// The screen the original shows when a game type ends. Training and an
/// abandoned one player game show none.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Screen {
    /// ST `$942c`.
    AfterGame,
    /// ST `$95ac`: the championship is won.
    Victory,
}

/// What [`Career::finish`] decided.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Step {
    /// The next match, or `None`: back to the menus.
    pub next: Option<MatchConfig>,
    /// The screen to show before going on.
    pub screen: Option<Screen>,
    /// ST `$6cad` as that screen reads it. At the end of a series: the player
    /// who started in the first seat has more wins (`$11a24`).
    pub won: bool,
}

/// The ratings, what one match leaves to the next, and the game in progress.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Career {
    /// The rating word of each character's record (`$79be`, `+8`).
    pub ratings: [u16; CHARACTERS],
    /// `None` in the menus.
    pub game: Option<Game>,
    /// What the last match left in memory for the next, menus or not.
    #[cfg_attr(feature = "serde", serde(default))]
    pub carried: Carried,
}

impl Career {
    /// Set a character's rating to 0: the menu's RESET (`$90c6`).
    pub fn reset_rating(&mut self, character: u8) {
        if let Some(rating) = self.ratings.get_mut(usize::from(character)) {
            *rating = 0;
        }
    }

    /// Set up the match to be played now, as the program's memory stands.
    /// `vbl` is [`GameState::new_match`]'s. `None` in the menus.
    #[must_use]
    pub fn set_up(&self, vbl: u32) -> Option<GameState> {
        Some(GameState::new_match_after(
            self.config()?,
            vbl,
            &self.carried,
        ))
    }

    /// Keep what the finished match `state` leaves for the next.
    pub fn keep(&mut self, state: &GameState) {
        self.carried = state.carried();
    }

    /// Three stages of training. `None` if there is no such character.
    pub fn start_training(&mut self, character: u8) -> Option<MatchConfig> {
        self.start(GameType::Training, [character, 0], TRAINING_OPPONENT)
    }

    /// One match against `opponent`. `None` unless that is 1..=15 and the
    /// character exists.
    pub fn start_challenge(&mut self, character: u8, opponent: u8) -> Option<MatchConfig> {
        opponent_rating(opponent)?;
        self.start(GameType::Challenge, [character, 0], opponent)
    }

    /// The championship, from opponent 1 (`$1170e`).
    pub fn start_championship(&mut self, character: u8) -> Option<MatchConfig> {
        self.start(GameType::Championship, [character, 0], 1)
    }

    /// A tournament: its first opponent is drawn (`$116f8`). `rng` and
    /// `stride` are [`draw_opponent`]'s.
    pub fn start_tournament(
        &mut self,
        character: u8,
        rng: &mut u8,
        stride: u8,
    ) -> Option<MatchConfig> {
        let mut drawn = [false; 16];
        let opponent = draw_opponent(rng, stride, &mut drawn)?;
        let config = self.start(GameType::Tournament, [character, 0], opponent)?;
        if let Some(game) = &mut self.game {
            game.drawn = drawn;
        }
        Some(config)
    }

    /// A series between two different characters, against the arena and clock
    /// of one drawn opponent (`$11716`).
    pub fn start_two_players(
        &mut self,
        first: u8,
        second: u8,
        rng: &mut u8,
        stride: u8,
    ) -> Option<MatchConfig> {
        if first == second || usize::from(second) >= CHARACTERS {
            return None;
        }
        let opponent = draw_opponent(rng, stride, &mut [false; 16])?;
        self.start(GameType::TwoPlayers, [first, second], opponent)
    }

    fn start(&mut self, kind: GameType, seats: [u8; 2], opponent: u8) -> Option<MatchConfig> {
        if usize::from(seats[0]) >= CHARACTERS {
            return None;
        }
        self.game = Some(Game {
            kind,
            seats,
            opponent,
            stage: 0,
            match_number: 1,
            drawn: [false; 16],
            wins: [0, 0],
            swapped: false,
        });
        self.config()
    }

    /// The set-up of the match to be played now.
    #[must_use]
    pub fn config(&self) -> Option<MatchConfig> {
        let game = self.game.as_ref()?;
        let rating = |seat: usize| self.ratings[usize::from(game.seats[seat])];
        let (mode, other) = match game.kind {
            GameType::Training => (Mode::Training, 0),
            GameType::TwoPlayers => (Mode::TwoPlayers, rating(1)),
            _ => (Mode::Challenge, opponent_rating(game.opponent).unwrap_or(0)),
        };
        Some(MatchConfig {
            mode,
            opponent: game.opponent,
            strength: [rating(0), other],
        })
    }

    /// Apply a finished match, `$11782`. `rng` is `$6c5d` as the match left it
    /// and `stride` the frame counter's low byte; a tournament draws from them.
    ///
    /// With no game in progress there is nothing to do.
    pub fn finish(&mut self, result: MatchResult, rng: &mut u8, stride: u8) -> Step {
        let opponent = self.game.and_then(|g| opponent_rating(g.opponent));
        self.finish_against(result, opponent.unwrap_or(0), rng, stride)
    }

    /// [`Self::finish`] with the opponent's rating given: the word at `+8` of
    /// the record `$6d96` points at, which the roster fixes in a normal game.
    pub fn finish_against(
        &mut self,
        result: MatchResult,
        opponent: u16,
        rng: &mut u8,
        stride: u8,
    ) -> Step {
        let Some(mut game) = self.game else {
            return Step::default();
        };
        let mut step = Step {
            won: result.won,
            ..Step::default()
        };
        let goes_on = if game.kind == GameType::TwoPlayers {
            series_goes_on(&mut game, result, &mut step)
        } else if result.abandoned {
            // $97da cleared the mode byte: $11972, nothing is applied.
            false
        } else {
            let rating = &mut self.ratings[usize::from(game.seats[0])];
            one_player_goes_on(
                &mut game,
                rating,
                result,
                opponent,
                (rng, stride),
                &mut step,
            )
        };
        self.game = goes_on.then_some(game);
        step.next = self.config();
        step
    }
}

/// `$11792`-`$1196c`.
fn one_player_goes_on(
    game: &mut Game,
    rating: &mut u16,
    result: MatchResult,
    opponent: u16,
    (rng, stride): (&mut u8, u8),
    step: &mut Step,
) -> bool {
    match game.kind {
        GameType::Training => {
            game.stage += 1;
            game.opponent += 1;
            // **ST bug**: this takes a champion's rating down to the cap.
            *rating = rating.saturating_add(result.points).min(RATING_CAP);
            return game.stage != TRAINING_STAGES;
        }
        GameType::Challenge => {
            *rating = rating_after(*rating, opponent, result.won, result.time_up, true);
        }
        GameType::Tournament if result.won => {
            *rating = rating_after(*rating, opponent, true, result.time_up, false);
            // Drawn after the final too.
            let next = draw_opponent(rng, stride, &mut game.drawn);
            game.match_number += 1;
            if game.match_number != TOURNAMENT_MATCHES + 1 {
                // A draw that cannot end hangs the original; give up.
                game.opponent = next.unwrap_or(0);
                return next.is_some();
            }
            if *rating <= RATING_CAP {
                *rating = (*rating + TOURNAMENT_BONUS).min(RATING_CAP);
            }
        }
        GameType::Championship if result.won => {
            *rating = rating_after(*rating, opponent, true, result.time_up, false);
            game.opponent += 1;
            if game.opponent <= OPPONENTS {
                return true;
            }
            *rating = CHAMPION;
            step.screen = Some(Screen::Victory);
            return false;
        }
        // A knockout or championship match lost; a series is not handled here.
        GameType::Tournament | GameType::Championship | GameType::TwoPlayers => {}
    }
    step.screen = Some(Screen::AfterGame);
    false
}

/// `$11976`-`$11a3e`. Escape ends the series; so does a two win lead.
fn series_goes_on(game: &mut Game, result: MatchResult, step: &mut Step) -> bool {
    if !result.abandoned {
        // The first seat's winner is the second player once exchanged.
        let winner = usize::from(result.won == game.swapped);
        game.seats.swap(0, 1);
        game.swapped = !game.swapped;
        game.wins[winner] += 1;
        if game.wins[winner] < game.wins[1 - winner] + 2 {
            return true;
        }
    }
    if game.swapped {
        game.seats.swap(0, 1);
        game.swapped = false;
    }
    step.won = game.wins[0] > game.wins[1];
    step.screen = Some(Screen::AfterGame);
    false
}
