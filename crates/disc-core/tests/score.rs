//! Score, the wall transfer's training gate and "a down fighter loses",
//! against the original's own code (`tests/fixtures/match_{hits,tiles}.ndjson`,
//! and the frame counts of `match_idle.ndjson`).

use disc_core::bonus::{self, Bonus, Held};
use disc_core::disc::{Z_FAR, Z_NEAR};
use disc_core::match_setup::{MatchConfig, MatchRecord, Mode};
use disc_core::{
    DiscSlot, GameState, Input, Player, PlayerId, TILE_CELLS, Tile, disc, player, powers,
};
use serde_json::Value;

fn fixture(name: &str) -> Vec<Value> {
    let path = format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{path}: {e}")))
        .collect()
}

fn int(v: &Value) -> i16 {
    i16::try_from(v.as_i64().unwrap_or_else(|| panic!("not a number: {v}"))).unwrap()
}

fn score(v: &Value) -> [u16; 2] {
    [int(&v[0]) as u16, int(&v[1]) as u16]
}

/// The owner byte `disc+$11`.
fn owner(v: &Value) -> PlayerId {
    if int(v) == 0 {
        PlayerId::Two
    } else {
        PlayerId::One
    }
}

/// Both score words at 0x0009, as the probes set them: a point shows the carry.
fn record() -> MatchRecord {
    MatchRecord {
        score: [0x0009; 2],
        ..MatchRecord::default()
    }
}

#[test]
fn a_body_hit_scores_for_the_other_side() {
    let bank = [Tile::default(); TILE_CELLS];
    let mut seen = 0;
    for r in fixture("match_hits.ndjson") {
        if r["kind"] != "hit" {
            continue;
        }
        let p1 = r["side"] == "p1";
        let mut p = Player {
            world_x: 60,
            world_y: if p1 { 18 } else { 54 },
            hit_box: [-3, 11, -20, 18],
            energy: int(&r["energy"]),
            ..Player::default()
        };
        let mut d = DiscSlot {
            active: 0xff,
            aim: owner(&r["owner"]),
            dir_kind: 1,
            damage: int(&r["damage"]),
            world_y: 85,
            ..DiscSlot::default()
        };
        let mut rec = record();
        let z = p.world_y;
        // `shield` is bonus code 4 on the struck side.
        let mut held = [Held::default(); 2];
        let struck = if p1 { PlayerId::One } else { PlayerId::Two };
        if r["shield"] == true {
            held[struck.index()].code = bonus::SHIELD;
        }
        d.damage = powers::body_damage(&held, struck, d.damage);
        if p1 {
            let _ = player::hit_test(
                &mut p,
                &mut d,
                55,
                85,
                z - 1,
                z,
                &bank,
                &mut rec,
                &mut Vec::new(),
            );
        } else {
            let _ = player::p2_hit_test(
                &mut p,
                &mut d,
                55,
                z - 1,
                z,
                &bank,
                &mut rec,
                &mut Vec::new(),
            );
        }
        assert_eq!(rec.score, score(&r["out"]["score"]), "{r}");
        assert_eq!(p.energy, int(&r["out"]["energy"]), "{r}");
        assert_eq!(p.down, r["out"]["lost"] == true, "{r}");
        seen += 1;
    }
    assert_eq!(seen, 40);
}

/// One disc-loop pass of one disc, with both players well clear of it.
fn wall_pass(
    d: &mut DiscSlot,
    players: &mut [Player; 2],
    rec: &mut MatchRecord,
    hp: i16,
    mut bonus: Bonus,
) {
    let floor = [Tile { tile_type: 1, hp }; TILE_CELLS];
    let (mut near, mut far) = (floor, floor);
    for p in players.iter_mut() {
        p.world_y = 40;
    }
    disc::step(
        d,
        0,
        players,
        &mut near,
        &mut [None; 4],
        &mut far,
        &mut [None; 4],
        rec,
        &mut bonus,
        &mut Vec::new(),
    );
}

/// A disc one step short of crossing a wall.
fn at_wall(far: bool, aim: PlayerId, damage: i16) -> DiscSlot {
    DiscSlot {
        active: 0xff,
        aim,
        dir_kind: if far { 1 } else { -3 },
        world_x: 20,
        world_y: 64,
        world_z: if far { Z_FAR } else { Z_NEAR + 2 },
        damage,
        ..DiscSlot::default()
    }
}

#[test]
fn a_destroyed_tile_scores_for_the_side_of_the_other_floor() {
    let mut seen = 0;
    for r in fixture("match_tiles.ndjson") {
        let far = r["bank"] == "far";
        // Each wall damages for the disc that does not transfer there.
        let aim = if far { PlayerId::One } else { PlayerId::Two };
        let mut d = at_wall(far, aim, int(&r["damage"]));
        let mut rec = MatchRecord::default();
        let mut bonus = Bonus::default();
        bonus.held[aim.index()] = Held {
            code: int(&r["bonus_code"]) as u16,
            uses: 2,
            frames: 0,
        };
        wall_pass(
            &mut d,
            &mut [Player::default(); 2],
            &mut rec,
            int(&r["hp"]),
            bonus,
        );
        assert_eq!(rec.score, score(&r["score"]), "{r}");
        seen += 1;
    }
    assert_eq!(seen, 36);
}

#[test]
fn training_turns_the_wall_transfer_off() {
    let mut seen = 0;
    for r in fixture("match_hits.ndjson") {
        if r["kind"] != "wall" {
            continue;
        }
        let far = r["wall"] == "far";
        let mut d = at_wall(far, owner(&r["owner"]), 3);
        let mut players = [Player {
            discs_out: 2,
            disc_cap: 3,
            ..Player::default()
        }; 2];
        let mut rec = MatchRecord {
            // Mode 3, the tournament, plays as a challenge.
            mode: match int(&r["mode"]) {
                0 => Mode::TwoPlayers,
                1 => Mode::Training,
                _ => Mode::Challenge,
            },
            ..MatchRecord::default()
        };
        wall_pass(&mut d, &mut players, &mut rec, 9, Bonus::default());
        let out = &r["out"];
        assert_eq!(d.aim, owner(&out["owner"]), "{r}");
        assert_eq!(d.dir_kind, int(&out["dir_kind"]), "{r}");
        for (i, p) in players.iter().enumerate() {
            assert_eq!(p.discs_out, int(&out["discs_out"][i]), "{r}");
            assert_eq!(p.disc_cap, int(&out["disc_cap"][i]), "{r}");
        }
        seen += 1;
    }
    assert_eq!(seen, 8);
}

/// `match_idle.ndjson`: player 1 is marked down, the won flag of player 2
/// follows when the knock-down ends (row 654), and the defeat sequence
/// finishes 64 frames later (row 718).
#[test]
fn a_down_fighter_loses() {
    for loser in [PlayerId::One, PlayerId::Two] {
        let mut st = GameState::new_match(MatchConfig::new(Mode::TwoPlayers, 1), 0);
        let idle = [Input::default(); 2];
        for _ in 0..100 {
            st.tick(idle);
        }
        let (l, w) = (loser.index(), 1 - loser.index());
        assert_eq!(st.players[l].state_index, player::STATE_IDLE);
        st.players[l].down = true;
        st.tick(idle);
        assert!(st.players[w].round_over, "{loser:?}");
        assert!(!st.players[l].round_over);
        for _ in 0..63 {
            st.tick(idle);
        }
        assert_eq!((st.players[l].end_done, st.finished), (false, 0));
        st.tick(idle);
        assert_eq!((st.players[l].end_done, st.finished), (true, 1));
    }
}
