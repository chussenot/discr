//! Every screen outside a match, against the screen memory recorded from the original
//! (`tests/fixtures/screens_*.ndjson`). The menus are worked by the presses
//! the recording scenarios make.

use std::collections::HashMap;

use disc_core::career::{Career, GameType, MatchResult};

use super::show::{CARD_VBLS, Show};
use super::*;
use crate::flow::Session;
use crate::frame::fixtures::screen_sha256;
use crate::menu::{Button, Menu, Page, Setup};

use Button::{Down, Escape, Fire, Left, Right, Up};

fn art() -> Art {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/disch/DSC");
    Art::load(&DiskImage::open(path).expect("the tracked disk image")).expect("the pictures")
}

/// The recorded screens of one fixture, and which were compared.
struct Recorded {
    art: Art,
    screens: HashMap<String, (String, String)>,
    seen: Vec<String>,
}

impl Recorded {
    fn new(fixture: &str) -> Self {
        let screens = fixture
            .lines()
            .map(|l| serde_json::from_str::<serde_json::Value>(l).expect("json"))
            .filter(|r| r["screen"].is_string())
            .map(|r| {
                let text = |key: &str| r[key].as_str().expect("text").to_string();
                (text("tag"), (text("screen"), text("palette")))
            })
            .collect();
        Self {
            art: art(),
            screens,
            seen: Vec::new(),
        }
    }

    #[track_caller]
    fn is(&mut self, tag: &str, view: &View) {
        let (hash, palette) = self
            .screens
            .get(tag)
            .unwrap_or_else(|| panic!("{tag} was not recorded"));
        let frame = self.art.draw(view);
        assert_eq!(&screen_sha256(&frame.pixels), hash, "{tag}: {view:?}");
        let colours: String = frame.palette[0]
            .iter()
            .map(|c| format!("{c:04x}"))
            .collect();
        assert_eq!(&colours, palette, "{tag}");
        self.seen.push(tag.to_string());
    }

    /// Every recorded screen was compared, but those `left` names.
    #[track_caller]
    fn all_but(&self, left: &[&str]) {
        let mut missed: Vec<&str> = self
            .screens
            .keys()
            .map(String::as_str)
            .filter(|t| !self.seen.iter().any(|s| s == t) && !left.contains(t))
            .collect();
        missed.sort_unstable();
        assert!(missed.is_empty(), "not compared: {missed:?}");
    }
}

/// The menus as they are worked.
struct Walk {
    session: Session,
    menu: Menu,
    chosen: Option<Setup>,
}

impl Walk {
    fn new() -> Self {
        Walk {
            session: Session::default(),
            menu: Menu::credits(true),
            chosen: None,
        }
    }

    fn press(&mut self, buttons: &[Button]) -> &mut Self {
        for &button in buttons {
            self.chosen = self.menu.press(button, &mut self.session.career);
        }
        self
    }

    /// The menu again, after the game chosen.
    fn back(&mut self) {
        let setup = self.chosen.take().expect("a game was chosen");
        self.session.career.game = None;
        self.menu = Menu::after(setup, true);
    }

    fn view(&self) -> View {
        menu_view(&self.menu, &self.session.career)
    }

    fn start(&mut self) -> View {
        let setup = self.chosen.expect("a game was chosen");
        let config = self.session.start(setup).expect("a match");
        versus_view(&self.session.career, config.opponent).expect("a versus screen")
    }
}

#[test]
fn the_menus_and_the_character_grid_are_the_original_s() {
    const FIXTURE: &str = include_str!("../../../../tests/fixtures/screens_menus.ndjson");
    let mut r = Recorded::new(FIXTURE);
    let mut w = Walk::new();
    w.press(&[Fire]);
    r.is("main_one", &w.view());
    w.press(&[Left]);
    r.is("main_left_at_end", &w.view());
    w.press(&[Up, Down]);
    r.is("main_after_up_down", &w.view());
    w.press(&[Right]);
    r.is("main_two", &w.view());
    w.press(&[Right]);
    r.is("main_right_at_end", &w.view());
    w.press(&[Left, Fire]);
    r.is("select_first", &w.view());
    w.press(&[Left]);
    r.is("select_left_of_first", &w.view());
    w.press(&[Right, Up]);
    r.is("select_up_from_top_row", &w.view());
    w.press(&[Down]);
    r.is("select_down", &w.view());
    w.press(&[Down]);
    r.is("select_down_from_bottom_row", &w.view());
    w.press(&[Up, Escape]);
    r.is("select_after_escape", &w.view());
    for i in 0..8 {
        for _ in 0..i {
            w.press(&[Right]);
        }
        r.is(&format!("select_face{i}"), &w.view());
        w.press(&[Fire]);
        r.is(&format!("modes_as_face{i}"), &w.view());
        w.press(&[Escape]);
        r.is(
            &format!("credits_from_modes{i}"),
            &View::Credits {
                card: 0,
                step: Some(DISSOLVE_STEPS - 1),
            },
        );
        w.press(&[Fire]);
        r.is(&format!("main_from_modes{i}"), &w.view());
        w.press(&[Fire]);
    }
    w.press(&[Fire]);
    r.is("modes_training", &w.view());
    w.press(&[Left]);
    r.is("modes_left_at_end", &w.view());
    w.press(&[Right]);
    r.is("modes_challenge", &w.view());
    w.press(&[Right]);
    r.is("modes_tournament", &w.view());
    w.press(&[Right]);
    r.is("modes_championship", &w.view());
    w.press(&[Right]);
    r.is("modes_right_at_end", &w.view());
    r.all_but(&[]);
}

#[test]
fn every_opponent_s_grid_and_versus_screen_are_the_original_s() {
    const FIXTURE: &str = include_str!("../../../../tests/fixtures/screens_opponents.ndjson");
    let mut r = Recorded::new(FIXTURE);
    let mut w = Walk::new();
    w.press(&[Fire, Fire, Fire]);
    for i in 0..16 {
        w.press(&[Right, Fire]);
        for _ in 0..i {
            w.press(&[Right]);
        }
        r.is(&format!("opponent{i}"), &w.view());
        w.press(&[Fire]);
        let versus = w.start();
        r.is(&format!("versus{i}"), &versus);
        w.back();
        r.is(&format!("modes_after_escape{i}"), &w.view());
    }
    r.all_but(&[]);
}

/// The grid with the player ranked above some, and the question a character
/// with points is asked. The winner's screens are compared below.
#[test]
fn the_ranked_grid_and_the_points_question_are_the_original_s() {
    const FIXTURE: &str = include_str!("../../../../tests/fixtures/screens_results.ndjson");
    let mut r = Recorded::new(FIXTURE);
    let mut w = Walk::new();
    w.press(&[Fire, Fire, Fire, Right, Fire]);
    w.press(&[Right; 8]);
    r.is("opponent_dough", &w.view());
    w.press(&[Fire]);
    r.is("versus_dough", &w.start());
    w.session.career.ratings[0] = 128;
    w.back();
    r.is("modes_after_won", &w.view());
    w.press(&[Right, Fire]);
    r.is("opponents_after_won", &w.view());
    w.press(&[Right; 8]);
    w.press(&[Fire]);
    let versus = w.start();
    r.is("versus_after_won", &versus);
    r.is("versus_before_draw", &versus);
    w.back();
    r.is("modes_after_lost", &w.view());
    w.session.career.ratings[0] = 256;
    r.is("modes_after_draw", &w.view());
    w.press(&[Escape]);
    r.is(
        "credits_after_escape",
        &View::Credits {
            card: 0,
            step: Some(DISSOLVE_STEPS - 1),
        },
    );
    w.press(&[Fire, Fire]);
    r.is("select_with_points", &w.view());
    w.press(&[Fire]);
    r.is("keep_points", &w.view());
    w.press(&[Right]);
    r.is("erase_points", &w.view());
    w.press(&[Left, Fire]);
    r.is("modes_points_kept", &w.view());
    w.press(&[Escape, Fire, Fire, Fire, Right, Fire]);
    r.is("modes_points_erased", &w.view());
    r.all_but(&["result_won", "result_lost", "result_after_draw"]);
}

/// The first seat's side won, or the other's.
fn series_match(career: &mut Career, first_won: bool) {
    let result = MatchResult {
        won: first_won,
        ..MatchResult::default()
    };
    career.finish(result, &mut 0, 1);
}

#[test]
fn two_players_selections_and_versus_screens_are_the_original_s() {
    const FIXTURE: &str = include_str!("../../../../tests/fixtures/screens_two_players.ndjson");
    let mut r = Recorded::new(FIXTURE);
    let mut w = Walk::new();
    w.press(&[Fire, Right, Fire]);
    r.is("two_select_first", &w.view());
    r.is("two_select_again", &w.view());
    w.press(&[Fire]);
    r.is("two_select_second", &w.view());
    r.is("two_select_second_again", &w.view());
    w.press(&[Right]);
    r.is("two_select_second_right", &w.view());
    w.press(&[Left]);
    r.is("two_select_second_left", &w.view());
    w.press(&[Fire]);
    let first = w.start();
    for tag in [
        "two_versus_match1",
        "two_split_match1",
        "two_abandon_match1",
        "two_second_match1",
        "two_nil_match1",
        "two_level_match1",
    ] {
        r.is(tag, &first);
    }
    let after = |wins: &[bool]| {
        let mut career = w.session.career;
        for &first_won in wins {
            series_match(&mut career, first_won);
        }
        versus_view(&career, 1).expect("a versus screen")
    };
    // MACDO, on the first side, wins and changes sides.
    for tag in [
        "two_versus_match2",
        "two_abandon_match2",
        "two_level_match2",
    ] {
        r.is(tag, &after(&[true]));
    }
    r.is("two_split_match2", &after(&[true]));
    // Then YEYE, on the first side now.
    r.is("two_split_match3", &after(&[true, true]));
    r.is("two_level_match3", &after(&[true, true]));
    r.is("two_split_match4", &after(&[true, true, true]));
    // YEYE wins the first match from the second side.
    r.is("two_second_match2", &after(&[false]));
    r.is(
        "two_credits",
        &View::Credits {
            card: 0,
            step: Some(DISSOLVE_STEPS - 1),
        },
    );
    w.back();
    w.press(&[Fire]);
    r.is("two_menu_after", &w.view());
    for tag in r.screens.keys().cloned().collect::<Vec<_>>() {
        if tag.contains("credits") {
            r.is(
                &tag,
                &View::Credits {
                    card: 0,
                    step: Some(DISSOLVE_STEPS - 1),
                },
            );
        }
    }
    r.all_but(&[
        "two_result",
        "two_split_result",
        "two_abandon_result",
        "two_second_result",
        "two_nil_result",
        "two_level_result",
    ]);
}

/// The tournament's four versus screens and the championship's, with the
/// opponents and points the recordings had.
#[test]
fn the_tournament_and_championship_versus_screens_are_the_original_s() {
    const TOURNAMENT: &str = include_str!("../../../../tests/fixtures/screens_tournament.ndjson");
    const CHAMPIONSHIP: &str =
        include_str!("../../../../tests/fixtures/screens_championship.ndjson");
    let face = |who, points| Face { who, points };
    let versus = |kind, round, points, opponent, theirs| View::Versus {
        players: [
            face(Ranked::Player(0), points),
            face(Ranked::Opponent(opponent), theirs),
        ],
        kind,
        round,
        advantage: None,
    };
    let mut r = Recorded::new(TOURNAMENT);
    for (round, points, opponent, theirs) in [
        (1, 0, 1, 64),
        (2, 8, 2, 128),
        (3, 24, 3, 256),
        (4, 56, 4, 360),
    ] {
        let view = versus(GameType::Tournament, round, points, opponent, theirs);
        r.is(&format!("versus_round{round}"), &view);
    }
    r.is(
        "versus_round1_again",
        &versus(GameType::Tournament, 1, 1101, 1, 64),
    );
    let mut career = Career::default();
    career.start_championship(0).expect("a championship");
    let view = versus_view(&career, 1).expect("a versus screen");
    let mut c = Recorded::new(CHAMPIONSHIP);
    c.is("versus_first", &view);
    c.is(
        "versus_second",
        &versus(GameType::Championship, 2, 8, 2, 128),
    );
    c.is(
        "versus_last",
        &versus(GameType::Championship, 15, 8, 15, 16384),
    );
}

/// The winner's screen (`$942c`) after a CHALLENGE won, lost and won again,
/// a TOURNAMENT won and lost and a CHAMPIONSHIP lost, and the victory picture
/// (`$95ac`), each as the career's step asks for it.
#[test]
fn the_winner_s_screen_and_the_victory_picture_are_the_original_s() {
    const RESULTS: &str = include_str!("../../../../tests/fixtures/screens_results.ndjson");
    const TOURNAMENT: &str = include_str!("../../../../tests/fixtures/screens_tournament.ndjson");
    const CHAMPIONSHIP: &str =
        include_str!("../../../../tests/fixtures/screens_championship.ndjson");
    /// The screen after one match of `career`'s game.
    fn after(career: &mut Career, won: bool) -> View {
        let game = career.game.expect("a game");
        let players = [
            Ranked::Player(game.seats[0]),
            Ranked::Opponent(game.opponent),
        ];
        let result = MatchResult {
            won,
            time_up: true,
            ..MatchResult::default()
        };
        let step = career.finish(result, &mut 0, 1);
        result_view(career, game.kind, &step, players).expect("a screen")
    }
    let challenge = |points: u16, won: bool| {
        let mut career = Career::default();
        career.ratings[0] = points;
        career.start_challenge(0, 7).expect("DOUGH");
        after(&mut career, won)
    };
    let mut r = Recorded::new(RESULTS);
    // The points before each match, as the recording had them.
    r.is("result_won", &challenge(0, true));
    r.is("result_lost", &challenge(128, false));
    r.is("result_after_draw", &challenge(128, true));

    let mut t = Recorded::new(TOURNAMENT);
    let mut career = Career::default();
    career.start_tournament(0, &mut 0, 1).expect("a tournament");
    let game = career.game.as_mut().expect("a game");
    // The fourth match, after 8, 16 and 32 points.
    (game.match_number, game.opponent, career.ratings[0]) = (4, 4, 56);
    t.is("result_tournament_won", &after(&mut career, true));
    // Lost in the first round to WEIRD: nothing is taken.
    career.start_tournament(0, &mut 0, 1).expect("a tournament");
    career.game.as_mut().expect("a game").opponent = 1;
    t.is("result_tournament_lost", &after(&mut career, false));

    let mut c = Recorded::new(CHAMPIONSHIP);
    let mut career = Career::default();
    career.ratings[0] = 8;
    career.start_championship(0).expect("a championship");
    career.game.as_mut().expect("a game").opponent = 2;
    c.is("result_championship_lost", &after(&mut career, false));
    career.start_championship(0).expect("a championship");
    career.game.as_mut().expect("a game").opponent = 15;
    let victory = after(&mut career, true);
    assert_eq!(victory, View::Victory);
    c.is("victory", &victory);
}

/// Whom the winner's screen shows after each recorded series, a level one
/// abandoned included (**ST bug**: the second player).
#[test]
fn the_series_winner_shown_is_the_originals() {
    const FIXTURE: &str = include_str!("../../../../tests/fixtures/screens_two_players.ndjson");
    let mut r = Recorded::new(FIXTURE);
    // The winners (0 MACDO, 1 YEYE) of each recorded series, abandoned where
    // neither leads by two.
    for (tag, order) in [
        ("two_result", &[0, 0][..]),
        ("two_split_result", &[0, 1, 0, 0]),
        ("two_abandon_result", &[0]),
        ("two_second_result", &[1, 1]),
        ("two_nil_result", &[]),
        ("two_level_result", &[0, 1]),
    ] {
        let mut career = Career::default();
        career.start_two_players(0, 1, &mut 0, 1).expect("a series");
        let finish = |career: &mut Career, winner: Option<usize>| {
            let game = career.game.expect("the series goes on");
            let result = MatchResult {
                won: winner.is_some_and(|w| game.seats[0] == w as u8),
                abandoned: winner.is_none(),
                ..MatchResult::default()
            };
            career.finish(result, &mut 0, 1)
        };
        let mut step = None;
        for &winner in order {
            step = Some(finish(&mut career, Some(winner)));
        }
        let step = step
            .filter(|s| s.screen.is_some())
            .unwrap_or_else(|| finish(&mut career, None));
        let players = [Ranked::Player(0), Ranked::Player(1)];
        let view = result_view(&career, GameType::TwoPlayers, &step, players);
        r.is(tag, &view.expect("a screen"));
    }
}

#[test]
fn the_credit_cards_and_their_dissolve_are_the_original_s() {
    const OPENING: &str = include_str!("../../../../tests/fixtures/screens_opening.ndjson");
    const DISSOLVE: &str = include_str!("../../../../tests/fixtures/screens_dissolve.ndjson");
    let mut r = Recorded::new(OPENING);
    for card in 0..CARDS {
        r.is(
            &format!("credit{card}"),
            &View::Credits {
                card,
                step: Some(DISSOLVE_STEPS - 1),
            },
        );
    }
    let mut d = Recorded::new(DISSOLVE);
    for card in 0..2 {
        for step in 0..DISSOLVE_STEPS {
            d.is(
                &format!("card{card}_step{step}"),
                &View::Credits {
                    card,
                    step: Some(step),
                },
            );
        }
    }
    d.is(
        "card0_off0",
        &View::Credits {
            card: 0,
            step: None,
        },
    );
    d.all_but(&[]);
}

/// The cards in time: a step a VBL, the card off 209 VBLs after its first, the
/// next 211 after it (`screens_dissolve.ndjson`).
#[test]
fn a_card_comes_and_goes_on_the_original_s_vbls() {
    let art = art();
    let credits = View::Credits {
        card: 0,
        step: None,
    };
    let mut show = Show::new(credits);
    let mut vbls = 0;
    // Under black and while it fades in there is the logo alone.
    while show.view() == credits {
        assert!(!show.vbl(Some(credits), &art.colours));
        vbls += 1;
        assert!(vbls < 100, "the fade in never ends");
    }
    let mut seen = Vec::new();
    for _ in 0..2 * CARD_VBLS {
        seen.push(show.view());
        show.vbl(Some(credits), &art.colours);
    }
    let at = |card: usize, vbl: u32| seen[(card as u32 * CARD_VBLS + vbl) as usize];
    for card in 0..2 {
        for vbl in 0..CARD_VBLS {
            let step = (vbl < 209).then(|| vbl.min(7) as u8);
            assert_eq!(at(card, vbl), View::Credits { card, step }, "{vbl}");
        }
    }
}

/// A choice is followed by a fade out, during which no control is read, and the
/// next screen's fade in.
#[test]
fn a_screen_fades_out_before_the_next_fades_in() {
    let art = art();
    let first = View::PlayerCount {
        cursor: 0,
        pointer: 0,
    };
    let career = Career::default();
    let mut menu = Menu::new(true);
    menu.press(Fire, &mut Career::default());
    assert_eq!(menu.page(), Page::Character { seat: 0 });
    let next = menu_view(&menu, &career);
    let mut show = Show::new(first);
    let full = |show: &Show| show.faded(art.draw(&first)).palette[0] == art.colours;
    let mut vbls = 0;
    while !full(&show) {
        show.vbl(Some(first), &art.colours);
        vbls += 1;
    }
    // Seven levels, a level every third VBL, the first on the third.
    assert_eq!(vbls, 21);
    // The handler takes one more step to see that it has arrived.
    for _ in 0..3 {
        show.vbl(Some(first), &art.colours);
    }
    assert!(!show.leaving());
    show.vbl(Some(next), &art.colours);
    assert!(show.leaving());
    let mut vbls = 1;
    while matches!(show.view(), View::PlayerCount { .. }) {
        assert!(show.leaving());
        show.vbl(Some(next), &art.colours);
        vbls += 1;
    }
    assert!(vbls <= 25, "{vbls}");
    assert!(matches!(show.view(), View::Characters { .. }));
    // The next screen is drawn in the dark, the controls still unread.
    let mut dark = 0;
    while show.leaving() {
        show.vbl(Some(next), &art.colours);
        dark += 1;
    }
    assert_eq!(dark, 9);
}

/// The pointer turns every 5 VBLs, the chosen face changes every 4.
#[test]
fn the_pointer_turns_and_the_face_blinks() {
    let art = art();
    let buttons = View::PlayerCount {
        cursor: 0,
        pointer: 0,
    };
    let mut show = Show::new(buttons);
    for vbl in 0..45 {
        let View::PlayerCount { pointer, .. } = show.view() else {
            panic!("the screen changed")
        };
        assert_eq!(pointer, vbl / 5 % 8);
        show.vbl(Some(buttons), &art.colours);
    }
    let grid = menu_view(&Walk::new().press(&[Fire, Fire]).menu, &Career::default());
    let mut show = Show::new(grid);
    for vbl in 0..20 {
        let View::Characters { lit, .. } = show.view() else {
            panic!("the screen changed")
        };
        assert_eq!(lit, vbl / 4 % 2 == 0, "{vbl}");
        show.vbl(Some(grid), &art.colours);
    }
}

/// `front_fades.ndjson`: the colours of every VBL across each change of screen.
/// The black between the two fades is the original's where it only draws; where
/// it loads from the floppy the app is compared fade by fade.
#[test]
fn the_fades_between_screens_are_the_original_s() {
    const FIXTURE: &str = include_str!("../../../../tests/fixtures/front_fades.ndjson");
    let art = art();
    let face = Face {
        who: Ranked::Player(0),
        points: 100,
    };
    let players = View::PlayerCount {
        cursor: 0,
        pointer: 0,
    };
    let characters = |seat| View::Characters {
        seat,
        two: seat == 1,
        selected: 0,
        lit: true,
        points: [0; disc_core::career::CHARACTERS],
    };
    let keep = View::KeepRating {
        face,
        cursor: 0,
        pointer: 0,
    };
    let types = View::GameTypes {
        character: 0,
        points: 100,
        cursor: 0,
        pointer: 0,
    };
    let opponents = View::Opponents {
        character: 0,
        points: 100,
        selected: 0,
        lit: true,
    };
    let versus = View::Versus {
        players: [face; 2],
        kind: GameType::Challenge,
        round: 1,
        advantage: None,
    };
    let winner = View::Winner {
        face,
        kind: GameType::Challenge,
    };
    let credits = View::Credits {
        card: 0,
        step: None,
    };
    let hex = |colours: &LineColours| {
        colours
            .iter()
            .map(|c| format!("{c:04x}"))
            .collect::<String>()
    };
    let (mut whole, mut loads) = (0, 0);
    for line in FIXTURE.lines() {
        let change = line
            .split("\"change\":\"")
            .nth(1)
            .and_then(|r| r.split('"').next())
            .expect("a change");
        // (the screen left, the one that follows if it is a front screen,
        // whether only drawing lies between)
        let (from, to, drawn) = match change {
            "credits>player_count" => (credits, Some(players), false),
            "player_count>characters" | "player_count>characters_first" => {
                (players, Some(characters(0)), true)
            }
            "characters>keep_rating" | "characters_first>keep_rating_first" => {
                (characters(0), Some(keep), true)
            }
            "characters_second>keep_rating_second" => (characters(1), Some(keep), true),
            "keep_rating_first>characters_second" | "characters_first>characters_second" => {
                (keep, Some(characters(1)), true)
            }
            "keep_rating>game_types" | "characters>game_types" => (keep, Some(types), true),
            "game_types>opponents" => (types, Some(opponents), true),
            "opponents>versus" => (opponents, Some(versus), false),
            "keep_rating_second>versus" => (keep, Some(versus), false),
            "versus>match" | "versus>match_two" => (versus, None, false),
            "result>game_types" => (winner, Some(types), false),
            "result_two>credits" => (winner, Some(credits), false),
            "game_types>credits" => (types, Some(credits), false),
            other => panic!("no views for {other}"),
        };
        // [VBL, colours, fade in, fade out] at each change.
        let steps: Vec<(u32, &str, bool, bool)> = line
            .split("\"steps\":[")
            .nth(1)
            .and_then(|r| r.split("]],").next())
            .expect("steps")
            .split("],[")
            .map(|row| {
                let mut f = row.trim_matches(['[', ']']).split(',');
                let mut next = || f.next().expect("a field").trim_matches('"');
                (
                    next().parse().expect("a VBL"),
                    next(),
                    next() == "1",
                    next() == "1",
                )
            })
            .collect();
        let at = |vbl: u32| {
            let row = steps.iter().rev().find(|row| row.0 <= vbl);
            row.expect("from VBL 0").1
        };

        let mut show = Show::new(from);
        show.vbl(Some(from), &art.colours);
        while show.fading() {
            show.vbl(Some(from), &art.colours);
        }
        let shown = |show: &Show| {
            let frame = show.faded(Frame::new());
            hex(&frame.palette[0])
        };
        // The fade out, to the VBL it is seen to have ended.
        let ended = steps.iter().find(|row| !row.3).expect("an end").0;
        for vbl in 0..ended {
            assert!(!show.vbl(to, &art.colours), "{change}");
            assert_eq!(shown(&show), at(vbl), "{change}: VBL {vbl}");
        }
        let over = show.vbl(to, &art.colours);
        assert_eq!(over, to.is_none(), "{change}");
        assert_eq!(shown(&show), at(ended), "{change}: black");
        if to.is_none() {
            loads += 1;
            continue;
        }
        // The fade in: from where the original sets the flag, or, where the
        // app has no load to wait for, from the end of the fade out.
        let flag = steps.iter().find(|row| row.2).expect("a fade in").0;
        // (whose first step of the handler is then the next VBL's).
        let starts = if drawn { flag } else { ended + 1 };
        let last = steps.last().expect("steps").0;
        for vbl in ended + 1..=starts + (last - flag) {
            show.vbl(to, &art.colours);
            let original = if drawn {
                vbl
            } else {
                vbl.saturating_sub(starts) + flag
            };
            assert_eq!(shown(&show), at(original), "{change}: VBL {vbl}");
        }
        assert_eq!(shown(&show), hex(&art.colours), "{change}");
        if drawn {
            whole += 1;
        } else {
            loads += 1;
        }
    }
    assert!(whole >= 9 && loads >= 9, "{whole} {loads}");
}
