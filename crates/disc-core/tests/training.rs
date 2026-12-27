//! Training's own rules against the original: the target marks and the racket
//! point. Records from `tests/fixtures/modes.ndjson` (oracle-only, see
//! `modes.provenance.md`). Whole stages are replayed by `disc-tools`.

use disc_core::bonus::{self, Bonus};
use disc_core::match_setup::{MatchRecord, Mode, TRAINING_OPPONENT};
use disc_core::player::{self, STATE_SHIELD_SWING};
use disc_core::{DiscSlot, GameState, Input, MatchConfig, Player, PlayerId, TILE_CELLS, Tile};
use serde_json::Value;

fn records(kind: &str) -> Vec<Value> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/modes.ndjson"
    );
    std::fs::read_to_string(path)
        .expect("fixture")
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).expect("json"))
        .filter(|v| v["kind"] == kind)
        .collect()
}

fn num(v: &Value) -> i64 {
    v.as_i64().expect("number")
}

fn mode_of(v: &Value) -> Mode {
    match num(v) {
        0 => Mode::TwoPlayers,
        1 => Mode::Training,
        _ => Mode::Challenge,
    }
}

fn record(mode: Mode, stage: i64) -> MatchRecord {
    MatchRecord {
        mode,
        opponent: TRAINING_OPPONENT + stage as u8,
        ..MatchRecord::default()
    }
}

/// game-modes / "Training targets": a mark goes out in the first stage only,
/// on both walls, and nothing is rolled.
#[test]
fn a_target_mark_goes_out_in_the_first_stage_only() {
    let cases = records("mark");
    assert_eq!(cases.len(), 26);
    for r in cases {
        let (k, out) = (&r["in"], &r["out"]);
        // `$9c52` with the ordinary countdown at its end.
        let mut b = Bonus {
            countdown: 1,
            ..Bonus::default()
        };
        let mut rng = num(&k["rng"]) as u8;
        let mut near = [Tile {
            tile_type: 1,
            hp: 7,
        }; TILE_CELLS];
        let mut far = near;
        let training = record(mode_of(&k["mode"]), num(&k["stage"])).training_stage();
        b.gate(&mut rng, 0, training, &mut near, &mut far);
        assert_eq!(b.tile != 0, out["mark"].as_bool().expect("mark"), "{r}");
        assert_eq!(b.barrier != 0, out["item"].as_bool().expect("item"), "{r}");
        for (field, got) in [
            ("cell", b.pos),
            ("code", b.code),
            ("frames", b.life),
            ("countdown", b.countdown),
            ("rng", u16::from(rng)),
        ] {
            assert_eq!(i64::from(got), num(&out[field]), "{r}: {field}");
        }
        for (name, bank) in [("near_flagged", &near), ("far_flagged", &far)] {
            let got: Vec<i64> = (1..TILE_CELLS)
                .filter(|&c| bank[c].hp & bonus::MARK != 0)
                .map(|c| c as i64 - 1)
                .collect();
            let want: Vec<i64> = out[name].as_array().expect(name).iter().map(num).collect();
            assert_eq!(got, want, "{r}: {name}");
        }
    }
}

/// game-modes / "Training targets": a claimed mark scores, even on an
/// indestructible position, and player 1 gets no power for it.
#[test]
fn a_claimed_mark_scores_and_gives_player_one_nothing() {
    let cases = records("mark_claim");
    assert_eq!(cases.len(), 4);
    for r in cases {
        let (k, out) = (&r["in"], &r["out"]);
        let who = if k["bank"] == "far" {
            PlayerId::One
        } else {
            PlayerId::Two
        };
        let mut b = Bonus {
            tile: 0xff,
            code: bonus::TARGET,
            life: 100,
            ..Bonus::default()
        };
        b.held = [bonus::Held {
            code: bonus::SHIELD,
            uses: 0,
            frames: 1000,
        }; 2];
        let mut tiles = [Tile {
            tile_type: 1,
            hp: num(&k["hp"]) as i16,
        }; TILE_CELLS];
        let mut rec = record(mode_of(&k["mode"]), 0);
        let disc = DiscSlot {
            damage: 1,
            ..DiscSlot::default()
        };
        bonus::wall_strike(
            &mut b,
            who,
            &disc,
            1,
            &mut tiles,
            &mut Default::default(),
            &mut rec,
            &mut Vec::new(),
        );
        assert_eq!(i64::from(tiles[1].hp), num(&out["cell"][1]), "{r}");
        assert_eq!(
            rec.score.map(i64::from).to_vec(),
            nums(&out["score"]),
            "{r}"
        );
        for (i, name) in ["p1", "p2"].into_iter().enumerate() {
            let held = b.held[i];
            assert_eq!(
                [held.code, held.frames, held.uses].map(i64::from).to_vec(),
                nums(&out[name]),
                "{r}: {name}"
            );
        }
        assert_eq!(i64::from(b.code), num(&out["mark_code"]), "{r}");
    }
}

fn nums(v: &Value) -> Vec<i64> {
    v.as_array().expect("array").iter().map(num).collect()
}

/// game-modes / "Racket points in training": player 1's racket return, in every
/// mode, training stage and owner.
#[test]
fn a_racket_return_scores_only_in_the_third_stage() {
    let cases = records("racket");
    assert_eq!(cases.len(), 30);
    for r in cases {
        let (k, out) = (&r["in"], &r["out"]);
        // Raw owner 0 is player 2's disc.
        let owner = |raw: i64| {
            if raw == 0 {
                PlayerId::Two
            } else {
                PlayerId::One
            }
        };
        let mut p = Player {
            state_index: STATE_SHIELD_SWING,
            world_x: 80,
            world_y: 30,
            shield_box: [0, -10, 10],
            ..Player::default()
        };
        let mut disc = DiscSlot {
            active: 0xff,
            aim: owner(num(&k["owner"])),
            world_x: 80,
            world_z: 32,
            dir_kind: -3,
            ..DiscSlot::default()
        };
        let mut rec = record(mode_of(&k["mode"]), num(&k["stage"]));
        rec.score = [9, 0];
        let floor = [Tile::default(); TILE_CELLS];
        let _z = player::hit_test(
            &mut p,
            &mut disc,
            80,
            0,
            32,
            29,
            &floor,
            &mut rec,
            &mut Vec::new(),
        );
        assert_eq!(disc.dir_kind, 3, "{r}: the racket took it");
        assert_eq!(
            rec.score.map(i64::from).to_vec(),
            nums(&out["score"]),
            "{r}"
        );
        assert_eq!(disc.aim, owner(num(&out["owner"])), "{r}");
    }
}

// ---------------------------------------------------------------------------
// The Hatari run of the three stages (`training_hatari.ndjson`).

fn hatari(run: &str) -> Vec<Value> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/training_hatari.ndjson"
    );
    std::fs::read_to_string(path)
        .expect("fixture")
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).expect("json"))
        .filter(|v| v["run"] == run)
        .collect()
}

fn stage_of(v: &Value) -> GameState {
    let opponent = num(&v["opp"]) as u8;
    GameState::new_match(
        MatchConfig::new(Mode::Training, opponent),
        num(&v["counter"]) as u32,
    )
}

/// What set-up leaves in each stage: clock, shields, who holds a disc, who
/// takes part and the floor.
#[test]
fn each_stage_is_set_up_as_on_hatari() {
    for run in ["idle", "random"] {
        let setups: Vec<Value> = hatari(run)
            .into_iter()
            .filter(|v| v["event"] == "setup")
            .collect();
        assert_eq!(setups.len(), 3, "{run}");
        for (stage, v) in setups.iter().enumerate() {
            let at = format!("{run} stage {}", stage + 1);
            assert_eq!(num(&v["stage"]), stage as i64, "{at}");
            assert_eq!(num(&v["opp"]), 16 + stage as i64, "{at}");
            let st = stage_of(v);
            assert_eq!(
                st.match_record.clock.map(i64::from).to_vec(),
                nums(&v["clock"]),
                "{at}"
            );
            assert_eq!(
                i64::from(st.players[0].energy),
                num(&v["energy_p1"]),
                "{at}"
            );
            for (i, side) in ["p1", "p2"].into_iter().enumerate() {
                let held = st.bonus.held[i];
                assert_eq!(
                    i64::from(held.code),
                    num(&v[format!("code_{side}")]),
                    "{at}"
                );
                assert_eq!(
                    i64::from(held.frames),
                    num(&v[format!("frames_{side}")]),
                    "{at}"
                );
            }
            // The stage with no opponent leaves their record alone.
            let sides = if stage == 0 { 1 } else { 2 };
            for (i, side) in ["p1", "p2"].into_iter().take(sides).enumerate() {
                let p = &st.players[i];
                assert_eq!(
                    i64::from(p.disc_cap),
                    num(&v[format!("cap_{side}")]),
                    "{at}"
                );
                assert_eq!(
                    i64::from(p.discs_out),
                    num(&v[format!("discs_{side}")]),
                    "{at}"
                );
            }
            let in_play = st.opponent.expect("computer side").in_play;
            assert_eq!(in_play, num(&v["p2_in_play"]) != 0, "{at}");
            for (bank, want) in [(&st.tiles_far, &v["far"]), (&st.tiles, &v["near"])] {
                for (cell, want) in want.as_array().expect("bank").iter().enumerate() {
                    let t = bank[cell + 1];
                    assert_eq!(
                        vec![i64::from(t.tile_type), i64::from(t.hp)],
                        nums(want),
                        "{at} cell {cell}"
                    );
                }
            }
        }
    }
}

/// With no input a stage runs its whole minute, the opponent's hits take no
/// energy, and in the first stage a new mark follows each one that expires.
#[test]
fn an_idle_stage_runs_as_on_hatari() {
    let records = hatari("idle");
    let marks: Vec<i64> = records
        .iter()
        .filter(|v| v["event"] == "mark")
        .map(|v| num(&v["counter"]))
        .collect();
    let period = marks[1] - marks[0];
    assert!(marks.windows(2).all(|w| w[1] - w[0] == period));

    let setups = records.iter().filter(|v| v["event"] == "setup");
    let exits = records.iter().filter(|v| v["event"] == "exit");
    for (stage, (setup, exit)) in setups.zip(exits).enumerate() {
        let mut st = stage_of(setup);
        let counter = st.frame;
        let mut placed = Vec::new();
        let mut serves = Vec::new();
        let mut frames = 0;
        while st.result().is_none() && frames < 4000 {
            let out = st.bonus.tile;
            let discs = st.players[1].discs_out;
            st.tick([Input::default(); 2]);
            frames = st.frame - counter;
            if st.players[1].discs_out > discs {
                serves.push(i64::from(frames));
            }
            if st.bonus.tile == 0xff && out != 0xff {
                placed.push(i64::from(frames));
            }
        }
        if stage == 0 {
            assert_eq!(placed.len(), marks.len());
            assert!(placed.windows(2).all(|w| w[1] - w[0] == period));
        } else {
            assert!(placed.is_empty(), "stage {}", stage + 1);
        }
        assert_eq!(st.players[0].energy, num(&exit["energy_p1"]) as i16);
        // The third stage's opponent serves, frame for frame.
        let start = num(&setup["counter"]);
        let recorded: Vec<i64> = records
            .iter()
            .filter(|v| v["event"] == "serve_p2" && v["opp"] == setup["opp"])
            .map(|v| num(&v["counter"]) - start)
            .collect();
        assert_eq!(serves, recorded, "stage {}", stage + 1);
        // The minute, then the end sequence, to the frame.
        assert_eq!(st.match_record.clock, [0; 4]);
        assert!(st.match_record.time_up);
        let original = num(&exit["counter"]) - num(&setup["counter"]);
        let frames = i64::from(frames);
        assert_eq!(frames, original, "stage {}", stage + 1);
        assert_eq!(
            i64::from(st.match_record.score[1]),
            num(&exit["score_p2"]),
            "stage {}",
            stage + 1
        );
    }
}
