//! Pure HUD text formatting -- kept separate from `main.rs`'s drawing calls
//! so it is testable without a macroquad context.

use disc_core::career::opponent_name;
use disc_core::career::{Game, GameType, Screen, Step, TOURNAMENT_MATCHES, TRAINING_STAGES};
use disc_core::{MatchRecord, Outcome, PlayerId};

/// The most energy any strength gives (`$11542`), the full width of a bar.
const FULL_ENERGY: i16 = 15;

/// The mode-select menu's title line.
#[must_use]
pub fn menu_title() -> &'static str {
    "DISC"
}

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

/// One line per selectable mode, with a marker on the current selection.
#[must_use]
pub fn menu_option_line(kind: GameType, selected: GameType) -> String {
    let marker = if kind == selected { ">" } else { " " };
    format!("{marker} {}", label(kind))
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
        _ if kind == GameType::Training => name.to_string(),
        _ => format!("{name}   vs {}", other_name(opponent)),
    }
}

/// The score word `player+$72`, two decimal digits.
fn points(score: u16) -> u16 {
    let [tens, ones] = score.to_be_bytes();
    u16::from(tens) * 10 + u16::from(ones)
}

/// The clock and the two scores.
#[must_use]
pub fn score_line(record: &MatchRecord) -> String {
    let [m_tens, m, s_tens, s] = record.clock;
    let minutes = m_tens * 10 + m;
    let [p1, p2] = record.score.map(points);
    let time_up = if record.time_up { "   TIME UP" } else { "" };
    format!("{minutes}:{s_tens}{s}   P1 {p1} - {p2} P2{time_up}")
}

/// A player's energy, as a number and a bar.
#[must_use]
pub fn energy_line(index: usize, energy: i16) -> String {
    format!(
        "P{} {energy:>2} {}",
        index + 1,
        energy_bar(energy, FULL_ENERGY, FULL_ENERGY as usize)
    )
}

/// A fixed-width text energy bar, `filled` characters of `width`, clamped so
/// negative or over-max energy never over/underflows the bar.
#[must_use]
pub fn energy_bar(energy: i16, max: i16, width: usize) -> String {
    if max <= 0 {
        return "?".repeat(width);
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let filled = ((i64::from(energy).max(0) * width as i64) / i64::from(max)).clamp(0, width as i64)
        as usize;
    format!("[{}{}]", "#".repeat(filled), "-".repeat(width - filled))
}

/// What is shown once a match's result is applied.
#[must_use]
pub fn banner(record: &MatchRecord, step: &Step) -> String {
    let [p1, p2] = record.score.map(points);
    let who = match record.result {
        Some(Outcome::Winner(PlayerId::One)) => "PLAYER 1 WINS".to_string(),
        Some(Outcome::Winner(PlayerId::Two)) => format!("{} WINS", other_name(record.opponent)),
        Some(Outcome::Abandoned) | None => "ABANDONED".to_string(),
    };
    let then = match (step.screen, step.next) {
        (Some(Screen::Victory), _) => "   CHAMPION!   space: menu",
        (_, Some(_)) => "",
        (_, None) => "   GAME OVER   space: menu",
    };
    format!("{who}  {p1}-{p2}{then}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_marks_the_selected_mode() {
        assert_eq!(
            menu_option_line(GameType::Training, GameType::Training),
            "> TRAINING"
        );
        assert_eq!(
            menu_option_line(GameType::Challenge, GameType::Training),
            "  CHALLENGE"
        );
    }

    #[test]
    fn the_score_line_reads_the_record() {
        let record = MatchRecord {
            clock: [0, 4, 5, 8],
            score: [0x0102, 0x0006],
            ..MatchRecord::default()
        };
        assert_eq!(score_line(&record), "4:58   P1 12 - 6 P2");
    }

    #[test]
    fn the_banner_names_the_winner_and_what_follows() {
        let record = MatchRecord {
            opponent: 15,
            result: Some(Outcome::Winner(PlayerId::Two)),
            score: [0, 0x0006],
            ..MatchRecord::default()
        };
        assert_eq!(
            banner(&record, &Step::default()),
            "EAGLE WINS  0-6   GAME OVER   space: menu"
        );
    }

    #[test]
    fn energy_bar_scales_to_width() {
        assert_eq!(energy_bar(5, 5, 10), "[##########]");
        assert_eq!(energy_bar(0, 5, 10), "[----------]");
        assert_eq!(energy_bar(2, 4, 10), "[#####-----]");
    }

    #[test]
    fn energy_bar_clamps_out_of_range_values() {
        // Overkill damage or a stale read must never panic or overflow the bar.
        assert_eq!(energy_bar(-3, 5, 4), "[----]");
        assert_eq!(energy_bar(999, 5, 4), "[####]");
    }

    #[test]
    fn energy_bar_handles_a_zero_max_without_dividing_by_it() {
        assert_eq!(energy_bar(0, 0, 3), "???");
    }
}
