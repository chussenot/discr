//! The front end's own text (the game's title and the result; the match's
//! status display is [`crate::status`]). Pure formatting, kept
//! apart from `main.rs`'s drawing calls
//! so it is testable without a macroquad context.

use disc_core::career::{Game, GameType, Screen, Step, TOURNAMENT_MATCHES, TRAINING_STAGES};
use disc_core::career::{character_name, opponent_name};
use disc_core::{MatchRecord, Outcome, PlayerId};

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

/// The score word `player+$72`, two decimal digits.
fn points(score: u16) -> u16 {
    let [tens, ones] = score.to_be_bytes();
    u16::from(tens) * 10 + u16::from(ones)
}

/// The character (0..8) a two player match's text names, `$6d18` and `$6d96`
/// as they were when it began.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Series {
    /// On the first side and the second.
    pub sides: [u8; 2],
    /// Who started on each: joystick port 1's and port 0's.
    pub starters: [u8; 2],
}

fn character_label(character: u8) -> &'static str {
    character_name(usize::from(character)).unwrap_or("?")
}

/// A series' result, by name: the sides are exchanged after every match, so a
/// side's number says nothing about who played. At the end the original's
/// screen (`$942c`) shows the character who started first if they have more
/// wins, else the other one (`$11a24`): a series abandoned level goes to the
/// second player (**ST bug**).
fn series_banner(record: &MatchRecord, step: &Step, series: &Series) -> String {
    let [first, second] = series.sides.map(character_label);
    let [p1, p2] = record.score.map(points);
    let who = match record.result {
        Some(Outcome::Winner(PlayerId::One)) => format!("{first} WINS  "),
        Some(Outcome::Winner(PlayerId::Two)) => format!("{second} WINS  "),
        Some(Outcome::Abandoned) | None => "ABANDONED  ".to_string(),
    };
    let score = format!("{first} {p1}-{p2} {second}");
    if step.screen.is_none() {
        return format!("{who}{score}");
    }
    let winner = character_label(series.starters[usize::from(!step.won)]);
    format!("{who}{score}   {winner} WINS THE SERIES   space: menu")
}

/// What is shown once a match's result is applied. `series` names the players
/// of a two player match.
#[must_use]
pub fn banner(record: &MatchRecord, step: &Step, series: Option<&Series>) -> String {
    if let Some(series) = series {
        return series_banner(record, step, series);
    }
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
    use disc_core::career::{Career, MatchResult};

    /// A series' winners are characters, never the opponent drawn for the
    /// arena, and the winner of the series is not the winner of a side.
    #[test]
    fn a_series_result_names_characters() {
        let record = MatchRecord {
            opponent: 15,
            result: Some(Outcome::Winner(PlayerId::Two)),
            score: [0x0100, 0x0005],
            ..MatchRecord::default()
        };
        // Exchanged: MACDO, who started first, is on the second side.
        let series = Series {
            sides: [2, 0],
            starters: [0, 2],
        };
        let next = Step {
            next: Some(disc_core::MatchConfig::new(disc_core::Mode::TwoPlayers, 15)),
            ..Step::default()
        };
        assert_eq!(
            banner(&record, &next, Some(&series)),
            "MACDO WINS  ZAPPY 10-5 MACDO"
        );
        for (won, name) in [(true, "MACDO"), (false, "ZAPPY")] {
            let end = Step {
                screen: Some(Screen::AfterGame),
                won,
                ..Step::default()
            };
            assert_eq!(
                banner(&record, &end, Some(&series)),
                format!("MACDO WINS  ZAPPY 10-5 MACDO   {name} WINS THE SERIES   space: menu")
            );
        }
    }

    /// `screens_two_players`: whom the original's screen shows after each
    /// series, a level one abandoned included (**ST bug**: the second player).
    /// A screen is one player's if it is the picture of a series that player
    /// won outright, 2-0.
    #[test]
    fn the_series_winner_shown_is_the_originals() {
        const TWO: &str = include_str!("../../../tests/fixtures/screens_two_players.ndjson");
        let screen = |tag: &str| {
            TWO.lines()
                .map(|l| serde_json::from_str::<serde_json::Value>(l).expect("json"))
                .find(|r| r["tag"] == tag)
                .unwrap_or_else(|| panic!("no record {tag}"))["screen"]
                .clone()
        };
        let (macdo, yeye) = (screen("two_result"), screen("two_second_result"));
        assert_ne!(macdo, yeye);
        // The winners (0 MACDO, 1 YEYE) of each recorded series, abandoned
        // where neither leads by two.
        for (tag, order) in [
            ("two_result", &[0, 0][..]),
            ("two_split_result", &[0, 1, 0, 0]),
            ("two_abandon_result", &[0]),
            ("two_second_result", &[1, 1]),
            ("two_nil_result", &[]),
            ("two_level_result", &[0, 1]),
        ] {
            let mut career = Career::default();
            let mut rng = 0;
            career
                .start_two_players(0, 1, &mut rng, 1)
                .expect("a series");
            let finish = |career: &mut Career, winner: Option<usize>| {
                let game = career.game.expect("the series goes on");
                let result = MatchResult {
                    won: winner.is_some_and(|w| game.seats[0] == w as u8),
                    abandoned: winner.is_none(),
                    ..MatchResult::default()
                };
                career.finish(result, &mut 0, 1)
            };
            let mut step = Step::default();
            for &winner in order {
                step = finish(&mut career, Some(winner));
            }
            if step.screen.is_none() {
                step = finish(&mut career, None);
            }
            let series = Series {
                sides: [0, 1],
                starters: [0, 1],
            };
            let text = banner(&MatchRecord::default(), &step, Some(&series));
            let shown = screen(tag);
            let name = if shown == macdo { "MACDO" } else { "YEYE" };
            assert!(shown == macdo || shown == yeye, "{tag}");
            assert!(
                text.contains(&format!("{name} WINS THE SERIES")),
                "{tag}: {text}"
            );
        }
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
            banner(&record, &Step::default(), None),
            "EAGLE WINS  0-6   GAME OVER   space: menu"
        );
    }
}
