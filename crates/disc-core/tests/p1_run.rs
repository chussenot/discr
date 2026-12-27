//! Player 1's running throws against `tests/fixtures/p1_run.ndjson` (see its
//! provenance file).

mod p1_common;

/// Every throw of the recording, as `(state, frame, vel_x, vel_y)`: the state
/// entered from a walk with zeroes, and the running releases with the new
/// disc's velocity.
#[test]
fn player_one_runs_into_a_throw_as_the_original_does() {
    let text = include_str!("../../../tests/fixtures/p1_run.ndjson");
    let mut seen = Vec::new();
    let rows = p1_common::replay(text, |prev, row| {
        let (was, is) = (&prev.player[0], &row.player[0]);
        match (was.state, is.state) {
            (1 | 2, 3 | 4 | 15 | 16) => seen.push((is.state, row.frame, 0, 0)),
            (3 | 4, 17) => {
                let new = prev
                    .disc
                    .iter()
                    .zip(&row.disc)
                    .find(|(a, b)| b.own != 0 && b.act != 0 && (a.act == 0 || a.own == 0))
                    .expect("the disc just thrown")
                    .1;
                seen.push((was.state, row.frame, new.vx, new.vy));
            }
            _ => {}
        }
    });
    assert_eq!(rows, 289);
    assert_eq!(
        seen,
        [
            // Held right, up and left, nothing, after a left walk.
            (3, 1113, 0, 0),
            (3, 1140, 2, 0),
            (3, 1113, 0, 0),
            (3, 1140, -2, -5),
            (3, 1113, 0, 0),
            (3, 1140, 0, 0),
            // Held right, up, left, after a right walk.
            (4, 1002, 0, 0),
            (4, 1030, 2, 0),
            (4, 1002, 0, 0),
            (4, 1030, 0, -5),
            (4, 1002, 0, 0),
            (4, 1030, -2, 0),
            // No room 38 units ahead: the standing throw.
            (15, 1009, 0, 0),
            (16, 1420, 0, 0),
        ]
    );
}
