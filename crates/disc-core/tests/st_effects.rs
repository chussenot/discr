//! The recordings named for an effect show it (bd discr-1e1.1.2.19).
//!
//! A recipe timed in frames plays out differently when the schedule of long
//! iterations changes: its recording still replays, and proves nothing about
//! the effect it is named for. These read the recordings themselves, each
//! legacy one and its `_st` pair, and find the row and the fields that show
//! the effect. Nothing of `disc-core` runs here; the replays are `tracecheck`'s
//! gates in `mise.toml`.

use serde_json::Value;

/// Player 1's and player 2's hooks of a disc tracked by a waiting fighter
/// (`$11334`, `$cb70`), and the sign of "deeper" for each.
const TRACKED: [(u64, i64); 2] = [(0xa78e, 1), (0xa7d8, -1)];

fn rows(name: &str) -> Vec<Value> {
    let path = format!(
        "{}/../../tests/fixtures/{name}.ndjson",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{path}: {e}")))
        .collect()
}

fn num(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("not a number: {v}"))
}

fn frame(row: &Value) -> i64 {
    num(&row["frame"])
}

fn score(row: &Value) -> [i64; 2] {
    [num(&row["score"][0]), num(&row["score"][1])]
}

fn energy(row: &Value, player: usize) -> i64 {
    num(&row["player"][player]["energy"])
}

/// A disc knocked `player` down between the two rows (state 11 or 12).
fn struck(before: &Value, after: &Value, player: usize) -> bool {
    let down = |r: &Value| matches!(num(&r["player"][player]["state"]), 11 | 12);
    !down(before) && down(after)
}

/// The first pair of rows for which `test` holds, as the later row's frame.
fn first(rows: &[Value], test: impl Fn(&Value, &Value) -> bool) -> Option<i64> {
    rows.windows(2)
        .find(|w| test(&w[0], &w[1]))
        .map(|w| frame(&w[1]))
}

/// An indestructible tile (7 hit points) of `wall` (`grid` or `banks`) loses
/// hit points: only the tile breaker does that (`$9f90`, `$a282`).
fn breaks(rows: &[Value], wall: &str) -> Option<i64> {
    first(rows, |a, b| {
        let cells = |r: &Value| r[wall].as_array().expect("a wall").clone();
        cells(a)
            .iter()
            .zip(&cells(b))
            .any(|(x, y)| x[0] == y[0] && num(&x[1]) == 7 && num(&y[1]) < 7)
    })
}

/// The other fighter's point for a knock-down that costs `player` nothing: a
/// shield (`$11178`, `$c9b0`). A fighter's own disc scores nothing.
fn shielded(rows: &[Value], player: usize) -> Option<i64> {
    first(rows, |a, b| {
        struck(a, b, player)
            && energy(a, player) == energy(b, player)
            && score(b)[1 - player] == score(a)[1 - player] + 1
    })
}

/// `player` tracks a disc deeper than its own reach: long reach (`$11316`,
/// `$cb52`).
fn long_reach(rows: &[Value], player: usize) -> Option<i64> {
    let (hook, sign) = TRACKED[player];
    rows.iter()
        .find(|r| {
            let p = &r["player"][player];
            let near = num(&p["y"]) + sign * num(&p["reach"]);
            r["disc"].as_array().expect("discs").iter().any(|d| {
                d["hook"].as_u64() == Some(hook)
                    && num(&d["act"]) == 255
                    && (num(&d["wz"]) - near) * sign > 0
            })
        })
        .map(frame)
}

/// Player 2's power on the row at `at` (`$6d9a`; player 1's has no column).
fn held_by_two(rows: &[Value], at: i64) -> i64 {
    num(&rows.iter().find(|r| frame(r) == at).expect("row")["bonus_6d9a"])
}

/// Check one recording: the effect is on row `at`, and player 2 holds `code`
/// there (0: the effect is player 1's).
fn shows(name: &str, find: impl Fn(&[Value]) -> Option<i64>, at: i64, code: i64) {
    let rows = rows(name);
    assert_eq!(find(&rows), Some(at), "{name}");
    if code != 0 {
        assert_eq!(held_by_two(&rows, at), code, "{name}: player 2's power");
    }
}

#[test]
fn the_tile_breaker_breaks_an_indestructible_tile() {
    shows("power_breaker", |r| breaks(r, "grid"), 163, 3);
    shows("power_breaker_st", |r| breaks(r, "grid"), 163, 3);
    shows("power_p1_breaker", |r| breaks(r, "banks"), 529, 0);
    shows("power_p1_breaker_st", |r| breaks(r, "banks"), 526, 0);
}

#[test]
fn the_shield_takes_a_disc_for_nothing() {
    shows("power_shield", |r| shielded(r, 1), 394, 4);
    shows("power_shield_st", |r| shielded(r, 1), 351, 4);
    shows("power_p1_shield", |r| shielded(r, 0), 376, 0);
    shows("power_p1_shield_st", |r| shielded(r, 0), 424, 0);
}

#[test]
fn long_reach_tracks_a_disc_out_of_the_fighters_own_reach() {
    shows("power_reach", |r| long_reach(r, 1), 153, 5);
    shows("power_reach_st", |r| long_reach(r, 1), 153, 5);
    shows("power_p1_reach", |r| long_reach(r, 0), 392, 0);
    shows("power_p1_reach_st", |r| long_reach(r, 0), 201, 0);
}

/// A disc of damage 3 takes all of player 1's 5: plain it would leave 2.
#[test]
fn double_damage_takes_twice_the_discs_damage() {
    for (name, at) in [("double_damage", 242), ("double_damage_st", 179)] {
        let rows = rows(name);
        let pair = rows
            .windows(2)
            .find(|w| struck(&w[0], &w[1], 0) && energy(&w[0], 0) - energy(&w[1], 0) > 3)
            .unwrap_or_else(|| panic!("{name}: no doubled hit"));
        assert_eq!(
            (frame(&pair[1]), energy(&pair[0], 0), energy(&pair[1], 0)),
            (at, 5, 0),
            "{name}"
        );
        let damages = pair[0]["disc"].as_array().expect("discs");
        assert!(damages.iter().any(|d| d["dmg"] == 3), "{name}");
        assert_eq!(held_by_two(&rows, at), 1, "{name}");
    }
}

/// Player 2 scores by a body hit, then by two destroyed tiles.
#[test]
fn match_score_has_a_hit_and_two_tiles() {
    for name in ["match_score", "match_score_st"] {
        let rows = rows(name);
        let points: Vec<_> = rows
            .windows(2)
            .filter(|w| score(&w[0]) != score(&w[1]))
            .map(|w| (frame(&w[1]), struck(&w[0], &w[1], 0), score(&w[1])))
            .collect();
        assert_eq!(
            points,
            [
                (133, true, [0, 1]),
                (177, false, [0, 2]),
                (221, false, [0, 3])
            ],
            "{name}"
        );
    }
}

/// Time is up on 0-0 and play goes on until a point decides the match.
#[test]
fn a_tie_at_time_up_is_played_on() {
    for (name, point, verdict) in [
        ("match_timeup_tie", 133, 134),
        ("match_timeup_tie_st", 139, 141),
    ] {
        let rows = rows(name);
        let tied: Vec<_> = rows
            .iter()
            .filter(|r| num(&r["time_up"]) != 0 && score(r) == [0, 0])
            .collect();
        assert_eq!(frame(tied[0]), 11, "{name}");
        assert_eq!(frame(tied[tied.len() - 1]), point - 1, "{name}");
        let out = |r: &&Value| num(&r["end_flags"][0][1]) != 0;
        assert_eq!(rows.iter().find(out).map(frame), Some(verdict), "{name}");
        assert_eq!(score(rows.last().expect("rows")), [0, 1], "{name}");
    }
}

/// Player 2 claims double damage and destroys a tile of 4 hit points with one
/// disc of damage 3. The legacy `bonus_code1` is asserted in `tile.rs`.
#[test]
fn double_damage_destroys_a_full_tile_in_one_hit() {
    let rows = rows("bonus_code1_st");
    let doubled = first(&rows, |a, b| {
        num(&a["bonus_6d9a"]) == 1
            && num(&b["code_6d9e"]) < num(&a["code_6d9e"])
            && a["grid"][7] == serde_json::json!([2, 4])
            && b["grid"][7] == serde_json::json!([0, 0])
    });
    assert_eq!(doubled, Some(179));
}

/// Struck upward on the back row, player 2 goes off the floor (state 31,
/// sequence `$49ce`) and player 1 wins.
#[test]
fn a_disc_knocks_player_two_off_the_back() {
    for name in ["struck_back_p2", "struck_back_p2_st"] {
        let rows = rows(name);
        let off = first(&rows, |a, b| {
            num(&a["player"][1]["state"]) != 31
                && num(&b["player"][1]["state"]) == 31
                && energy(b, 1) < energy(a, 1)
        });
        assert_eq!(off, Some(31), "{name}");
        assert_eq!(num(&rows[31]["player"][1]["anim"]), 0x49ce, "{name}");
        assert_eq!(num(&rows.last().expect("rows")["finished"]), 2, "{name}");
    }
}
