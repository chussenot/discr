//! Bonus tiles and held powers against the original's own code:
//! `tests/fixtures/bonus_probes.ndjson` (`scripts/bonus_probes.py`,
//! oracle-only). Every expected value is the fixture's.
//!
//! What a power *does* to damage, throws and reach is `bonus-system` groups 4
//! and 5 and is not tested here.

use disc_core::bonus::{self, Bonus, Held};
use disc_core::match_setup::{MatchRecord, Mode};
use disc_core::tile::INDESTRUCTIBLE_HP;
use disc_core::{
    COLLAPSE_SLOTS, DiscSlot, GameState, PlayerId, TILE_CELLS, TILE_TYPE_DESTROYED, Tile,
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

/// An input the script leaves out has this value.
fn opt(v: &Value, default: i64) -> i64 {
    v.as_i64().unwrap_or(default)
}

fn floor(tile_type: u16, hp: i16) -> [Tile; TILE_CELLS] {
    [Tile { tile_type, hp }; TILE_CELLS]
}

/// Nothing out and the roll one gate call away, as the script's `idle`.
struct Probe {
    bonus: Bonus,
    rng: u8,
    near: [Tile; TILE_CELLS],
    far: [Tile; TILE_CELLS],
}

impl Probe {
    fn idle(c: u8) -> Self {
        Probe {
            bonus: Bonus {
                countdown: 1,
                ..Bonus::default()
            },
            rng: c,
            near: floor(1, 4),
            far: floor(1, 4),
        }
    }

    fn gate(&mut self, stride: u8, training: Option<u8>) {
        self.bonus.gate(
            &mut self.rng,
            stride,
            training,
            &mut self.near,
            &mut self.far,
        );
    }

    /// `marked`: `[bank, cell]`, bank 0 the far one and cells from 0.
    fn marked(&self) -> Vec<[i64; 2]> {
        let mut v = Vec::new();
        for (b, bank) in [&self.far, &self.near].into_iter().enumerate() {
            for c in 0..8 {
                if bank[c + 1].hp & bonus::MARK != 0 {
                    v.push([b as i64, c as i64]);
                }
            }
        }
        v
    }

    fn check(&self, want: &Value, what: &str) {
        let b = &self.bonus;
        for (field, got) in [
            ("tile", u16::from(b.tile)),
            ("barrier", u16::from(b.barrier)),
            ("pos", b.pos),
            ("life", b.life),
            ("code", b.code),
            ("countdown", b.countdown),
            ("rng", u16::from(self.rng)),
        ] {
            assert_eq!(i64::from(got), num(&want[field]), "{what}: {field}");
        }
        let marked: Vec<[i64; 2]> = want["marked"]
            .as_array()
            .expect("marked")
            .iter()
            .map(|m| [num(&m[0]), num(&m[1])])
            .collect();
        assert_eq!(self.marked(), marked, "{what}: marked");
    }
}

/// bonuses / "Bonus roll": every value of the random byte, at three strides.
#[test]
fn every_roll_value_has_the_originals_outcome() {
    let records = probes("roll");
    assert_eq!(records.len(), 768);
    for r in records {
        let (c, stride) = (num(&r["in"]["c"]) as u8, num(&r["in"]["stride"]) as u8);
        let mut p = Probe::idle(c);
        p.gate(stride, None);
        p.check(&r["out"], &format!("roll {c} stride {stride}"));
    }
}

/// bonuses / "Bonus tile" and "Mid-court barrier": the object after each of 300
/// gate calls from its roll, without the removal draws.
#[test]
fn an_object_lives_as_long_as_the_originals() {
    for r in probes("lifetime") {
        let (c, stride) = if r["object"] == "tile" {
            (8, 0)
        } else {
            (0xd2, 0x30)
        };
        let mut p = Probe::idle(c);
        for _ in 0..num(&r["in"]["calls"]) {
            p.gate(stride, None);
        }
        p.check(&r["out"], &format!("{} {}", r["object"], r["in"]));
    }
}

/// The countdown, the cooldown and the states of an object being removed.
#[test]
fn the_gate_takes_the_originals_branch() {
    let mut seen = 0;
    for r in probes("gate") {
        let k = &r["in"];
        // `target` is the training stage, `$6c9e`.
        let training = (opt(&k["mode"], 2) == 1).then(|| opt(&k["target"], 0) as u8);
        let mut p = Probe::idle(8);
        p.bonus.countdown = opt(&k["countdown"], 1) as u16;
        p.bonus.life = opt(&k["life"], 0) as u16;
        p.bonus.tile = opt(&k["tile"], 0) as u8;
        p.bonus.barrier = opt(&k["barrier"], 0) as u8;
        // The animation's sprite pointer: tile $1d51c by $40, barrier $ee6 by
        // $20.
        if let Some(anim) = k["anim"].as_i64() {
            p.bonus.grown = if p.bonus.tile != 0 {
                ((anim - 0x1d51c) / 0x40) as u8
            } else {
                ((anim - 0xee6) / 0x20) as u8
            };
        }
        if p.bonus.tile != 0 {
            p.bonus.pos = 3;
            p.far[4].hp = 0x84;
            p.near[4].hp = 0x87;
        }
        p.gate(0, training);
        p.check(&r["out"], &format!("gate {k}"));
        seen += 1;
    }
    assert_eq!(seen, 29);
}

#[test]
fn removal_draws_count_down_to_nothing() {
    for r in probes("removal_draw") {
        let mut b = Bonus::default();
        // $1490c draws the tile, $12438 the barrier.
        let state = num(&r["in"]["state"]) as u8;
        let tile = num(&r["routine"]) == 0x1490c;
        if tile {
            b.tile = state;
        } else {
            b.barrier = state;
        }
        b.removal_draw();
        assert_eq!(i64::from(b.tile), num(&r["out"]["tile"]), "{r}");
        assert_eq!(i64::from(b.barrier), num(&r["out"]["barrier"]), "{r}");
    }
}

fn powers(b: &Bonus) -> Vec<Vec<i64>> {
    b.held
        .iter()
        .map(|h| vec![h.code.into(), h.uses.into(), h.frames.into()])
        .collect()
}

fn want_powers(v: &Value) -> Vec<Vec<i64>> {
    v.as_array()
        .expect("powers")
        .iter()
        .map(|p| p.as_array().expect("power").iter().map(num).collect())
        .collect()
}

/// Player 1 at the far wall (`wall` 0), player 2 at the near one.
fn holder(wall: i64) -> PlayerId {
    if wall == 0 {
        PlayerId::One
    } else {
        PlayerId::Two
    }
}

/// One wall strike on tile cell 2 (entry 3 of the bank) with damage 3, as the
/// script's `strike`. Returns the bank struck and the score.
fn strike(
    b: &mut Bonus,
    wall: i64,
    tile_type: u16,
    hp: i16,
    mode: Mode,
) -> ([Tile; TILE_CELLS], [u16; 2]) {
    let mut bank = floor(1, 4);
    bank[3] = Tile { tile_type, hp };
    let mut record = MatchRecord {
        mode,
        ..MatchRecord::default()
    };
    let disc = DiscSlot {
        damage: 3,
        ..DiscSlot::default()
    };
    bonus::wall_strike(
        b,
        holder(wall),
        &disc,
        3,
        &mut bank,
        &mut [None; COLLAPSE_SLOTS],
        &mut record,
        &mut Vec::new(),
    );
    (bank, record.score)
}

/// bonuses / "Claiming a bonus": every code, both walls, a destroyed and an
/// indestructible position, a held power replaced, the first pass and training.
#[test]
fn a_claim_gives_what_the_original_gives() {
    let records = probes("claim");
    assert_eq!(records.len(), 66);
    for r in records {
        let (k, out) = (&r["in"], &r["out"]);
        let wall = num(&k["wall"]);
        let mut b = Bonus {
            tile: 0xff,
            pos: 2,
            life: 100,
            code: num(&k["code"]) as u16,
            grown: ((opt(&k["anim"], 0x1d6dc) - 0x1d51c) / 0x40) as u8,
            ..Bonus::default()
        };
        let held = num(&k["held"]) as u16;
        b.held[holder(wall).index()] = Held {
            code: held,
            uses: if held == 0 { 0 } else { 2 },
            frames: 0,
        };
        let mode = if opt(&k["mode"], 2) == 1 {
            Mode::Training
        } else {
            Mode::Challenge
        };
        let (bank, score) = strike(
            &mut b,
            wall,
            num(&k["type"]) as u16,
            0x80 | num(&k["hp"]) as i16,
            mode,
        );
        assert_eq!(
            vec![i64::from(bank[3].tile_type), i64::from(bank[3].hp)],
            vec![num(&out["cell"][0]), num(&out["cell"][1])],
            "{r}"
        );
        assert_eq!(
            score.map(i64::from),
            [num(&out["score"][0]), num(&out["score"][1])],
            "{r}"
        );
        assert_eq!(powers(&b), want_powers(&out["powers"]), "{r}");
        assert_eq!(i64::from(b.code), num(&out["code"]), "{r}");
        assert_eq!(i64::from(b.life), num(&out["life"]), "{r}");
        assert_eq!(i64::from(b.tile), num(&out["tile"]), "{r}");
    }
}

/// bonuses / "Power duration": a damaged tile spends a use. The hit points
/// under double damage and tile breaker are group 4's.
#[test]
fn a_damaged_tile_spends_a_use() {
    let mut seen = 0;
    for r in probes("tile_hit") {
        let (k, out) = (&r["in"], &r["out"]);
        let (wall, held, hp) = (num(&k["wall"]), num(&k["held"]) as u16, num(&k["hp"]));
        // With the breaker the original damages an indestructible tile.
        if held == bonus::TILE_BREAKER && hp == i64::from(INDESTRUCTIBLE_HP) {
            continue;
        }
        let mut b = Bonus::default();
        b.held[holder(wall).index()] = Held {
            code: held,
            uses: num(&k["uses"]) as u16,
            frames: 0,
        };
        let tile_type = num(&k["type"]) as u16;
        let (bank, _) = strike(&mut b, wall, tile_type, hp as i16, Mode::Challenge);
        assert_eq!(powers(&b), want_powers(&out["powers"]), "{r}");
        if tile_type != TILE_TYPE_DESTROYED && held != bonus::DOUBLE_DAMAGE {
            assert_eq!(i64::from(bank[3].hp), num(&out["cell"][1]), "{r}");
        }
        seen += 1;
    }
    assert!(seen > 100, "{seen}");
}

/// A body strike spends a use of the thrower's power, shielded or not.
#[test]
fn a_body_strike_spends_a_use() {
    for r in probes("body_hit") {
        let k = &r["in"];
        let struck = if num(&k["struck"]) == 0 {
            PlayerId::One
        } else {
            PlayerId::Two
        };
        let thrower = 1 - struck.index();
        let mut held = [Held::default(); 2];
        for (who, code) in [(thrower, &k["attacker"]), (struck.index(), &k["defender"])] {
            let code = num(code) as u16;
            held[who] = Held {
                code,
                uses: if code == 0 { 0 } else { num(&k["uses"]) as u16 },
                frames: 0,
            };
        }
        held[thrower].spend();
        assert_eq!(
            powers(&Bonus {
                held,
                ..Bonus::default()
            }),
            want_powers(&r["out"]["powers"]),
            "{r}"
        );
    }
}

/// bonuses / "Power duration": video frames, only while the clock runs.
#[test]
fn timed_powers_count_video_frames() {
    let mut seen = 0;
    for r in probes("vbl") {
        let k = &r["in"];
        // The original skips the frame that finds the clock at 0000; no clock
        // is counted here yet.
        if num(&k["sub"]) == 0 && k["clock"].as_array().unwrap().iter().all(|d| num(d) == 0) {
            continue;
        }
        let held = Held {
            code: num(&k["code"]) as u16,
            uses: 1,
            frames: num(&k["frames"]) as u16,
        };
        let mut b = Bonus {
            held: [held; 2],
            ..Bonus::default()
        };
        b.frame_tick(num(&k["run"]) != 0);
        assert_eq!(powers(&b), want_powers(&r["out"]["powers"]), "{r}");
        seen += 1;
    }
    assert_eq!(seen, 32);
}

/// Match setup, and training's shield for both.
#[test]
fn a_match_starts_as_the_originals_setup_leaves_it() {
    for r in probes("setup") {
        let mode = match num(&r["in"]["mode"]) {
            0 => Mode::TwoPlayers,
            1 => Mode::Training,
            _ => Mode::Challenge,
        };
        let b = Bonus::new_match(mode);
        let out = &r["out"];
        assert_eq!(powers(&b), want_powers(&out["powers"]), "{r}");
        for (field, got) in [
            ("tile", u16::from(b.tile)),
            ("barrier", u16::from(b.barrier)),
            ("life", b.life),
            ("code", b.code),
            ("countdown", b.countdown),
        ] {
            assert_eq!(i64::from(got), num(&out[field]), "{r}: {field}");
        }
    }
}

/// The gate runs once per pass, after the players, and a frame's countdowns
/// once: the simulation's own loop, not just the routines.
#[test]
fn the_match_loop_rolls_and_counts_down() {
    let mut st = GameState {
        tiles: floor(1, 4),
        tiles_far: floor(1, 4),
        ..GameState::default()
    };
    st.bonus = Bonus::new_match(Mode::Challenge);
    st.match_record.clock_running = true;
    // Not 0:00, where the handler skips the powers on the time-up frame.
    st.match_record.clock = [0, 5, 0, 0];
    st.bonus.held[0] = Held {
        code: bonus::SHIELD,
        uses: 0,
        frames: 3,
    };
    for left in [19, 18, 17] {
        st.tick(Default::default());
        assert_eq!(st.bonus.countdown, left);
    }
    assert_eq!(st.bonus.held[0].code, 0, "three frames");
    // A removed object blocks the countdown for two outer iterations.
    st.bonus.tile = 2;
    for (tile, countdown) in [(1, 17), (0, 17), (0, 16)] {
        st.tick(Default::default());
        assert_eq!((st.bonus.tile, st.bonus.countdown), (tile, countdown));
    }
}

/// bonuses / "Barrier deflection": every probed crossing of `$9b3e`, with the
/// barrier at x 48, out or retracting, and absent or drawn out.
#[test]
fn the_barrier_turns_the_discs_the_original_turns() {
    let mut turned = 0;
    for r in probes("barrier_test") {
        let k = &r["in"];
        let mut b = Bonus {
            barrier: num(&k["barrier"]) as u8,
            life: num(&k["life"]) as u16,
            pos: 48,
            ..Bonus::default()
        };
        let z_before = num(&k["z"]) as i16;
        let vz = num(&k["vz"]) as i16;
        let mut disc = DiscSlot {
            world_x: num(&k["x"]) as i16,
            world_y: num(&k["y"]) as i16,
            world_z: z_before + vz,
            dir_kind: vz,
            ..DiscSlot::default()
        };
        b.deflect(&mut disc, z_before);
        let out = &r["out"];
        assert_eq!(i64::from(disc.world_z), num(&out["z"]), "{r}");
        assert_eq!(i64::from(disc.dir_kind), num(&out["vz"]), "{r}");
        assert_eq!(i64::from(b.life), num(&out["life"]), "{r}");
        turned += usize::from(disc.dir_kind != vz);
    }
    assert!(turned > 0);
}
