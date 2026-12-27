//! `tests/fixtures/carried_renderer.ndjson` (`scripts/carried_probes.py`,
//! oracle): the original's set-up leaves `$7718`, `$7738` and `$76d6` as the
//! match before left them, and so does the next match here.

use disc_core::match_setup::Mode;
use disc_core::{GameState, MatchConfig};

const CASES: &str = include_str!("../../../tests/fixtures/carried_renderer.ndjson");

/// Whether each of the three longs of `key` is non-zero.
fn drawn(line: &str, key: &str) -> [bool; 3] {
    let at = line.split(&format!("\"{key}\":{{")).nth(1).expect(key);
    ["7718", "7738", "76d6"].map(|address| {
        let value = at
            .split(&format!("\"{address}\":\""))
            .nth(1)
            .expect(address);
        &value[..8] != "00000000"
    })
}

#[test]
fn set_up_keeps_what_the_opponent_reads_of_the_pictures() {
    let mut kept = 0;
    for line in CASES.lines() {
        let mode = match line.split("\"mode\":").nth(1).and_then(|r| r.get(..1)) {
            Some("0") => Mode::TwoPlayers,
            Some("1") => Mode::Training,
            _ => Mode::Challenge,
        };
        let config = MatchConfig::new(
            mode,
            if line.contains("\"opponent\":15") {
                15
            } else {
                1
            },
        );
        let mut before = GameState::new_match(config, 0);
        [
            before.effects.near_address_set,
            before.effects.near_third_used,
            before.effects.flash_fourth_used,
        ] = drawn(line, "before");
        let next = GameState::new_match_after(config, 1, &before.carried());
        let effects = &next.effects;
        assert_eq!(
            [
                effects.near_address_set,
                effects.near_third_used,
                effects.flash_fourth_used,
            ],
            drawn(line, "after"),
            "{line}"
        );
        kept += usize::from(drawn(line, "after") == [true; 3]);
    }
    assert_eq!((CASES.lines().count(), kept), (12, 6));
}
