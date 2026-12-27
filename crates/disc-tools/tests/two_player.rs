//! `tracecheck` on the two-player recordings, `tests/fixtures/input_latch_*`
//! (see `tests/fixtures/input_latch.provenance.md`).

use std::path::Path;
use std::process::Command;

fn replay(fixture: &str, flags: &[&str]) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures")
        .join(format!("{fixture}.ndjson"));
    let run = Command::new(env!("CARGO_BIN_EXE_tracecheck"))
        .arg(path)
        .args(flags)
        .output()
        .expect("tracecheck runs");
    assert!(
        run.status.success(),
        "{fixture} {flags:?}\n{}",
        String::from_utf8_lossy(&run.stdout)
    );
}

/// Player 2 is a human: the replay takes their stick from `pass_joy2`, port 0.
/// Driven from `$6da1` instead, they entered the turn (state 20) on frame 30,
/// one frame before the original.
#[test]
fn player_two_plays_from_the_second_joystick() {
    for fixture in ["input_latch_ports", "input_latch_disc"] {
        replay(fixture, &[]);
    }
}

/// The recorded byte has fire already cleared. `--latch` takes it back: the
/// reports go into a [`disc_core::FireLatch`] and the simulation has to clear
/// fire on the same passes as the original, or the latch column differs.
#[test]
fn the_latch_recordings_replay_with_fire_left_to_the_simulation() {
    for fixture in [
        "input_latch_walk",
        "input_latch_depth",
        "input_latch_disc",
        "input_latch_ports",
        "input_latch_swapped",
        "input_latch_busy",
    ] {
        replay(fixture, &["--latch"]);
        replay(fixture, &[]);
    }
}
