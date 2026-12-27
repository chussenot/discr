//! The front end's own text outside the 320x200 picture: which game this is
//! (every screen of the game, the results included, is the original's, in
//! [`crate::front`] and [`crate::status`]).

use disc_core::career::{Game, GameType, TOURNAMENT_MATCHES, TRAINING_STAGES, opponent_name};

/// The original's name for a game type.
#[must_use]
pub const fn label(kind: GameType) -> &'static str {
    match kind {
        GameType::Training => "TRAINING",
        GameType::Challenge => "CHALLENGE",
        GameType::Tournament => "TOURNAMENT",
        GameType::Championship => "CHAMPIONSHIP",
        GameType::TwoPlayers => "TWO PLAYERS",
    }
}

/// Who the other side is: a roster name, none in training.
fn other_name(opponent: u8) -> &'static str {
    opponent_name(opponent).unwrap_or("P2")
}

/// The game, how far it is, and the opponent. `game` is `None` once the game
/// is over.
#[must_use]
pub fn title_line(game: Option<&Game>, kind: GameType, opponent: u8) -> String {
    let name = label(kind);
    match game {
        Some(g) if kind == GameType::Training => {
            format!("{name}   stage {}/{TRAINING_STAGES}", g.stage + 1)
        }
        Some(g) if kind == GameType::Tournament => format!(
            "{name} {}/{TOURNAMENT_MATCHES}   vs {}",
            g.match_number,
            other_name(opponent)
        ),
        _ if matches!(kind, GameType::Training | GameType::TwoPlayers) => name.to_string(),
        _ => format!("{name}   vs {}", other_name(opponent)),
    }
}
