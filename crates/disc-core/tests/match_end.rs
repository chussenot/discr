//! The clock, time-up and the end of a match against the original's own code
//! (`tests/fixtures/match_{clock,end}.ndjson`). Whole runs are replayed by
//! `tracecheck` from `match_timeup_*` and `match_keys`.

use disc_core::match_setup::{MatchConfig, MatchRecord, Mode};
use disc_core::{GameState, Input, Outcome, PlayerId};
use serde_json::Value;

fn fixture(name: &str) -> Vec<Value> {
    let path = format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{path}: {e}")))
        .collect()
}

fn num(v: &Value) -> u64 {
    v.as_u64().unwrap_or_else(|| panic!("not a number: {v}"))
}

fn digits(v: &Value) -> [u8; 4] {
    std::array::from_fn(|i| num(&v[i]) as u8)
}

fn record(clock: [u8; 4], sub: u8, running: bool) -> MatchRecord {
    MatchRecord {
        clock,
        clock_sub: sub,
        clock_running: running,
        ..MatchRecord::default()
    }
}

/// `$81dc` called once on a chosen clock.
#[test]
fn one_frame_of_the_clock_matches_the_handler() {
    let mut seen = 0;
    for r in fixture("match_clock.ndjson") {
        if r["kind"] != "tick" {
            continue;
        }
        let (i, o) = (&r["in"], &r["out"]);
        let mut got = record(
            digits(&i["clock"]),
            num(&i["sub"]) as u8,
            num(&i["run"]) != 0,
        );
        got.clock_tick();
        assert_eq!(
            (got.clock, u64::from(got.clock_sub), got.time_up),
            (digits(&o["clock"]), num(&o["sub"]), num(&o["time_up"]) != 0),
            "{r}"
        );
        seen += 1;
    }
    assert_eq!(seen, 42);
}

/// And in a loop until it reports time-up: `50 * (seconds + 1)` frames.
#[test]
fn time_is_up_after_the_frames_the_handler_counts() {
    let mut seen = 0;
    for r in fixture("match_clock.ndjson") {
        if r["kind"] != "countdown" {
            continue;
        }
        let mut got = record(digits(&r["clock"]), num(&r["sub"]) as u8, true);
        let mut frames = 0;
        while !got.time_up {
            got.clock_tick();
            frames += 1;
        }
        assert_eq!(frames, num(&r["vbls_to_time_up"]), "{r}");
        seen += 1;
    }
    assert_eq!(seen, 4);
}

/// `$9746`-`$97e2` on chosen states. Mode 3 has no variant and behaves as a
/// challenge match here. Escape's clearing of the mode byte is not mirrored.
#[test]
fn the_end_block_leaves_and_flags_as_the_original_does() {
    let mut seen = 0;
    for r in fixture("match_end.ndjson") {
        if r["kind"] != "block" {
            continue;
        }
        let (i, o) = (&r["in"], &r["out"]);
        let mut st = GameState {
            finished: num(&i["finished"]) as u8,
            ..GameState::default()
        };
        st.match_record = MatchRecord {
            mode: match num(&i["mode"]) {
                0 => Mode::TwoPlayers,
                1 => Mode::Training,
                _ => Mode::Challenge,
            },
            score: [num(&i["score"][0]) as u16, num(&i["score"][1]) as u16],
            time_up: num(&i["time_up"]) != 0,
            in_match: true,
            ..MatchRecord::default()
        };
        if num(&i["key"]) == 1 {
            st.abandon();
        }
        // No passes: only the loop's end test, then what closes an iteration.
        st.tick_frame(&[], 1);

        let flags = |n: usize| (st.players[n].down, st.players[n].round_over);
        let want = |v: &Value| (num(&v[0]) != 0, num(&v[1]) != 0);
        assert_eq!(st.result().is_some(), o["leaves"] == true, "{r}");
        assert_eq!(flags(0), want(&o["p1_flags"]), "{r}");
        assert_eq!(flags(1), want(&o["p2_flags"]), "{r}");
        assert_eq!(
            st.result() == Some(Outcome::Abandoned),
            num(&o["abandoned"]) != 0,
            "{r}"
        );
        seen += 1;
    }
    assert_eq!(seen, 45);
}

/// The run with `P` at frames 100 and 300: the clock's digits at every row the
/// recording keeps. The pause holds it for 199 frames.
#[test]
fn a_pause_holds_the_clock() {
    let records = fixture("match_end.ndjson");
    let run = records
        .iter()
        .find(|r| r["name"] == "pause")
        .expect("the pause run");
    let events = run["events"].as_array().expect("events");
    // The seed as it is: row 0 of the idle match.
    let mut st = GameState {
        match_record: record([0, 4, 5, 8], 27, true),
        ..GameState::default()
    };
    let mut row = 0;
    for event in events {
        while row < num(&event["frame"]) {
            row += 1;
            // As the loop sees the key: from the tick that produces row 102
            // to the one that produces row 300.
            st.set_paused((102..=300).contains(&row));
            st.tick([Input::default(); 2]);
        }
        assert_eq!(
            (st.match_record.clock, st.match_record.clock_running),
            (digits(&event["clock"]), num(&event["clock_run"]) != 0),
            "row {row}"
        );
        // Past here the recorded match ends, which this state does not play.
        if num(&event["finished"]) == 2 {
            break;
        }
    }
    assert!(row >= 625, "stopped at {row}");
}

/// A match from setup: the clock runs out, player 2 is ahead on points, both
/// sequences play and the state stops.
#[test]
fn a_timed_out_match_ends_with_a_winner_and_stops() {
    let mut st = GameState::new_match(MatchConfig::new(Mode::TwoPlayers, 1), 0);
    st.match_record.clock = [0, 0, 0, 2];
    st.match_record.score[1] = 1;
    let mut frames = 0;
    while st.result().is_none() {
        st.tick([Input::default(); 2]);
        frames += 1;
        assert!(frames < 2000, "no result");
    }
    assert!(st.match_record.time_up);
    assert_eq!(st.result(), Some(Outcome::Winner(PlayerId::Two)));
    assert_eq!(st.finished, 2);
    let mut later = st.clone();
    later.tick([Input::default(); 2]);
    later.frame = st.frame;
    assert_eq!(later, st);
}

/// Escape credits nobody.
#[test]
fn an_abandoned_match_has_no_winner() {
    let mut st = GameState::new_match(MatchConfig::new(Mode::Challenge, 1), 0);
    st.tick([Input::default(); 2]);
    st.abandon();
    st.tick([Input::default(); 2]);
    assert_eq!(st.result(), Some(Outcome::Abandoned));
    assert!(!st.match_record.clock_running);
}
