//! `disc_core::career` against the original's own routines
//! (`tests/fixtures/modes.ndjson`, `scripts/mode_probes.py`).

use disc_core::career::{
    self, CHAMPION, CHARACTERS, Career, Game, GameType, MatchResult, OPPONENTS, Screen,
};
use disc_core::match_setup::{self, MatchConfig, Mode, strength_values, tables};
use disc_core::{GameState, MatchRecord, Opponent, Outcome, PlayerId};
use serde_json::Value;

fn records(kind: &str) -> Vec<Value> {
    let path = format!(
        "{}/../../tests/fixtures/modes.ndjson",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap_or_else(|e| panic!("{path}: {e}")))
        .filter(|r| r["kind"] == kind)
        .collect()
}

fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("not a number: {v}"))
}

fn byte(v: &Value) -> u8 {
    u8::try_from(int(v)).unwrap()
}

fn word(v: &Value) -> u16 {
    u16::try_from(int(v)).unwrap()
}

#[test]
fn the_roster_is_the_originals() {
    let opponents = records("opponent");
    assert_eq!(opponents.len(), usize::from(OPPONENTS));
    for r in opponents {
        let n = byte(&r["n"]);
        assert_eq!(career::opponent_name(n), r["name"].as_str(), "{n}");
        assert_eq!(career::opponent_rating(n), Some(word(&r["rating"])), "{n}");
    }
    let characters = records("character");
    assert_eq!(characters.len(), CHARACTERS);
    for r in characters {
        let i = usize::from(byte(&r["i"]));
        assert_eq!(career::character_name(i), r["name"].as_str(), "{i}");
    }
    assert_eq!(career::opponent_name(0), None);
    assert_eq!(career::opponent_rating(OPPONENTS + 1), None);
}

#[test]
fn strength_follows_rating() {
    let rows: Vec<Value> = records("strength_row")
        .into_iter()
        .map(|r| r["row"].clone())
        .collect();
    let ours: Vec<_> = tables::STRENGTH
        .iter()
        .map(|&(t, e, r, s, d)| serde_json::json!([t, e, r, s, d]))
        .collect();
    assert_eq!(ours, rows);

    let cases = records("strength");
    assert_eq!(cases.len(), 32);
    for r in cases {
        let (energy, reach, speed, damage) = strength_values(word(&r["rating"]));
        // Player 2 holds the speed negated ($cd92).
        let speed = if r["side"] == "p2" { -speed } else { speed };
        let got = serde_json::json!({
            "energy": energy, "reach": reach, "speed": speed, "damage": damage
        });
        assert_eq!(got, r["out"], "{r}");
    }
}

/// `$11716` and `$11744`, alone and through `$116ac`.
#[test]
fn every_probed_draw() {
    let mut cases = 0;
    for r in records("draw") {
        cases += 1;
        let mut drawn = [false; 16];
        for n in r["in"]["taken"].as_array().unwrap() {
            drawn[usize::from(byte(n)) - 1] = true;
        }
        let mut rng = byte(&r["in"]["rng"]);
        let got = career::draw_opponent(&mut rng, byte(&r["in"]["vbl"]), &mut drawn);
        assert_eq!(got, Some(byte(&r["out"]["opp"])), "{r}");
        assert_eq!(rng, byte(&r["out"]["rng"]), "{r}");
        let marked: Vec<bool> = r["out"]["drawn"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| int(b) != 0)
            .collect();
        assert_eq!(drawn.to_vec(), marked, "{r}");
    }
    assert!(cases >= 20, "{cases}");

    // Tournament and two players, through the choice routine.
    let mut cases = 0;
    for r in records("choice") {
        let (mode, two) = (int(&r["in"]["mode"]), int(&r["in"]["two"]));
        if mode != 3 && two == 0 {
            continue;
        }
        cases += 1;
        let mut rng = byte(&r["in"]["rng"]);
        let got = career::draw_opponent(&mut rng, byte(&r["in"]["vbl"]), &mut [false; 16]);
        assert_eq!(got, Some(byte(&r["out"]["opp"])), "{r}");
        assert_eq!(rng, byte(&r["out"]["rng"]), "{r}");
    }
    assert_eq!(cases, 34);
}

#[test]
fn a_draw_that_cannot_end_gives_up() {
    let mut drawn = [false; 16];
    drawn[3] = true;
    let mut rng = 3;
    assert_eq!(career::draw_opponent(&mut rng, 0, &mut drawn), None);
}

/// Every opponent number gives its own arena, caps, clock and computer player.
#[test]
fn every_opponent_number_sets_up_its_match() {
    let path = format!(
        "{}/../../tests/fixtures/match_setup.ndjson",
        env!("CARGO_MANIFEST_DIR")
    );
    let setups: Vec<Value> = std::fs::read_to_string(&path)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .filter(|r: &Value| r["kind"] == "setup" && r["mode"] == 2 && r["p1_strength"] == 0)
        .collect();
    assert_eq!(setups.len(), 18);
    for r in setups {
        let n = byte(&r["opp"]);
        // 16 to 18 are the training stages' opponents.
        let mode = if n < match_setup::TRAINING_OPPONENT {
            Mode::Challenge
        } else {
            Mode::Training
        };
        let st = GameState::new_match(MatchConfig::new(mode, n), 0);
        assert_eq!(st.match_record.opponent, n);
        assert_eq!(serde_json::json!(st.match_record.clock), r["clock"], "{n}");
        let far: Vec<_> = st.tiles_far[1..]
            .iter()
            .map(|t| [i64::from(t.tile_type), i64::from(t.hp)])
            .collect();
        assert_eq!(serde_json::json!(far), r["far"], "{n}");
        for (p, key) in st.players.iter().zip(["p1", "p2"]) {
            assert_eq!(i64::from(p.disc_cap), int(&r[key]["disc_cap"]), "{n}");
        }
        let mut want = Opponent::new(n);
        want.in_play = n != match_setup::TRAINING_OPPONENT;
        assert_eq!(st.opponent, Some(want), "{n}");
    }
}

/// Two players: the drawn opponent's arena and clock, and each side as strong
/// as its own character.
#[test]
fn every_probed_two_player_setup() {
    let cases = records("two_player_setup");
    assert_eq!(cases.len(), 14);
    for r in cases {
        let (input, out) = (&r["in"], &r["out"]);
        let mut rng = byte(&input["rng"]);
        let opponent =
            career::draw_opponent(&mut rng, byte(&input["vbl"]), &mut [false; 16]).unwrap();
        assert_eq!(opponent, byte(&out["opp"]), "{r}");

        let mut config = MatchConfig::new(Mode::TwoPlayers, opponent);
        config.strength = [word(&input["p1_rating"]), word(&input["p2_rating"])];
        let st = GameState::new_match(config, 0x1c45);

        assert_eq!(st.match_record.opponent, opponent, "{r}");
        assert_eq!(st.opponent, None, "{r}");
        assert_eq!(
            serde_json::json!(st.match_record.clock),
            out["clock"],
            "{r}"
        );
        let far: Vec<_> = st.tiles_far[1..]
            .iter()
            .map(|t| [i64::from(t.tile_type), i64::from(t.hp)])
            .collect();
        assert_eq!(serde_json::json!(far), out["far"], "{r}");
        for (p, key) in st.players.iter().zip(["p1", "p2"]) {
            for (name, got) in [
                ("x", i64::from(p.world_x)),
                ("y", i64::from(p.world_y)),
                ("state", i64::from(p.state_index)),
                ("energy", i64::from(p.energy)),
                ("reach", i64::from(p.reach)),
                ("speed", i64::from(p.throw_dir_kind)),
                ("damage", i64::from(p.throw_damage)),
                ("disc_cap", i64::from(p.disc_cap)),
            ] {
                assert_eq!(got, int(&out[key][name]), "{key} {name}: {r}");
            }
        }
    }
}

/// Every state `$11782` was run on, one call each.
#[test]
fn every_probed_progression() {
    let cases = records("progress");
    assert_eq!(cases.len(), 382);
    for r in cases {
        let (input, out) = (&r["in"], &r["out"]);
        let flag = |name: &str| int(&input[name]) != 0;
        let two = flag("two");
        let mode = int(&input["mode"]);
        let kind = match mode {
            _ if two => GameType::TwoPlayers,
            1 => GameType::Training,
            // Mode 0 is an abandoned match of any one player game.
            0 | 2 => GameType::Challenge,
            3 => GameType::Tournament,
            4 => GameType::Championship,
            _ => panic!("{r}"),
        };
        let mut drawn = [false; 16];
        for n in input["drawn"].as_array().unwrap() {
            drawn[usize::from(byte(n)) - 1] = true;
        }
        let mut career = Career::default();
        career.ratings[0] = word(&input["p1"]);
        career.game = Some(Game {
            kind,
            seats: [0, 1],
            opponent: byte(&input["opp"]),
            stage: word(&input["stage"]),
            match_number: word(&input["match"]),
            drawn,
            wins: [word(&input["series"][0]), word(&input["series"][1])],
            swapped: flag("swapped"),
        });
        let result = MatchResult {
            won: flag("won"),
            time_up: flag("time_up"),
            points: word(&input["points_6d14"]),
            abandoned: if two { flag("escaped") } else { mode == 0 },
        };
        let mut rng = byte(&input["rng"]);
        let step = career.finish_against(
            result,
            word(&input["opp_rating"]),
            &mut rng,
            byte(&input["vbl"]),
        );

        assert_eq!(step.next.is_some(), out["next_match"] == true, "{r}");
        let screen = step.screen.map(|s| match s {
            Screen::AfterGame => "after_game",
            Screen::Victory => "victory",
        });
        assert_eq!(serde_json::json!(screen), out["screen"], "{r}");
        assert_eq!(career.ratings[0], word(&out["rating"]), "{r}");
        assert_eq!(step.won, int(&out["won"]) != 0, "{r}");
        // What the original leaves behind matters only if a match follows.
        if let Some(game) = career.game {
            assert_eq!(game.opponent, byte(&out["opp"]), "{r}");
            assert_eq!(game.stage, word(&out["stage"]), "{r}");
            assert_eq!(game.match_number, word(&out["match"]), "{r}");
            if two {
                let wins = [word(&out["series"][0]), word(&out["series"][1])];
                assert_eq!(game.wins, wins, "{r}");
                assert_eq!(game.swapped, int(&out["swapped"]) != 0, "{r}");
                // The records change places: player 1's was at `$79be`.
                let first = u8::from(int(&out["p1_record"]) != 0x79be);
                assert_eq!(game.seats, [first, 1 - first], "{r}");
            }
        }
    }
}

/// `$116ac`: whom each game type starts with.
#[test]
fn every_game_type_starts_where_the_original_does() {
    let mut cases = 0;
    for r in records("choice") {
        let input = &r["in"];
        let (mut rng, stride) = (byte(&input["rng"]), byte(&input["vbl"]));
        let mut career = Career::default();
        let config = match (int(&input["mode"]), int(&input["two"]) != 0) {
            (_, true) => career.start_two_players(0, 1, &mut rng, stride),
            (1, _) => career.start_training(0),
            (2, _) => career.start_challenge(0, byte(&input["opp"])),
            (3, _) => career.start_tournament(0, &mut rng, stride),
            (4, _) => career.start_championship(0),
            _ => panic!("{r}"),
        }
        .unwrap();
        cases += 1;
        assert_eq!(config.opponent, byte(&r["out"]["opp"]), "{r}");
        assert_eq!(rng, byte(&r["out"]["rng"]), "{r}");
        if int(&input["mode"]) == 3 {
            let game = career.game.unwrap();
            assert_eq!(game.match_number, word(&r["out"]["match"]), "{r}");
        }
    }
    assert_eq!(cases, 51);
}

#[test]
fn a_championship_runs_weakest_to_strongest_and_makes_a_champion() {
    let mut career = Career::default();
    let mut config = career.start_championship(4).unwrap();
    let win = MatchResult {
        won: true,
        ..MatchResult::default()
    };
    for n in 1..OPPONENTS {
        assert_eq!(config.opponent, n);
        assert_eq!(config.strength[1], career::opponent_rating(n).unwrap());
        config = career.finish(win, &mut 0, 1).next.unwrap();
    }
    let last = career.finish(win, &mut 0, 1);
    assert_eq!((last.next, last.screen), (None, Some(Screen::Victory)));
    assert_eq!(career.ratings[4], CHAMPION);
    career.reset_rating(4);
    assert_eq!(career.ratings[4], 0);
}

#[test]
fn no_game_starts_with_an_entry_that_cannot_be_chosen() {
    let mut career = Career::default();
    assert_eq!(career.start_challenge(0, 0), None);
    assert_eq!(career.start_challenge(0, OPPONENTS + 1), None);
    assert_eq!(career.start_training(CHARACTERS as u8), None);
    assert_eq!(career.start_two_players(2, 2, &mut 0, 1), None);
    assert_eq!(career.game, None);
}

/// `$6cad`, `$6c82` and `$6d14` as a finished match record holds them.
#[test]
fn a_result_is_read_from_the_match_record() {
    let mut record = MatchRecord::default();
    assert_eq!(MatchResult::from_record(&record), None);
    for _ in 0..12 {
        record.award_point(PlayerId::One);
    }
    record.time_up = true;
    record.result = Some(Outcome::Winner(PlayerId::One));
    let got = MatchResult::from_record(&record).unwrap();
    assert_eq!(
        (got.won, got.time_up, got.points, got.abandoned),
        (true, true, 12, false)
    );
    record.result = Some(Outcome::Abandoned);
    assert!(MatchResult::from_record(&record).unwrap().abandoned);
}

/// `results_hatari.ndjson` (Hatari): MACDO's points after matches ended by a
/// fall, by energy and by the clock, won and lost, a knock-out win and a
/// tournament loss among them. Each record holds the match
/// as the loop was left and the points once `$11782` had run.
#[test]
fn every_recorded_ending_changes_the_points_as_the_original_does() {
    let path = format!(
        "{}/../../tests/fixtures/results_hatari.ndjson",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut seen = 0;
    for line in text.lines() {
        let r: Value = serde_json::from_str(line).unwrap_or_else(|e| panic!("{path}: {e}"));
        let exit = &r["exit"];
        let mut career = Career::default();
        career.ratings[0] = word(&r["points_before"]);
        let config = match int(&r["type_6ca0"]) {
            2 => career.start_challenge(0, byte(&r["opp_6c60"])),
            3 => {
                let config = career.start_tournament(0, &mut 0, 1);
                // The draw was the run's own: play the one it had.
                config.map(|mut c| {
                    c.opponent = byte(&r["opp_6c60"]);
                    career.game.as_mut().expect("a tournament").opponent = c.opponent;
                    c
                })
            }
            4 => career.start_championship(0),
            other => panic!("type {other}"),
        };
        assert_eq!(config.map(|c| c.opponent), Some(byte(&r["opp_6c60"])));
        // `$949a`: the first side wins if its won flag is set, both flags or
        // not.
        let result = MatchResult {
            won: int(&exit["p1"]["won"]) != 0,
            time_up: int(&exit["time_up_6c82"]) != 0,
            points: 0,
            abandoned: false,
        };
        let step = career.finish(result, &mut 0, 1);
        assert_eq!(career.ratings[0], word(&r["points_after"]), "{}", r["tag"]);
        assert_eq!(step.screen, Some(Screen::AfterGame), "{}", r["tag"]);
        seen += 1;
    }
    assert_eq!(seen, 9);
}
