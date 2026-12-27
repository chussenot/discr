//! Pure HUD text formatting -- kept separate from `main.rs`'s drawing calls
//! so it is testable without a macroquad context.

use disc_core::career::{CHARACTERS, Career, character_name, opponent_name};
use disc_core::career::{Game, GameType, Screen, Step, TOURNAMENT_MATCHES, TRAINING_STAGES};
use disc_core::{MatchRecord, Mode, Outcome, PlayerId};

use crate::menu::{GAME_TYPES, Menu, Page, Ranked, ranking};

/// The most energy any strength gives (`$11542`), the full width of a bar.
const FULL_ENERGY: i16 = 15;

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

/// One face or button of a menu.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    pub name: &'static str,
    /// A character's or opponent's rating, a stand-in for the original's
    /// faces and rank titles.
    pub rating: Option<u16>,
    pub selected: bool,
    /// Whether it can be chosen on this page.
    pub available: bool,
}

/// The text of a menu page, laid out as the original's: faces above, then
/// either a prompt or a row of buttons.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct MenuText {
    pub faces: Vec<Entry>,
    /// Faces in one row.
    pub columns: usize,
    pub prompt: Option<&'static str>,
    pub buttons: Vec<Entry>,
}

fn button(name: &'static str, i: usize, cursor: usize, available: bool) -> Entry {
    Entry {
        name,
        rating: None,
        selected: i == cursor,
        available,
    }
}

fn character(i: u8, career: &Career) -> Entry {
    Entry {
        name: character_name(usize::from(i)).unwrap_or("?"),
        rating: Some(Ranked::Player(i).rating(career)),
        selected: false,
        available: true,
    }
}

/// The ranked list, the player's own entry unavailable.
fn ranked(player: u8, career: &Career, cursor: Option<usize>) -> Vec<Entry> {
    ranking(player, Ranked::Player(player).rating(career))
        .into_iter()
        .enumerate()
        .map(|(i, e)| Entry {
            name: e.name(),
            rating: Some(e.rating(career)),
            selected: cursor == Some(i),
            available: !matches!(e, Ranked::Player(_)),
        })
        .collect()
}

/// What `menu` shows. The prompts and button labels are the original's.
#[must_use]
pub fn menu_text(menu: &Menu, career: &Career) -> MenuText {
    let cursor = menu.cursor();
    match menu.page() {
        Page::PlayerCount => MenuText {
            buttons: vec![
                button("ONE PLAYER", 0, cursor, true),
                button("TWO PLAYERS", 1, cursor, menu.two_available()),
            ],
            ..MenuText::default()
        },
        Page::Character { seat } => MenuText {
            faces: (0..CHARACTERS as u8)
                .map(|i| Entry {
                    selected: usize::from(i) == cursor,
                    available: seat == 0 || i != menu.character(0),
                    ..character(i, career)
                })
                .collect(),
            columns: 4,
            prompt: Some(if seat == 0 {
                "SELECT YOUR PLAYER"
            } else {
                "SELECT THE SECOND PLAYER"
            }),
            ..MenuText::default()
        },
        Page::KeepRating { seat } => MenuText {
            faces: vec![character(menu.character(seat), career)],
            columns: 1,
            buttons: vec![
                button("CONTINUE", 0, cursor, true),
                button("RESET", 1, cursor, true),
            ],
            ..MenuText::default()
        },
        Page::GameType => MenuText {
            faces: ranked(menu.character(0), career, None),
            columns: 8,
            buttons: GAME_TYPES
                .into_iter()
                .enumerate()
                .map(|(i, kind)| button(label(kind), i, cursor, true))
                .collect(),
            ..MenuText::default()
        },
        Page::Opponent => MenuText {
            faces: ranked(menu.character(0), career, Some(cursor)),
            columns: 8,
            prompt: Some("SELECT YOUR OPPONENT"),
            ..MenuText::default()
        },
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
        // The drawn opponent of a series gives its arena, not a fighter.
        Some(Outcome::Winner(PlayerId::Two)) if record.mode == Mode::TwoPlayers => {
            "PLAYER 2 WINS".to_string()
        }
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

    fn chosen(entries: &[Entry]) -> Vec<&str> {
        entries
            .iter()
            .filter(|e| e.selected)
            .map(|e| e.name)
            .collect()
    }

    #[test]
    fn the_two_player_entry_shows_as_unavailable() {
        let career = Career::default();
        let text = menu_text(&Menu::new(false), &career);
        assert_eq!(chosen(&text.buttons), ["ONE PLAYER"]);
        assert!(!text.buttons[1].available);
        assert!(menu_text(&Menu::new(true), &career).buttons[1].available);
    }

    /// A series' second winner is a player, not the opponent drawn for the
    /// arena.
    #[test]
    fn a_two_player_winner_is_not_named_after_the_arena() {
        let record = MatchRecord {
            mode: Mode::TwoPlayers,
            opponent: 15,
            result: Some(Outcome::Winner(PlayerId::Two)),
            ..MatchRecord::default()
        };
        let step = Step {
            next: Some(disc_core::MatchConfig::new(Mode::TwoPlayers, 15)),
            ..Step::default()
        };
        assert_eq!(banner(&record, &step), "PLAYER 2 WINS  0-0");
    }

    #[test]
    fn the_opponent_page_lists_the_player_as_unavailable() {
        use crate::menu::Button::{Fire, Right};
        let career = &mut Career::default();
        let mut menu = Menu::new(false);
        for b in [Fire, Fire] {
            menu.press(b, career);
        }
        let types = menu_text(&menu, career);
        assert_eq!(chosen(&types.buttons), ["TRAINING"]);
        assert!(chosen(&types.faces).is_empty());
        menu.press(Right, career);
        menu.press(Fire, career);
        let text = menu_text(&menu, career);
        assert_eq!(chosen(&text.faces), ["EAGLE"]);
        let unavailable: Vec<_> = text.faces.iter().filter(|e| !e.available).collect();
        assert_eq!(unavailable.len(), 1);
        assert_eq!(unavailable[0].name, "MACDO");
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
