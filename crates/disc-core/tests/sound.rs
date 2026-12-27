//! The sound cues of a back wall strike, the cases no recorded run of
//! `sound_events.ndjson` holds. Expected from the original's two routines,
//! `$9f5e` (far wall) and `$a24c` (near), whose start sites are `$a0a4`,
//! `$a0de`, `$a372` and `$a3d8`.

use disc_core::bonus::{self, Bonus, MARK};
use disc_core::{COLLAPSE_SLOTS, Cue, DiscSlot, Event, MatchRecord, PlayerId, TILE_CELLS, Tile};

/// The cues of a disc of damage 3 on a tile `(type, hp)`, and whether the tile
/// took the disc, which is what keeps the wall from ringing.
fn strike(who: PlayerId, tile_type: u16, hp: i16) -> (bool, Vec<Cue>) {
    let mut tiles = [Tile::default(); TILE_CELLS];
    tiles[3] = Tile { tile_type, hp };
    let mut events = Vec::new();
    let took = bonus::wall_strike(
        &mut Bonus::default(),
        who,
        &DiscSlot {
            damage: 3,
            ..DiscSlot::default()
        },
        3,
        &mut tiles,
        &mut [None; COLLAPSE_SLOTS],
        &mut MatchRecord::default(),
        &mut events,
    );
    let cues = events
        .iter()
        .filter_map(|e| match e {
            Event::Sound(cue) => Some(*cue),
            _ => None,
        })
        .collect();
    (took, cues)
}

#[test]
fn a_back_wall_tile_sounds_as_its_wall_does() {
    for who in [PlayerId::One, PlayerId::Two] {
        // Damaged, indestructible (`$9f9c` / `$a28e`), and the marked bonus
        // tile (`$a002` / `$a300`).
        for hp in [5, 7, 2 | MARK] {
            assert_eq!(
                strike(who, 1, hp),
                (true, vec![Cue::TileHit]),
                "{who:?} {hp}"
            );
        }
        // A cell that is gone, marked or not: no sound, and the wall rings.
        for hp in [0, MARK] {
            assert_eq!(strike(who, 0, hp), (false, vec![]), "{who:?} {hp}");
        }
    }
    // Destroyed. Player one's disc is at the far wall, which returns at `$a0bc`;
    // the near wall's path falls into `$a3ba` as well.
    assert_eq!(
        strike(PlayerId::One, 1, 3),
        (true, vec![Cue::TileDestroyed])
    );
    assert_eq!(
        strike(PlayerId::Two, 1, 3),
        (true, vec![Cue::TileDestroyed, Cue::TileHit])
    );
}
