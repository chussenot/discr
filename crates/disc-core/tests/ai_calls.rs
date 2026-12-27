//! Replays recorded calls of the original `$d2cc` against [`Ai::p2_policy`].
//!
//! Each record is one complete call -- the state it read, and everything it
//! left behind -- minted by `scripts/ai_calls.py` from the ST code running
//! under the oracle, over all 18 rule tables. The comparison is on the whole
//! result: output byte, latch, priority, remaining plan, watched disc, PRNG.
//!
//! `AI_CALLS=<path>` replays a different (larger) file than the fixture.

use disc_core::ai::{Ai, Latch, PLAN_LEN, Step, Surroundings};
use disc_core::{DiscSlot, GameState, Player, PlayerId, Tile};
use serde::Deserialize;

/// One disc slot as recorded: the words the AI reads, then two bytes.
type DiscRow = (i16, i16, i16, i16, i16, i16, u8, u8);

#[derive(Deserialize)]
struct Snap {
    id: u32,
    prio: u16,
    cur: usize,
    disc: u32,
    rng: u8,
    plan: String,
}

#[derive(Deserialize)]
struct Record {
    table: u8,
    stride: u8,
    p1: (i16, i16, u16),
    p2: (i16, i16, u16, u8),
    #[serde(rename = "box")]
    hit_box: [i16; 4],
    throw: i16,
    out: i16,
    cap: i16,
    bonus: i16,
    bonus_up: u8,
    bonus_cell: i16,
    hp: Vec<i16>,
    discs: Vec<DiscRow>,
    /// `$7718` and `$7738` not zero.
    #[serde(default)]
    near: (bool, bool),
    /// `$76d8` not zero: the fourth tile flash slot has been used.
    #[serde(default)]
    flash3: bool,
    /// Draws `$da0e` made when a VBL had to end its loop, else 0.
    #[serde(default)]
    spin: u32,
    /// Draws the call made before a VBL landed in it, where the recipe says
    /// (`ai_spins_st.ndjson`).
    #[serde(default)]
    vbl_after: Option<u32>,
    #[serde(rename = "in")]
    before: Snap,
    ai: u8,
    after: Snap,
}

/// The steps from the cursor on, up to and including the one that ends or
/// never advances. What lies past that in `$6dac` is stale.
fn plan(s: &Snap) -> Vec<Step> {
    let b: Vec<u8> = (0..s.plan.len() / 2)
        .map(|i| u8::from_str_radix(&s.plan[2 * i..2 * i + 2], 16).unwrap())
        .collect();
    let word = |a: usize| u16::from_be_bytes([b[a], b[a + 1]]);
    let mut steps = Vec::new();
    let mut a = s.cur;
    loop {
        let (x, y) = (word(a + 4) as i16, word(a + 6) as i16);
        let step = match (u32::from(word(a)) << 16) | u32::from(word(a + 2)) {
            0 => Step::End,
            0xe30a => Step::Walk(x, y),
            0xe37a => Step::Through(x, y),
            0xe2ac => Step::Stroke(b[a + 4]),
            0xe2b2 => Step::Wait,
            0xe2b4 => Step::Hold(b[a + 4], word(a + 6)),
            other => panic!("unknown step routine ${other:x}"),
        };
        steps.push(step);
        if matches!(step, Step::End | Step::Stroke(_) | Step::Wait) {
            return steps;
        }
        a += 8;
    }
}

fn latch(s: &Snap) -> Option<(Latch, u8)> {
    let id = match s.id {
        0 => return None,
        0xe222 => Latch::Strike,
        0xe244 => Latch::Shadow,
        0xe274 => Latch::Throw,
        0xe290 => Latch::Move,
        other => panic!("unknown identity ${other:x}"),
    };
    Some((id, s.prio as u8))
}

fn slot(s: &Snap) -> Option<usize> {
    (s.disc != 0).then(|| (s.disc as usize - 0x6e3e) / 0x42)
}

/// What is comparable: with nothing latched the plan is dead memory.
type Outcome = (u8, u8, Option<(Latch, u8)>, Vec<Step>, Option<usize>);

fn expected(r: &Record) -> Outcome {
    let l = latch(&r.after);
    let steps = if l.is_some() { plan(&r.after) } else { vec![] };
    (r.ai, r.after.rng, l, steps, slot(&r.after))
}

fn replay(r: &Record) -> Outcome {
    let mut ai = Ai::new(r.table);
    ai.latch = latch(&r.before);
    ai.watched = slot(&r.before);
    if ai.latch.is_some() {
        let steps = plan(&r.before);
        assert!(steps.len() <= PLAN_LEN);
        ai.plan[..steps.len()].copy_from_slice(&steps);
    }

    let mut st = GameState::default();
    st.effects.near_address_set = r.near.0;
    st.effects.near_third_used = r.near.1;
    st.effects.flash_fourth_used = r.flash3;
    st.players[PlayerId::One.index()] = Player {
        world_x: r.p1.0,
        world_y: r.p1.1,
        grid_cell: r.p1.2,
        ..Player::default()
    };
    st.players[PlayerId::Two.index()] = Player {
        world_x: r.p2.0,
        world_y: r.p2.1,
        grid_cell: r.p2.2,
        state_index: r.p2.3,
        hit_box: r.hit_box,
        throw_dir_kind: r.throw,
        discs_out: r.out,
        disc_cap: r.cap,
        ..Player::default()
    };
    let tile = |&hp: &i16| Tile { tile_type: 1, hp };
    for (t, hp) in st.tiles_far.iter_mut().zip(&r.hp) {
        *t = tile(hp);
    }
    for (t, hp) in st.tiles.iter_mut().skip(1).zip(&r.hp[17..]) {
        *t = tile(hp);
    }
    for (d, &(x, y, z, vx, vy, dk, active, own)) in st.discs.iter_mut().zip(&r.discs) {
        *d = DiscSlot {
            world_x: x,
            world_y: y,
            world_z: z,
            vel_x: vx,
            vel_y: vy,
            dir_kind: dk,
            active,
            aim: if own == 0 {
                PlayerId::Two
            } else {
                PlayerId::One
            },
            ..DiscSlot::default()
        };
    }
    let mut env = Surroundings {
        vbl_after: r.vbl_after,
        vbl_inside: false,
        vbl_sample: None,
        spun: false,
        rng: r.before.rng,
        stride: r.stride,
        bonus_code: r.bonus,
        bonus_cell: (r.bonus_up != 0).then_some(r.bonus_cell),
    };
    let out = ai.p2_policy(&st, &mut env);
    let steps = if ai.latch.is_some() {
        let rest = &ai.plan[ai.at..];
        let last = rest
            .iter()
            .position(|s| matches!(s, Step::End | Step::Stroke(_) | Step::Wait));
        rest[..=last.unwrap()].to_vec()
    } else {
        vec![]
    };
    (out, env.rng, ai.latch, steps, ai.watched)
}

#[test]
fn every_recorded_call_is_reproduced() {
    let path = std::env::var("AI_CALLS").unwrap_or_else(|_| {
        format!(
            "{}/../../tests/fixtures/ai_calls.ndjson",
            env!("CARGO_MANIFEST_DIR")
        )
    });
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut total = [0usize; 19];
    let mut wrong = 0;
    let mut spins = 0;
    for (n, line) in text.lines().enumerate() {
        let r: Record = serde_json::from_str(line).unwrap_or_else(|e| panic!("line {n}: {e}"));
        total[usize::from(r.table)] += 1;
        let (mut want, mut got) = (expected(&r), replay(&r));
        // How far the generator ran before the VBL is CPU time
        // (`ai.rs` `throw_blind`): where the record does not say, only its low
        // nibble is comparable.
        if r.spin > 0 {
            spins += 1;
            if r.vbl_after.is_none() {
                want.1 &= 0x0f;
                got.1 &= 0x0f;
            }
        }
        if want != got {
            wrong += 1;
            if wrong <= 12 {
                println!(
                    "line {} table {} latch {:x}/{}\n  st   {want:x?}\n  rust {got:x?}",
                    n + 1,
                    r.table,
                    r.before.id,
                    r.before.prio
                );
            }
        }
    }
    let calls: usize = total.iter().sum();
    println!(
        "{} of {calls} calls reproduced; per table {:?}",
        calls - wrong,
        &total[1..]
    );
    assert!(total[1..].iter().all(|&n| n > 0), "a table has no records");
    println!("{spins} of them spun in $da0e");
    assert_eq!(wrong, 0);
}

/// `ai_spins_st.ndjson`: calls in play under ST timing whose `$da0e` loop a VBL
/// had to end. Given the draws before it, the whole generator follows, not the
/// low nibble alone.
#[test]
fn a_spun_blind_throw_is_reproduced_from_where_the_vbl_landed() {
    let text = include_str!("../../../tests/fixtures/ai_spins_st.ndjson");
    let mut seen = 0;
    for (n, line) in text.lines().enumerate() {
        let r: Record = serde_json::from_str(line).expect("a record");
        let draws = r.vbl_after.expect("the draws before the VBL");
        assert!(draws > 900 && r.spin > 900, "line {}", n + 1);
        assert_eq!(replay(&r), expected(&r), "line {}", n + 1);
        seen += 1;
    }
    assert!(seen >= 30, "{seen}");
}

/// `ai_calls_flash.ndjson`: pairs of calls with a disc at x = 9, alike but for
/// whether the fourth tile flash slot has ever been used, which the walk to
/// cell 47's centre reads at `$76d8`.
#[test]
fn the_fourth_flash_slot_is_read_as_the_original_reads_it() {
    let text = include_str!("../../../tests/fixtures/ai_calls_flash.ndjson");
    let records: Vec<Record> = text
        .lines()
        .map(|line| serde_json::from_str(line).expect("a record"))
        .collect();
    for (n, r) in records.iter().enumerate() {
        assert_eq!(replay(r), expected(r), "line {}", n + 1);
    }
    let differ = records
        .chunks(2)
        .filter(|pair| !pair[0].flash3 && pair[1].flash3 && pair[0].ai != pair[1].ai)
        .count();
    assert!(differ > 20, "{differ}");
}
