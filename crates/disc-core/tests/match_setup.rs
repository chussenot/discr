//! `GameState::new_match` and the entrance against the original's own setup
//! code (`tests/fixtures/match_{setup,entrance,tiles}.ndjson`).

use disc_core::bonus::Held;
use disc_core::match_setup::{MatchConfig, Mode, STATE_ENTRANCE};
use disc_core::{Collapse, DirBits, GameState, Input, PlayerId, TILE_CELLS, Tile, powers, tile};
use serde_json::Value;

fn fixture(name: &str) -> Vec<Value> {
    let path = format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{path}: {e}")))
        .collect()
}

fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("not a number: {v}"))
}

fn mode(v: i64) -> Mode {
    match v {
        0 => Mode::TwoPlayers,
        1 => Mode::Training,
        2 => Mode::Challenge,
        _ => panic!("mode {v}"),
    }
}

fn check_fighter(st: &GameState, who: usize, want: &Value, case: &str) {
    let p = st.players[who];
    let got = [
        ("x", i64::from(p.world_x)),
        ("y", i64::from(p.world_y)),
        ("energy", i64::from(p.energy)),
        ("reach", i64::from(p.reach)),
        ("speed", i64::from(p.throw_dir_kind)),
        ("damage", i64::from(p.throw_damage)),
        ("discs_out", i64::from(p.discs_out)),
        ("disc_cap", i64::from(p.disc_cap)),
        ("score", i64::from(st.match_record.score[who])),
    ];
    for (name, value) in got {
        assert_eq!(value, int(&want[name]), "{case}: player {who} {name}");
    }
}

#[test]
fn every_probed_setup() {
    let mut cases = 0;
    for r in fixture("match_setup.ndjson") {
        if r["kind"] != "setup" {
            continue;
        }
        cases += 1;
        let (m, opp) = (int(&r["mode"]), int(&r["opp"]));
        let case = format!("mode {m} opponent {opp} strength {}", r["p1_strength"]);
        // Mode 0 was probed with `$6c96` clear, which the menus never leave:
        // `$116ac` then takes opponent 1 (`$1170e`). A series draws its
        // opponent (`tests/career.rs`).
        let chosen = if mode(m) == Mode::TwoPlayers {
            int(&r["opp_after"])
        } else {
            opp
        };
        let mut config = MatchConfig::new(mode(m), chosen as u8);
        config.strength[0] = int(&r["p1_strength"]) as u16;
        let st = GameState::new_match(config, 0x1c45);

        let rec = st.match_record;
        assert_eq!(i64::from(rec.opponent), int(&r["opp_after"]), "{case}");
        for (bank, got) in [("far", &st.tiles_far), ("near", &st.tiles)] {
            let got: Vec<_> = got[1..]
                .iter()
                .map(|t| [i64::from(t.tile_type), i64::from(t.hp)])
                .collect();
            assert_eq!(serde_json::json!(got), r[bank], "{case}: {bank} bank");
        }
        assert_eq!(st.tiles[0], Tile::default(), "{case}: the shared entry");
        for (d, want) in st.discs.iter().zip(r["discs"].as_array().unwrap()) {
            assert_eq!(i64::from(d.active), int(&want[0]), "{case}");
            assert_eq!(d.aim, PlayerId::One, "{case}");
        }
        assert_eq!(serde_json::json!(rec.clock), r["clock"], "{case}");
        assert_eq!(i64::from(rec.clock_sub), int(&r["clock_sub"]), "{case}");
        assert_eq!(rec.clock_running, int(&r["clock_run"]) != 0, "{case}");
        assert_eq!(rec.time_up, int(&r["time_up"]) != 0, "{case}");
        assert_eq!(i64::from(st.finished), int(&r["finished"]), "{case}");
        assert_eq!(st.players.map(|p| p.end_done), [false; 2], "{case}");

        check_fighter(&st, 0, &r["p1"], &case);
        check_fighter(&st, 1, &r["p2"], &case);
        let p1 = st.players[0];
        assert_eq!(i64::from(p1.state_index), int(&r["p1"]["state"]), "{case}");
        // flags are [$xxab (in play), $xxac (down), $xxad (round over)].
        for (p, key) in [(p1, "p1"), (st.players[1], "p2")] {
            let flags = &r[key]["flags"];
            assert_eq!(p.down, int(&flags[1]) != 0, "{case}");
            assert_eq!(p.round_over, int(&flags[2]) != 0, "{case}");
        }
        let in_play = int(&r["p2"]["flags"][0]) != 0;
        if mode(m) == Mode::TwoPlayers {
            assert_eq!(st.opponent, None, "{case}");
        } else {
            assert_eq!(st.opponent.unwrap().in_play, in_play, "{case}");
        }
        // With player 2 out of play the probe's junk state is what remains.
        if in_play {
            assert_eq!(
                i64::from(st.players[1].state_index),
                int(&r["p2"]["state"]),
                "{case}"
            );
        }
    }
    // Opponents 1..18, player 1 at and below seven thresholds, training, two.
    assert_eq!(cases, 34);
}

/// Control comes 76 video frames after the first pass, for every opponent, and
/// the fighters stand where the original puts them.
#[test]
fn every_entrance_ends_where_the_original_does() {
    let mut cases = 0;
    for r in fixture("match_setup.ndjson") {
        if r["kind"] != "entrance" {
            continue;
        }
        cases += 1;
        let opp = int(&r["opp"]) as u8;
        let mut st = GameState::new_match(MatchConfig::new(Mode::Challenge, opp), 0x1c45);
        let passes = int(&r["control_frame"]) - int(&r["start_frame"]) + 1;
        let held = Input {
            dir: DirBits::RIGHT,
            ..Input::default()
        };
        for pass in 1..passes {
            st.tick([held, Input::default()]);
            assert_eq!(st.players[0].state_index, STATE_ENTRANCE, "{opp} {pass}");
        }
        st.tick([held, Input::default()]);
        let rec = st.match_record;
        assert_eq!(serde_json::json!(rec.clock), r["clock_at_control"], "{opp}");
        assert_eq!(
            i64::from(rec.clock_sub),
            int(&r["clock_sub_at_control"]),
            "{opp}"
        );
        // The first tick is set-up's own frame.
        assert_eq!(i64::from(st.frame), 0x1c45 + passes - 1, "{opp}");
        for (who, key) in [(0, "p1"), (1, "p2")] {
            let p = st.players[who];
            assert_eq!(p.state_index, 0, "opponent {opp}");
            assert_eq!(i64::from(p.world_x), int(&r[format!("{key}_x")]), "{opp}");
            assert_eq!(i64::from(p.world_y), int(&r[format!("{key}_y")]), "{opp}");
        }
    }
    assert_eq!(cases, 18);
}

/// The recorded match start, row by row: opponent 15, player 1 holding right
/// from frame 40. The recording runs one pass or none or two in a frame, as
/// its `updates` column says.
#[test]
fn the_recorded_entrance() {
    entrance("match_entrance.ndjson", 39);
}

/// The same under ST timing (`match_st.provenance.md`), where set-up runs one
/// frame earlier and a VBL falls inside its first iteration, before the pass.
#[test]
fn the_recorded_entrance_under_st_timing() {
    entrance("match_entrance_st.ndjson", 38);
}

fn entrance(name: &str, start: usize) {
    let rows = fixture(name);
    let mut st = GameState::new_match(MatchConfig::new(Mode::Challenge, 15), 0);
    let mut held = Input::default();
    // A row sampled before the first pass is half set up: nothing on it is
    // compared, and the next row, which has no iteration of its own, shows the
    // pass.
    let mid = rows[start]["updates"] != 0 && rows[start]["pass_joy"] == serde_json::json!([]);
    // A set-up row sampled before the first iteration still holds the cells of
    // the match before: set-up does not write `$6cb0`, `$6d30`.
    if int(&rows[start]["outer"]) == 0 {
        for (p, row) in st.players.iter_mut().zip([0, 1]) {
            p.grid_cell = int(&rows[start]["player"][row]["cell"]) as u16;
        }
    }
    // Player 1 then walks to the wall and into state 14, which is not
    // modelled; the last row before it is 127.
    for row in &rows[start..=127] {
        if int(&row["frame"]) >= 40 {
            held.dir = DirBits::RIGHT;
        }
        let first = row["frame"] == rows[start]["frame"];
        let after = int(&row["frame"]) == int(&rows[start]["frame"]) + 1;
        if mid && after {
            st.tick_frame(&[], 0);
            st.loop_frames += 1;
        } else {
            let passes = vec![[held, Input::default()]; int(&row["updates"]) as usize];
            st.tick_frame(&passes, int(&row["outer"]) as usize);
        }
        if mid && first {
            continue;
        }
        for who in 0..2 {
            // Player 2's computer acts after control; the replay of its
            // decisions is another change's subject. Its first move is 77
            // frames after set-up's.
            if who == 1 && int(&row["frame"]) > int(&rows[start]["frame"]) + 76 {
                continue;
            }
            let (p, want) = (st.players[who], &row["player"][who]);
            let at = format!("row {} player {who}", row["frame"]);
            assert_eq!(i64::from(p.world_x), int(&want["x"]), "{at} x");
            assert_eq!(i64::from(p.world_y), int(&want["y"]), "{at} y");
            assert_eq!(i64::from(p.state_index), int(&want["state"]), "{at} state");
            assert_eq!(i64::from(p.grid_cell), int(&want["cell"]), "{at} cell");
            assert_eq!(i64::from(p.anim_cursor), int(&want["anim"]), "{at} anim");
            assert_eq!(serde_json::json!(p.hit_box), want["box"], "{at} box");
            assert_eq!(i64::from(p.x_delta), int(&want["x_delta"]), "{at} x_delta");
            assert_eq!(i64::from(p.energy), int(&want["energy"]), "{at}");
            assert_eq!(i64::from(p.disc_cap), int(&want["disc_cap"]), "{at}");
        }
    }
}

#[test]
fn the_wall_routines_and_the_indestructible_value() {
    let mut cases = 0;
    for r in fixture("match_tiles.ndjson") {
        let code = int(&r["bonus_code"]);
        cases += 1;
        let mut tiles = [Tile::default(); TILE_CELLS];
        tiles[1] = Tile {
            tile_type: 1,
            hp: int(&r["hp"]) as i16,
        };
        let mut collapse: [Option<Collapse>; disc_core::COLLAPSE_SLOTS] = Default::default();
        // Code 3 is the one that takes hit points off a 7.
        let power = Held {
            code: code as u16,
            ..Held::default()
        };
        if powers::damages(power, tiles[1].hp) {
            let damage = powers::tile_damage(power, int(&r["damage"]) as i16);
            tile::damage_any(&mut tiles, 1, damage, &mut collapse, &mut Vec::new());
        }
        assert_eq!(i64::from(tiles[1].tile_type), int(&r["out"]["type"]), "{r}");
        assert_eq!(i64::from(tiles[1].hp), int(&r["out"]["hp"]), "{r}");
    }
    assert_eq!(cases, 36);
}
