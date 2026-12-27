//! `GameState::effects` over whole runs of the original: each trace is
//! replayed with the computed opponent and, at the end of every main-loop
//! iteration, the simulation's trails, disc sizes, wall marks, near-wall
//! and far-wall flashes and barrier cursor are compared with what the original holds
//! (`tests/fixtures/effect_runs.ndjson`, `scripts/capture_effect_runs.py`).

use std::path::PathBuf;

use disc_core::effects::{
    Ghost, IMPACT_HOLD, IMPACT_SHOWN, NEAR_HIT_SHOWN, NearHit, TILE_FLASH_PICTURES, TileFlash,
    Wall, first_picture_off,
};
use disc_core::{DISC_SLOTS, GameState, PlayerId, Tile};
use serde_json::{Value, json};

use crate::computed::Computed;
use crate::{Frame, checks, drive, feed_disc_inputs, seed_from};

const FIXTURE: &str = include_str!("../../../tests/fixtures/effect_runs.ndjson");

/// The age from which a `$722e` slot, then a `$770e` slot, is free in the
/// original. The simulation empties it at the next iteration's start.
const IMPACT_GONE: u8 = IMPACT_SHOWN + 1;
const NEAR_GONE: u8 = NEAR_HIT_SHOWN + 1;
const FAR_GONE: u8 = TILE_FLASH_PICTURES + 2;

/// Disc sizes come in depth bands of 20.
fn band(depth: i16) -> i16 {
    depth.clamp(0, 79) / 20
}

/// The model in the shape of a fixture record.
fn model(state: &GameState) -> Value {
    let effects = &state.effects;
    let occupied: Vec<usize> = (0..DISC_SLOTS)
        .filter(|&i| state.discs[i].occupied())
        .collect();
    let owner = |who| if who == PlayerId::One { 0xff } else { 0 };
    let trails: Vec<Value> = occupied
        .iter()
        .flat_map(|&slot| (0..2).map(move |age| (slot, age)))
        .filter_map(|(slot, age)| {
            let ghost = effects.trail[slot][age]?;
            Some(json!([
                slot,
                age,
                owner(ghost.owner),
                band(ghost.size_depth)
            ]))
        })
        .collect();
    let marks: Vec<Value> = effects
        .impacts
        .iter()
        .enumerate()
        .filter_map(|(slot, mark)| {
            // A mark cut off the screen is recorded once, as `-1 - picture`,
            // on the iteration that found its picture off.
            let m = mark.filter(|m| m.age < IMPACT_GONE)?;
            let age = match first_picture_off(&m) {
                Some(n) if m.age == IMPACT_HOLD * n => -1 - i64::from(n),
                Some(n) if m.age > IMPACT_HOLD * n => return None,
                _ => i64::from(m.age),
            };
            let wall = match m.wall {
                Wall::Side => "side",
                Wall::Far => "far",
                Wall::Near => "near",
            };
            Some(json!([slot, wall, m.x, m.height, m.depth, m.layer, age]))
        })
        .collect();
    let near: Vec<Value> = effects
        .near_hits
        .iter()
        .enumerate()
        .filter_map(|(slot, hit)| {
            let h = hit.filter(|h| h.age < NEAR_GONE)?;
            Some(json!([slot, h.cell, h.tile_type, h.age]))
        })
        .collect();
    let far: Vec<Value> = effects
        .tile_flashes
        .iter()
        .enumerate()
        .filter_map(|(slot, flash)| {
            let f = flash.filter(|f| f.age < FAR_GONE)?;
            Some(json!([slot, f.cell, f.age]))
        })
        .collect();
    json!({
        "sizes": effects.size_depth.map(band),
        "discs": occupied.iter().map(|&i| 1_u32 << i).sum::<u32>(),
        "trails": trails,
        "marks": marks,
        "near": near,
        "far": far,
        // `$6e18` names the entry the next draw shows, of a list of 32.
        "bar": [state.bonus.barrier, (effects.barrier_draws % 32) as u8],
    })
}

/// Replay the trace of `run` and compare every iteration. Returns how many
/// iterations had a trail, a mark, a near flash, a barrier and a far flash.
fn check(run: &str, trace: &str) -> [usize; 5] {
    check_against(FIXTURE, run, trace)
}

/// As [`check`], against the records of `fixture`.
fn check_against(fixture: &str, run: &str, trace: &str) -> [usize; 5] {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../tests/fixtures/{trace}"));
    let text = std::fs::read_to_string(&path).expect("the trace");
    let frames: Vec<Frame> = text
        .lines()
        .map(|l| serde_json::from_str(l).expect("a trace row"))
        .collect();
    let records: Vec<Value> = fixture
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).expect("a record"))
        .filter(|r| r["run"] == run)
        .collect();
    let (start, records) = records.split_first().expect("records");
    assert_eq!(start["kind"], "start", "{run}");

    let mut state = seed_from(&frames);
    Computed::load(&path, &text)
        .expect("mode loads")
        .seed(&mut state);
    // What the seed's discs were last drawn at; a band stands for its depth.
    for (slot, band) in start["sizes"].as_array().expect("sizes").iter().enumerate() {
        state.effects.size_depth[slot] = band.as_i64().expect("a band") as i16 * 20;
    }

    for trail in start["trails"].as_array().expect("trails") {
        let slot = trail[0].as_u64().expect("a slot") as usize;
        // Where it was is not compared; its size is taken again as it ages.
        state.effects.trail[slot][0] = Some(Ghost {
            x: 0,
            height: 0,
            depth: 0,
            owner: if trail[1] == 0 {
                PlayerId::Two
            } else {
                PlayerId::One
            },
            size_depth: 0,
        });
    }

    for hit in start["near"].as_array().expect("near") {
        let n = |i: usize| hit[i].as_u64().expect("a number");
        state.effects.near_hits[n(0) as usize] = Some(NearHit {
            cell: n(1) as u8,
            tile_type: n(2) as u16,
            age: n(3) as u8,
        });
    }

    for flash in start["far"].as_array().expect("far") {
        let n = |i: usize| flash[i].as_u64().expect("a number") as u8;
        // Which tile it was is not compared.
        state.effects.tile_flashes[usize::from(n(0))] = Some(TileFlash {
            cell: n(1),
            before: Tile::default(),
            after: Tile::default(),
            age: n(2),
        });
    }

    let mut expected = records.iter();
    let mut seen = [0; 5];
    let mut cut = 0;
    // The barrier's cursor keeps its value while no barrier is out.
    for (n, row) in frames.iter().enumerate().skip(1) {
        feed_disc_inputs(&mut state, &frames[n - 1].seed());
        drive(&mut state, row, false).expect("pacing");
        if row.outer == 0 {
            continue;
        }
        // The oracle may stop before the last iteration is presented.
        let Some(want) = expected.next() else {
            assert!(n + 2 >= frames.len(), "{run} row {n}: no record");
            break;
        };
        // A slow iteration reaches its end frames after it started.
        let at = want["frame"].as_u64().expect("a frame") as usize;
        assert!(
            (n - 1..n + 2).contains(&at),
            "{run} row {n}: iterations out of step, {at}"
        );
        cut += want["marks"]
            .as_array()
            .expect("marks")
            .iter()
            .filter(|m| m[6].as_i64().expect("an age") < 0)
            .count();
        let got = model(&state);
        for field in ["discs", "sizes", "trails", "marks", "near", "far", "bar"] {
            if field == "bar" && state.bonus.barrier == 0 {
                assert_eq!(want["bar"][0], 0, "{run} row {n} barrier");
                continue;
            }
            assert_eq!(got[field], want[field], "{run} row {n} {field}");
        }
        for (count, field) in seen.iter_mut().zip(["trails", "marks", "near"]) {
            *count += usize::from(want[field].as_array().is_some_and(|a| !a.is_empty()));
        }
        seen[3] += usize::from(want["bar"][0] != 0);
        seen[4] += usize::from(want["far"].as_array().is_some_and(|a| !a.is_empty()));
    }
    assert_eq!(expected.count(), 0, "{run}: iterations not replayed");
    println!("{run}: {cut} marks cut short off the screen");
    seen
}

#[test]
fn the_effects_of_the_idle_match_are_the_original_s() {
    let [trails, marks, near, barrier, far] = check("idle", "match_idle.ndjson");
    assert!(trails > 100 && marks > 100 && near > 0 && barrier > 0);
    println!("idle far {far}");
}

#[test]
fn the_barrier_s_cursor_is_the_original_s() {
    let [.., barrier, _] = check("barrier", "barrier_match.ndjson");
    assert!(barrier > 30, "{barrier}");
}

#[test]
fn the_effects_of_a_rally_are_the_original_s() {
    let [trails, marks, near, _, far] = check("rally", "rally.ndjson");
    assert!(trails > 50 && marks > 50 && near > 0);
    println!("rally far {far}");
}

/// Player 1 walks into both side walls.
#[test]
fn the_marks_of_a_walking_player_are_the_original_s() {
    let [trails, marks, ..] = check("walk", "effects_walk.ndjson");
    assert!(trails > 50 && marks > 30);
}

/// Far tiles that stand after a hit, one of them indestructible.
#[test]
fn the_flashes_of_the_far_tiles_are_the_original_s() {
    let [.., far] = check("flash", "effects_flash.ndjson");
    assert!(far > 10, "{far}");
}

/// Seven marks with six slots, one of them cut off the screen: the seventh
/// takes the slot the cut one freed.
#[test]
fn a_mark_cut_off_the_screen_frees_its_slot() {
    let [_, marks, ..] = check("cut", "effects_cut.ndjson");
    assert!(marks > 20, "{marks}");
}

/// The same run's compared values, every row: player 1's animation cursor moves
/// in a pass of a two-frame iteration just after row 0, and the hold the seed
/// infers from that decides the hit box at row 27.
#[test]
fn the_cut_run_replays_through_the_two_frame_iteration_after_its_seed() {
    let text = include_str!("../../../tests/fixtures/effects_cut.ndjson");
    let frames: Vec<Frame> = text
        .lines()
        .map(|l| serde_json::from_str(l).expect("fixture line"))
        .collect();
    let mut state = seed_from(&frames);
    for w in frames.windows(2) {
        feed_disc_inputs(&mut state, &w[0].seed());
        drive(&mut state, &w[1], false).expect("pacing");
        for c in checks(&w[1], &state) {
            assert_eq!(c.got, c.expected, "frame {}: {}", w[1].frame, c.field);
        }
    }
}

/// The six runs under ST timing (bd discr-1e1.1.2.21): the same programmes and
/// pokes, each still showing what it is for.
#[test]
fn the_effects_under_st_timing_are_the_original_s() {
    const ST: &str = include_str!("../../../tests/fixtures/effect_runs_st.ndjson");
    let run = |name, trace| check_against(ST, name, trace);
    // This idle match ends at row 632 and has no barrier; the barrier's run
    // is the next one.
    let [trails, marks, near, ..] = run("idle", "match_idle_st.ndjson");
    assert!(trails > 100 && marks > 30 && near > 0);
    let [.., barrier, _] = run("barrier", "barrier_match_st.ndjson");
    assert!(barrier > 30, "{barrier}");
    let [trails, marks, near, ..] = run("rally", "rally_st.ndjson");
    assert!(trails > 50 && marks > 50 && near > 0);
    let [trails, marks, ..] = run("walk", "effects_walk_st.ndjson");
    assert!(trails > 50 && marks > 30);
    let [.., far] = run("flash", "effects_flash_st.ndjson");
    assert!(far > 10, "{far}");
    let [_, marks, ..] = run("cut", "effects_cut_st.ndjson");
    assert!(marks > 20, "{marks}");
}
