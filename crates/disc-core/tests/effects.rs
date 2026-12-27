//! `disc_core::effects` against the original:
//! `tests/fixtures/effect_frames.ndjson`
//! (`scripts/capture_effect_frames.py`; its provenance is next to it).

use disc_core::bonus::Bonus;
use disc_core::effects::{Effects, IMPACT_SHOWN, NEAR_HIT_SHOWN, Strike, Wall, side_bump};
use disc_core::{DiscSlot, MatchRecord, Player, PlayerId, TILE_CELLS, Tile, disc};
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../tests/fixtures/effect_frames.ndjson");

fn records(kind: &str) -> Vec<Value> {
    FIXTURE
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).expect("a record"))
        .filter(|r| r["kind"] == kind)
        .collect()
}

fn unhex(v: &Value) -> Vec<u8> {
    let text = v.as_str().expect("hex");
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).expect("hex"))
        .collect()
}

fn word(bytes: &[u8], at: usize) -> i16 {
    i16::from_be_bytes([bytes[at], bytes[at + 1]])
}

fn bank(bytes: &[u8]) -> [Tile; TILE_CELLS] {
    std::array::from_fn(|i| Tile {
        tile_type: word(bytes, 8 * i) as u16,
        hp: word(bytes, 8 * i + 2),
    })
}

fn wall(name: &str) -> Wall {
    match name {
        "side" => Wall::Side,
        "far" => Wall::Far,
        "near" => Wall::Near,
        other => panic!("no wall {other}"),
    }
}

fn number(v: &Value) -> i64 {
    v.as_i64().expect("a number")
}

/// One pass of a disc against a wall leaves the mark and the flash the
/// original's does, at its depth.
#[test]
fn a_strike_is_the_original_s() {
    let strikes = records("strike");
    let mut seen = [0; 4];
    for r in &strikes {
        let b = unhex(&r["disc"]);
        let mut disc = DiscSlot {
            world_x: word(&b, 0),
            world_y: word(&b, 2),
            world_z: word(&b, 4),
            vel_x: word(&b, 6),
            vel_y: word(&b, 8),
            dir_kind: word(&b, 0xA),
            active: b[0x10],
            aim: if b[0x11] != 0 {
                PlayerId::One
            } else {
                PlayerId::Two
            },
            damage: word(&b, 0x16),
            ..DiscSlot::default()
        };
        // Nobody stands in the way of these.
        let mut players = [Player::default(); 2];
        for p in &mut players {
            p.world_x = 5000;
        }
        let strike = disc::step(
            &mut disc,
            number(&r["slot"]) as usize,
            &mut players,
            &mut bank(&unhex(&r["tiles_near"])),
            &mut Default::default(),
            &mut bank(&unhex(&r["tiles_far"])),
            &mut Default::default(),
            &mut MatchRecord::default(),
            &mut Bonus::default(),
            &mut Vec::new(),
        );
        let mark = r["mark"]
            .as_array()
            .map(|m| (wall(m[0].as_str().unwrap()), number(&m[1]) as i16));
        assert_eq!(strike.mark, mark, "{r}");
        if let Some((w, _)) = mark {
            let at = [disc.world_x, disc.world_y, disc.world_z].map(i64::from);
            assert_eq!(serde_json::json!(at), r["at"], "{r}");
            seen[w as usize] += 1;
        }
        let near = r["near"]
            .as_array()
            .map(|n| (number(&n[0]) as u8, number(&n[1]) as u16));
        assert_eq!(strike.near_hit, near, "{r}");
        seen[3] += u32::from(near.is_some());
    }
    assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
}

/// Which slot a mark or a flash takes, how long it is drawn and when its slot
/// is free again, iteration by iteration.
#[test]
fn the_slots_live_as_long_as_the_original_s() {
    let (mut run, mut effects) = (String::new(), Effects::default());
    let (mut born, mut near_born) = ([None; 6], [None; 4]);
    let (mut marks, mut hits) = (0, 0);
    // The records do not say where each mark was made: one the screen holds
    // on every wall, since a mark cut off it frees its slot early
    // (`effects::first_picture_off`).
    let on_screen = DiscSlot {
        world_x: 76,
        world_z: 40,
        ..DiscSlot::default()
    };
    for r in records("slots") {
        let name = r["name"].as_str().unwrap();
        let iteration = number(&r["iteration"]);
        if run != name {
            run = name.into();
            effects = Effects::default();
            born = [None; 6];
            near_born = [None; 4];
        }
        effects.age();
        let at = format!("{name} {iteration}");
        let listed = r["marks"].as_array().unwrap();
        for m in listed {
            let (slot, made) = (number(&m[0]) as usize, number(&m[2]));
            if made == iteration {
                born[slot] = Some(made);
                let strike = Strike {
                    mark: Some((wall(m[1].as_str().unwrap()), 1)),
                    near_hit: None,
                    tile: None,
                };
                effects.strike(strike, &on_screen);
                marks += 1;
            }
        }
        for m in r["near"].as_array().unwrap() {
            let slot = number(&m[0]) as usize;
            if near_born[slot].is_none_or(|b| iteration - b > 5) {
                near_born[slot] = Some(iteration);
                let strike = Strike {
                    mark: None,
                    near_hit: Some((1, 1)),
                    tile: None,
                };
                effects.strike(strike, &DiscSlot::default());
                hits += 1;
            }
        }
        for slot in 0..6 {
            let age = born[slot].map(|b| (iteration - b) as u8);
            let record = listed.iter().find(|m| number(&m[0]) as usize == slot);
            // +$0a: $ff while the list lasts, then counted down.
            let busy = record.map(|m| number(&m[3]));
            let want = match age {
                Some(age) if age < IMPACT_SHOWN - 1 => Some(0xFF),
                Some(age) if age <= IMPACT_SHOWN => Some(i64::from(IMPACT_SHOWN + 1 - age)),
                _ => None,
            };
            assert_eq!(busy, want, "{at} mark {slot}");
            let model = effects.impacts[slot].map(|i| i.age);
            if let Some(age) = age.filter(|_| busy.is_some()) {
                assert_eq!(model, Some(age), "{at} mark {slot}");
            }
        }
        let near = r["near"].as_array().unwrap();
        for slot in 0..4 {
            let record = near.iter().find(|m| number(&m[0]) as usize == slot);
            let model = effects.near_hits[slot].map(|h| h.age);
            if let Some(record) = record {
                let age = (iteration - near_born[slot].unwrap()) as u8;
                assert_eq!(model, Some(age), "{at} near {slot}");
                // The list's next picture; it stops at the terminator.
                let next = i64::from(age.min(NEAR_HIT_SHOWN - 2)) + 1;
                assert_eq!(number(&record[3]), 0x5EFC + 4 * next, "{at}");
            }
        }
    }
    assert!(marks >= 10 && hits > 0, "{marks} {hits}");
}

/// A player at a side wall leaves a mark on the pass the original does: the
/// recorded players of consecutive iterations.
#[test]
fn a_player_bumps_a_wall_when_the_original_marks_it() {
    let player = |block: &[u8], who: usize| Player {
        world_x: word(block, 0x80 * who + 2),
        state_index: block[0x80 * who + 0xE],
        ..Player::default()
    };
    let (mut before, mut bumps): (Option<(String, Vec<u8>, usize)>, _) = (None, 0);
    for r in records("frame") {
        let name = r["name"].as_str().unwrap();
        let Some((run, n)) = name.rsplit_once('_') else {
            continue;
        };
        if run != "walk" && run != "depth" {
            continue;
        }
        let n: usize = n.parse().unwrap();
        let block = unhex(&r["players"]);
        // A side mark that is newly made: its count has not moved.
        let fresh = r["marks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m[0] == "side" && number(&m[8]) == 0 && number(&m[9]) == 1);
        if let Some((last_run, last, at)) = &before
            && *last_run == run
            && n == at + 1
        {
            let bumped = side_bump(&player(last, 0), &player(&block, 0));
            assert_eq!(bumped.is_some(), fresh, "{name}");
            bumps += u32::from(bumped.is_some());
        }
        before = Some((run.into(), block, n));
    }
    assert!(bumps > 0);
}
