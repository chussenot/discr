//! Which routine draws each player, and its counter (`GameState::effects`'
//! bodies, ST `$6cce`/`$6cd2` and `$6d4e`/`$6d52`), against the original over
//! every run in which a player is struck walking or falls
//! (`tests/fixtures/body_runs.ndjson`, `scripts/capture_body_runs.py`).

use std::collections::BTreeSet;
use std::path::PathBuf;

use clap::Parser;
use disc_core::effects::Hook;
use serde_json::{Value, json};

use crate::{Cli, Frame, drive, feed_disc_inputs, resync, seed_from};

const FIXTURE: &str = include_str!("../../../tests/fixtures/body_runs.ndjson");

fn hook(hook: Hook) -> &'static str {
    match hook {
        Hook::Standing => "stand",
        Hook::Silhouette => "silhouette",
        Hook::Sinking { behind_floor: true } => "behind",
        Hook::Sinking {
            behind_floor: false,
        } => "front",
    }
}

#[test]
fn every_player_is_drawn_by_the_original_s_routine() {
    check(FIXTURE, "");
}

/// The same runs under ST timing (bd discr-1e1.1.2.21).
#[test]
fn every_player_is_drawn_by_the_original_s_routine_under_st_timing() {
    check(
        include_str!("../../../tests/fixtures/body_runs_st.ndjson"),
        "_st",
    );
}

/// Replay every run of `fixture`, whose traces are `<run><suffix>.ndjson`.
fn check(fixture: &str, suffix: &str) {
    let records: Vec<Value> = fixture
        .lines()
        .map(|l| serde_json::from_str(l).expect("a record"))
        .collect();
    let runs: BTreeSet<&str> = records.iter().filter_map(|r| r["run"].as_str()).collect();
    let cli = Cli::parse_from(["tracecheck", "--skip-waived"]);
    let skip = |field: &str| cli.waiver(field).is_some();
    let mut seen = BTreeSet::new();
    for run in &runs {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../tests/fixtures/{run}{suffix}.ndjson"));
        let frames: Vec<Frame> = std::fs::read_to_string(path)
            .expect("the trace")
            .lines()
            .map(|l| serde_json::from_str(l).expect("a trace row"))
            .collect();
        let mut expected = records.iter().filter(|r| r["run"] == *run);
        let mut state = seed_from(&frames);
        for (n, row) in frames.iter().enumerate().skip(1) {
            feed_disc_inputs(&mut state, &frames[n - 1].seed());
            drive(&mut state, row, false).expect("pacing");
            resync(&mut state, &row.seed(), &skip);
            if row.outer == 0 {
                continue;
            }
            // The oracle may stop before the last iteration is presented.
            let Some(want) = expected.next() else { break };
            let got: Vec<Value> = state
                .effects
                .bodies
                .iter()
                .map(|b| {
                    seen.insert(hook(b.hook));
                    json!([hook(b.hook), b.counter])
                })
                .collect();
            assert_eq!(Value::from(got), want["bodies"], "{run} row {n}");
        }
        assert!(expected.count() <= 1, "{run}: iterations not replayed");
    }
    assert!(runs.len() > 15, "{runs:?}");
    assert_eq!(seen.len(), 4, "{seen:?}");
}
