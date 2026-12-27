//! What a held power does, against the original's own code:
//! `tests/fixtures/bonus_probes.ndjson` (`scripts/bonus_probes.py`,
//! oracle-only). Every expected value is the fixture's.

use disc_core::bonus::{self, Bonus, Held};
use disc_core::match_setup::{MatchRecord, Mode};
use disc_core::{
    COLLAPSE_SLOTS, DiscSlot, GameState, Input, Player, PlayerId, SteerHook, TILE_CELLS, Tile,
    player, powers,
};
use serde_json::Value;

/// The probed records of one kind.
fn probes(kind: &str) -> Vec<Value> {
    let path = format!(
        "{}/../../tests/fixtures/bonus_probes.ndjson",
        env!("CARGO_MANIFEST_DIR")
    );
    let found: Vec<Value> = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{path}: {e}")))
        .filter(|r: &Value| r["kind"] == kind)
        .collect();
    assert!(!found.is_empty(), "no {kind} records");
    found
}

fn num(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("not a number: {v}"))
}

/// `player` and `struck` 0 is player 1.
fn who(v: &Value) -> PlayerId {
    if num(v) == 0 {
        PlayerId::One
    } else {
        PlayerId::Two
    }
}

/// A power as the probe scripts patch it: no uses with no code.
fn held(code: &Value, uses: &Value) -> Held {
    let code = num(code) as u16;
    Held {
        code,
        uses: if code == 0 { 0 } else { num(uses) as u16 },
        frames: 0,
    }
}

/// bonuses / "Double damage" and "Tile breaker": the hit points, the uses left
/// and the point of every probed tile strike.
#[test]
fn a_tile_takes_what_the_original_takes() {
    let records = probes("tile_hit");
    assert_eq!(records.len(), 150);
    for r in records {
        let (k, out) = (&r["in"], &r["out"]);
        // Wall 0 is the far one, player 1's disc.
        let wall = num(&k["wall"]) as usize;
        let thrower = who(&k["wall"]);
        let mut b = Bonus::default();
        b.held[thrower.index()] = Held {
            code: num(&k["held"]) as u16,
            uses: num(&k["uses"]) as u16,
            frames: 0,
        };
        let mut bank = [Tile {
            tile_type: 1,
            hp: 4,
        }; TILE_CELLS];
        bank[3] = Tile {
            tile_type: num(&k["type"]) as u16,
            hp: num(&k["hp"]) as i16,
        };
        let mut record = MatchRecord::default();
        let disc = DiscSlot {
            damage: 3,
            ..DiscSlot::default()
        };
        bonus::wall_strike(
            &mut b,
            thrower,
            &disc,
            3,
            &mut bank,
            &mut [None; COLLAPSE_SLOTS],
            &mut record,
            &mut Vec::new(),
        );
        assert_eq!(
            [i64::from(bank[3].tile_type), i64::from(bank[3].hp)],
            [num(&out["cell"][0]), num(&out["cell"][1])],
            "{r}"
        );
        assert_eq!(
            record.score.map(i64::from),
            [num(&out["score"][0]), num(&out["score"][1])],
            "{r}"
        );
        let got = b.held[wall];
        assert_eq!(
            [got.code, got.uses].map(i64::from),
            [num(&out["powers"][wall][0]), num(&out["powers"][wall][1])],
            "{r}"
        );
    }
}

/// bonuses / "Double damage" and "Shield": the energy left and the knock-out of
/// every probed body strike.
#[test]
fn a_body_strike_costs_what_the_original_costs() {
    let records = probes("body_hit");
    assert_eq!(records.len(), 156);
    for r in records {
        let (k, out) = (&r["in"], &r["out"]);
        let struck = who(&k["struck"]);
        let mut powers_held = [Held::default(); 2];
        powers_held[1 - struck.index()] = held(&k["attacker"], &k["uses"]);
        powers_held[struck.index()] = held(&k["defender"], &k["uses"]);
        let left = num(&k["energy"]) - i64::from(powers::body_damage(&powers_held, struck, 3));
        assert_eq!(left.max(0), num(&out["energy"]), "{r}");
        assert_eq!(left < 0, num(&out["ko"][struck.index()]) != 0, "{r}");
    }
}

/// The disc loop itself applies them: a disc of player 2 through player 1's box.
#[test]
fn the_disc_loop_applies_both_fighters_powers() {
    for (attacker, defender, left) in [
        (0, 0, 17),
        (bonus::DOUBLE_DAMAGE, 0, 14),
        (bonus::DOUBLE_DAMAGE, bonus::SHIELD, 20),
        (0, bonus::SHIELD, 20),
    ] {
        let mut players = [Player {
            world_x: 60,
            world_y: 18,
            hit_box: [-3, 11, -20, 18],
            energy: 20,
            reach: 26,
            ..Player::default()
        }; 2];
        players[1].world_y = 54;
        let mut disc = DiscSlot {
            active: 0xff,
            aim: PlayerId::Two,
            dir_kind: -1,
            damage: 3,
            world_x: 55,
            world_y: 85,
            world_z: 19,
            ..DiscSlot::default()
        };
        let mut b = Bonus::default();
        b.held[0] = Held {
            code: defender,
            uses: 0,
            frames: 100,
        };
        b.held[1] = Held {
            code: attacker,
            uses: 2,
            frames: 0,
        };
        let floor = [Tile {
            tile_type: 1,
            hp: 4,
        }; TILE_CELLS];
        let (mut near, mut far) = (floor, floor);
        let mut record = MatchRecord::default();
        disc_core::disc::step(
            &mut disc,
            0,
            &mut players,
            &mut near,
            &mut [None; COLLAPSE_SLOTS],
            &mut far,
            &mut [None; COLLAPSE_SLOTS],
            &mut record,
            &mut b,
            &mut Vec::new(),
        );
        assert_eq!(players[0].energy, left, "{attacker} {defender}");
        assert_eq!(record.score[1], 1, "{attacker} {defender}");
        assert_eq!(disc.damage, 3, "the disc keeps its own damage");
        assert_eq!(players[0].reach, 26);
        let uses = if attacker == 0 { 2 } else { 1 };
        assert_eq!(b.held[1].uses, uses, "{attacker} {defender}");
    }
}

/// bonuses / "Fast throw": every probed site and code.
#[test]
fn a_throw_has_the_originals_depth_speed() {
    let records = probes("throw");
    assert_eq!(records.len(), 144);
    for r in records {
        let (k, p) = (&r["in"], who(&r["player"]));
        let power = Held {
            code: num(&k["held"]) as u16,
            uses: 1,
            frames: 100,
        };
        let got = powers::throw_speed(power, p, num(&k["speed"]) as i16);
        assert_eq!(i64::from(got), num(&r["out"]["vz"]), "{r}");
    }
}

/// The release both players share serves the fast speed and, not being 1, the
/// doubled sideways step (`$c0d0`, `$c0e8`).
#[test]
fn a_release_under_fast_throw_serves_speed_five() {
    // State 15's release cursors, `$10776` and `$c06e`.
    for (p, cursor, own, fast) in [
        (PlayerId::One, 0x2bee, 1, 5),
        (PlayerId::Two, 0x4602, -1, -5),
    ] {
        for code in [0, bonus::FAST_THROW] {
            let mut st = GameState::new_match(
                disc_core::match_setup::MatchConfig::new(Mode::TwoPlayers, 1),
                0,
            );
            for _ in 0..100 {
                st.tick(Default::default());
            }
            st.bonus.held[p.index()] = Held {
                code,
                uses: 0,
                frames: 100,
            };
            let pl = &mut st.players[p.index()];
            pl.state_index = 15;
            pl.anim_cursor = cursor;
            pl.throw_dir_kind = own;
            let mut stick = [Input::default(); 2];
            stick[p.index()].dir = disc_core::DirBits::LEFT;
            st.tick(stick);
            let disc = st.discs.iter().find(|d| d.occupied()).expect("a disc");
            let (speed, step) = if code == 0 { (own, -1) } else { (fast, -2) };
            assert_eq!((disc.dir_kind, disc.vel_x), (speed, step), "{p:?} {code}");
            assert_eq!(st.players[p.index()].throw_dir_kind, own);
        }
    }
}

/// bonuses / "Long reach": the depths that start the fighter moving and those
/// that catch, per held code and own reach.
#[test]
fn a_fighter_meets_a_disc_from_the_originals_depths() {
    let records = probes("reach");
    assert_eq!(records.len(), 36);
    let bank = [Tile {
        tile_type: 1,
        hp: 4,
    }; TILE_CELLS];
    for r in records {
        let k = &r["in"];
        let p = who(&k["player"]);
        let power = Held {
            code: num(&k["held"]) as u16,
            uses: 1,
            frames: 100,
        };
        let (mut steers, mut catches) = (Vec::new(), Vec::new());
        for z in 0..80 {
            let mut pl = Player {
                world_x: num(&k["disc_x"]) as i16 + 3,
                world_y: num(&k["player_z"]) as i16,
                reach: powers::reach(power, num(&k["reach"]) as i16),
                ..Player::default()
            };
            let mut disc = DiscSlot {
                aim: p,
                dir_kind: if p == PlayerId::One { -1 } else { 1 },
                ..DiscSlot::default()
            };
            player::anticipate(&mut pl, p, &mut disc, num(&k["disc_x"]) as i16, z, &bank);
            if disc.hook != SteerHook::None {
                steers.push(i64::from(z));
            }
            if pl.state_index == 0x1b {
                catches.push(i64::from(z));
            }
        }
        let spans = |zs: Vec<i64>| {
            let mut out: Vec<[i64; 2]> = Vec::new();
            for z in zs {
                match out.last_mut() {
                    Some(last) if last[1] == z - 1 => last[1] = z,
                    _ => out.push([z, z]),
                }
            }
            serde_json::json!(out)
        };
        assert_eq!(spans(steers), r["out"]["steers"], "{r}");
        assert_eq!(spans(catches), r["out"]["catches"], "{r}");
    }
}
