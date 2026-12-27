//! Player 1's throws, catches and running throws under ST timing:
//! `tests/fixtures/p1_{throw,catch,run}_st.ndjson` (see `p1_st.provenance.md`).
//! The counterparts of `p1_throw.rs`, `p1_catch.rs` and `p1_run.rs`. The
//! events listed are read off the recording's rows.

mod p1_common;

use disc_core::disc::ACTIVE_LIVE;
use p1_common::Row;

/// The disc player 1 let go of between the two rows.
fn thrown(prev: &Row, row: &Row) -> (i16, i16) {
    let new = prev
        .disc
        .iter()
        .zip(&row.disc)
        .find(|(a, b)| b.own != 0 && b.act != 0 && (a.act == 0 || a.own == 0))
        .expect("the disc just thrown")
        .1;
    (new.vx, new.vy)
}

#[test]
fn player_one_throws_as_the_original_does() {
    let text = include_str!("../../../tests/fixtures/p1_throw_st.ndjson");
    let mut seen = Vec::new();
    p1_common::replay(text, |prev, row| {
        let (was, is) = (&prev.player[0], &row.player[0]);
        if matches!(was.state, 15 | 16) && is.state == 17 {
            let (vx, vy) = thrown(prev, row);
            seen.push((was.state, row.frame, vx, vy));
        }
    });
    assert_eq!(
        seen,
        [(15, 356, -1, 0), (16, 323, 1, 0), (16, 321, 0, -5)],
        "left, right, up"
    );
}

#[test]
fn player_one_catches_as_the_original_does() {
    let text = include_str!("../../../tests/fixtures/p1_catch_st.ndjson");
    let mut seen = Vec::new();
    let rows = p1_common::replay(text, |prev, row| {
        let (was, is) = (&prev.player[0], &row.player[0]);
        let frame = row.frame;
        for (before, after) in prev.disc.iter().zip(&row.disc) {
            if before.own != 0 && before.act == ACTIVE_LIVE && after.act != ACTIVE_LIVE {
                seen.push(("catch", was.state, frame));
            }
        }
        match (was.state, is.state) {
            (18, 15) | (19, 16) => seen.push(("commit", was.state, frame)),
            (18 | 19, 17) => seen.push(("miss", was.state, frame)),
            (0, 11 | 12) => {
                assert_eq!(is.energy, was.energy, "own disc takes no energy");
                seen.push(("own hit", was.state, frame));
            }
            (a, 19) if a != 19 => seen.push(("enter 19", a, frame)),
            _ => {}
        }
    });
    assert_eq!(rows, 342);
    assert_eq!(
        seen,
        [
            ("enter 19", 0, 293),
            ("catch", 19, 305),
            ("commit", 19, 311),
            ("own hit", 0, 382),
            ("catch", 18, 523),
            ("commit", 18, 529),
            ("miss", 18, 315),
            ("catch", 18, 338),
            ("commit", 18, 344),
            ("catch", 27, 378),
            ("enter 19", 24, 443),
            ("miss", 19, 447),
        ]
    );
}

#[test]
fn player_one_runs_into_a_throw_as_the_original_does() {
    let text = include_str!("../../../tests/fixtures/p1_run_st.ndjson");
    let mut seen = Vec::new();
    let rows = p1_common::replay(text, |prev, row| {
        let (was, is) = (&prev.player[0], &row.player[0]);
        match (was.state, is.state) {
            (1 | 2, 3 | 4 | 15 | 16) => seen.push((is.state, row.frame, 0, 0)),
            (3 | 4, 17) => {
                let (vx, vy) = thrown(prev, row);
                seen.push((was.state, row.frame, vx, vy));
            }
            _ => {}
        }
    });
    assert_eq!(rows, 753);
    assert_eq!(
        seen,
        [
            // Held right, up and left, nothing, after a left walk.
            (3, 343, 0, 0),
            (3, 371, 2, 0),
            (3, 343, 0, 0),
            (3, 371, -2, -5),
            (3, 343, 0, 0),
            (3, 371, 0, 0),
            // Held right, up, left, after a right walk.
            (4, 344, 0, 0),
            (4, 372, 2, 0),
            (4, 344, 0, 0),
            (4, 372, 0, -5),
            (4, 344, 0, 0),
            (4, 372, -2, 0),
            // No room ahead: the standing throw.
            (15, 337, 0, 0),
            (16, 333, 0, 0),
        ]
    );
}
