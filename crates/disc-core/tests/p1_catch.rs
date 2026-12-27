//! Player 1 catching and being hit by its own discs, against
//! `tests/fixtures/p1_catch.ndjson` (see its provenance file).

mod p1_common;

use disc_core::disc::ACTIVE_LIVE;

/// The catches, commits, missed catches and own-disc hits of the recording, as
/// `(what, player 1's state before, frame)`.
#[test]
fn player_one_catches_as_the_original_does() {
    let text = include_str!("../../../tests/fixtures/p1_catch.ndjson");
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
    assert_eq!(rows, 223);
    assert_eq!(
        seen,
        [
            ("enter 19", 0, 946),
            ("catch", 19, 958),
            ("commit", 19, 964),
            ("catch", 18, 989),
            ("commit", 18, 995),
            ("enter 19", 0, 1111),
            ("catch", 19, 1122),
            ("miss", 19, 1130),
            ("catch", 27, 982),
            ("own hit", 0, 958),
            ("catch", 18, 1149),
            ("miss", 18, 1153),
            ("enter 19", 0, 1279),
            ("catch", 19, 1291),
        ]
    );
}
