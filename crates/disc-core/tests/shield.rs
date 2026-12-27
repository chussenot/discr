//! The shields against `tests/fixtures/shield_stance.ndjson` and
//! `shield_deflect.ndjson` (see their provenance files).
//!
//! Each run starts from its first row; after that nothing but the two joystick
//! bytes and the pass counts is taken from the recording. Both players, every
//! disc, both tile banks and the score are computed and compared on every row.

use disc_core::player::{anim_cell_for_cursor, idle_anim};
use disc_core::{
    Cue, DirBits, DiscSlot, Event, GameState, Input, Mode, Player, PlayerId, SteerHook, Tile,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Row {
    run: String,
    f: u32,
    u: usize,
    o: usize,
    j: Vec<u8>,
    k: Vec<u8>,
    p: [Vec<i64>; 2],
    d: Vec<Vec<i64>>,
    s: [u16; 2],
    g: Option<Vec<(u16, i16)>>,
    b: Option<Vec<(u16, i16)>>,
}

/// The columns of one player that are compared, in the order
/// `scripts/thin_p2_trace.py` writes them.
const COLUMNS: [&str; 14] = [
    "x",
    "y",
    "facing",
    "state",
    "cell",
    "anim",
    "x_delta",
    "box0",
    "box1",
    "box2",
    "box3",
    "energy",
    "discs_out",
    "disc_cap",
];

fn seen(p: &Player) -> [i64; 14] {
    [
        p.world_x.into(),
        p.world_y.into(),
        p.facing.into(),
        p.state_index.into(),
        p.grid_cell.into(),
        p.anim_cursor.into(),
        p.x_delta.into(),
        p.hit_box[0].into(),
        p.hit_box[1].into(),
        p.hit_box[2].into(),
        p.hit_box[3].into(),
        p.energy.into(),
        p.discs_out.into(),
        p.disc_cap.into(),
    ]
}

fn player(c: &[i64], who: PlayerId) -> Player {
    let h = |i: usize| i16::try_from(c[i]).expect("word column");
    let cursor = c[5] as u32;
    let idle = idle_anim(who);
    let (anim, cell) = anim_cell_for_cursor(cursor).unwrap_or((&idle, 0));
    Player {
        world_x: h(0),
        world_y: h(1),
        facing: c[2] as u8,
        state_index: c[3] as u8,
        grid_cell: c[4] as u16,
        anim_cursor: cursor,
        anim_base: anim.start,
        anim_cell: cell,
        x_delta: h(6),
        hit_box: [h(7), h(8), h(9), h(10)],
        energy: h(11),
        discs_out: h(12),
        disc_cap: h(13),
        reach: h(14),
        throw_dir_kind: h(15),
        throw_damage: h(16),
        ..Player::default()
    }
}

/// `[slot, wx, wy, wz, vx, vy, flag, act, own, hook, dmg]`.
fn disc(c: &[i64]) -> DiscSlot {
    let h = |i: usize| c[i] as i16;
    DiscSlot {
        world_x: h(1),
        world_y: h(2),
        world_z: h(3),
        vel_x: h(4),
        vel_y: h(5),
        dir_kind: h(6),
        active: c[7] as u8,
        aim: if c[8] == 0 {
            PlayerId::Two
        } else {
            PlayerId::One
        },
        hook: match c[9] {
            0 => SteerHook::None,
            0xa71a => SteerHook::AtP1,
            0xa78e => SteerHook::AtP1Wide,
            0xa7d8 => SteerHook::AtP2Wide,
            0xa816 => SteerHook::AtP2Deep,
            0xa88a => SteerHook::AtP2Right,
            other => panic!("unknown hook ${other:x}"),
        },
        damage: h(10),
    }
}

fn input(byte: u8) -> Input {
    Input {
        dir: DirBits(byte & 0x0f),
        fire_held: byte & 0x80 != 0,
    }
}

fn fill(bank: &mut [Tile], cells: &[(u16, i16)]) {
    for (t, &(tile_type, hp)) in bank.iter_mut().zip(cells) {
        *t = Tile { tile_type, hp };
    }
}

/// The tiles without hp bit 7, the bonus marker: the training run places one
/// on its first frame, which is `bonus-system`'s.
fn floor(bank: &[Tile]) -> Vec<(u16, i16)> {
    bank.iter().map(|t| (t.tile_type, t.hp & !0x80)).collect()
}

/// Returns how many parry cues the run made.
fn replay(rows: &[Row]) -> usize {
    let first = &rows[0];
    let run = first.run.as_str();
    let mut st = GameState::default();
    if run == "p1_training" {
        st.match_record.mode = Mode::Training;
    }
    for (i, who) in [PlayerId::One, PlayerId::Two].into_iter().enumerate() {
        st.players[i] = player(&first.p[i], who);
        st.players[i].anim_hold = rows
            .iter()
            .take_while(|r| r.p[i][5] == first.p[i][5])
            .count() as u16;
    }
    for d in &first.d {
        st.discs[d[0] as usize] = disc(d);
    }
    st.match_record.score = first.s;
    let mut want_tiles = GameState::default();
    fill(&mut st.tiles, first.g.as_deref().expect("grid"));
    fill(&mut st.tiles_far, first.b.as_deref().expect("banks"));
    fill(&mut want_tiles.tiles, first.g.as_deref().expect("grid"));
    fill(
        &mut want_tiles.tiles_far,
        first.b.as_deref().expect("banks"),
    );

    let mut parries = 0;
    for row in &rows[1..] {
        let passes: Vec<[Input; 2]> = (0..row.u)
            .map(|k| [input(row.j[k]), input(row.k[k])])
            .collect();
        let events = st.tick_frame(&passes, row.o);
        parries += events
            .iter()
            .filter(|&&e| e == Event::Sound(Cue::Parry))
            .count();

        for (i, who) in [PlayerId::One, PlayerId::Two].into_iter().enumerate() {
            let want = seen(&player(&row.p[i], who));
            for ((name, got), want) in COLUMNS.iter().zip(seen(&st.players[i])).zip(want) {
                assert_eq!(got, want, "{run} frame {}: {who:?} {name}", row.f);
            }
        }
        for (slot, got) in st.discs.iter().enumerate() {
            let want = row.d.iter().find(|d| d[0] as usize == slot);
            match want {
                Some(d) => assert_eq!(*got, disc(d), "{run} frame {}: disc {slot}", row.f),
                None => assert_eq!(got.active, 0, "{run} frame {}: disc {slot}", row.f),
            }
        }
        if let Some(g) = &row.g {
            fill(&mut want_tiles.tiles, g);
        }
        if let Some(b) = &row.b {
            fill(&mut want_tiles.tiles_far, b);
        }
        for (got, want) in [
            (&st.tiles, &want_tiles.tiles),
            (&st.tiles_far, &want_tiles.tiles_far),
        ] {
            assert_eq!(floor(got), floor(want), "{run} frame {}: tiles", row.f);
        }
        assert_eq!(st.match_record.score, row.s, "{run} frame {}: score", row.f);
    }
    parries
}

/// Every run of a fixture; returns each one's name and parry cues.
fn replay_all(text: &str) -> Vec<(String, usize)> {
    let rows: Vec<Row> = text
        .lines()
        .map(|l| serde_json::from_str(l).expect("row"))
        .collect();
    let runs = rows.chunk_by(|a, b| a.run == b.run);
    runs.map(|run| (run[0].run.clone(), replay(run))).collect()
}

#[test]
fn the_stances_match_the_recordings() {
    let text = include_str!("../../../tests/fixtures/shield_stance.ndjson");
    assert_eq!(replay_all(text).len(), 28);
}

#[test]
fn the_deflections_match_the_recordings() {
    let text = include_str!("../../../tests/fixtures/shield_deflect.ndjson");
    let runs = replay_all(text);
    assert_eq!(runs.len(), 55);
    // `shield_deflect.provenance.md`: in these a shield turns the disc back
    // once (`$11086`, `$c8d4`); in `p1_body_right` the body does.
    for (name, parries) in runs {
        let turned = [
            "p1_up", "p1_left", "p1_right", "p2_up", "p2_left", "p2_right",
        ]
        .iter()
        .any(|side| name == format!("{side}_high") || name == format!("{side}_low"));
        if turned {
            assert_eq!(parries, 1, "{name}");
        }
        if name == "p1_body_right" {
            assert_eq!(parries, 0, "{name}");
        }
    }
}

/// A row of `tests/fixtures/match_p2*.ndjson`; `a` is the AI's byte.
#[derive(Deserialize)]
struct Match {
    f: u32,
    u: usize,
    o: usize,
    j: Vec<u8>,
    a: Vec<u8>,
    p: [Vec<i64>; 2],
    d: Vec<Vec<i64>>,
    g: Option<Vec<(u16, i16)>>,
    b: Option<Vec<(u16, i16)>>,
}

/// Player 1's shields in natural play: the random joystick of the
/// `match_p2*` recordings raises them. From the row a stance is entered,
/// player 1 is computed for as long as it stays in a stance, a swing, a turn
/// or state 17; everything else is copied from the previous row. Returns the
/// number of frames compared.
fn replay_player_one(text: &str) -> usize {
    let rows: Vec<Match> = text
        .lines()
        .map(|l| serde_json::from_str(l).expect("row"))
        .collect();
    let stance = |state: i64| (7..=10).contains(&state);
    let mut floors = GameState::default();
    let mut carry: Option<Player> = None;
    let mut compared = 0;
    for pair in rows.windows(2) {
        let (prev, row) = (&pair[0], &pair[1]);
        // A file holds several recordings, each from frame 0.
        if row.f == 0 {
            carry = None;
            continue;
        }
        if let Some(g) = &prev.g {
            fill(&mut floors.tiles, g);
        }
        if let Some(b) = &prev.b {
            fill(&mut floors.tiles_far, b);
        }
        let mut st = floors.clone();
        let recorded = player(&prev.p[0], PlayerId::One);
        // The disc ledger also moves for reasons these rows do not carry (a
        // disc retiring once a player is out), so it is copied, not compared.
        st.players[0] = carry.map_or(recorded, |p| Player {
            discs_out: recorded.discs_out,
            disc_cap: recorded.disc_cap,
            ..p
        });
        st.players[1] = player(&prev.p[1], PlayerId::Two);
        for d in &prev.d {
            let mut d2 = d.clone();
            // $a7cc, player 1's right-hand hook, which disc-core lacks.
            if d2[9] == 0xa7cc {
                d2[9] = 0;
            }
            st.discs[d[0] as usize] = disc(&d2);
        }
        let passes: Vec<[Input; 2]> = (0..row.u)
            .map(|k| [input(row.j[k]), input(row.a[k])])
            .collect();
        st.tick_frame(&passes, row.o);

        let (was, is) = (prev.p[0][3], row.p[0][3]);
        if carry.is_some() && (stance(was) || stance(is)) {
            let want = seen(&player(&row.p[0], PlayerId::One));
            let ledger = 12;
            assert_eq!(
                seen(&st.players[0])[..ledger],
                want[..ledger],
                "frame {}",
                row.f
            );
            compared += 1;
        }
        carry = match carry {
            Some(_) if stance(is) || is == 17 || is == 20 => Some(st.players[0]),
            // A stance just entered from a state that is not followed here:
            // take it from the recording. A held pose never looks at its hold
            // count, so any non-zero value does.
            None if was != is && (8..=10).contains(&is) => Some(Player {
                anim_hold: 3,
                ..player(&row.p[0], PlayerId::One)
            }),
            _ => None,
        };
    }
    compared
}

#[test]
fn player_one_shields_as_in_the_recorded_matches() {
    let compared = [
        include_str!("../../../tests/fixtures/match_p2.ndjson"),
        include_str!("../../../tests/fixtures/match_p2_ko.ndjson"),
        include_str!("../../../tests/fixtures/match_p2_exits.ndjson"),
    ]
    .map(replay_player_one);
    assert_eq!(compared, [201, 263, 130]);
}

/// Both probe files and the three matches recorded under the oracle's ST
/// timing (`shield_st.provenance.md`, `match_p2_st.provenance.md`).
#[test]
fn the_st_timing_recordings_replay() {
    let stances = include_str!("../../../tests/fixtures/shield_stance_st.ndjson");
    assert_eq!(replay_all(stances).len(), 28);
    let deflections = include_str!("../../../tests/fixtures/shield_deflect_st.ndjson");
    assert_eq!(replay_all(deflections).len(), 55);
    let compared = [
        include_str!("../../../tests/fixtures/match_p2_st.ndjson"),
        include_str!("../../../tests/fixtures/match_p2_ko_st.ndjson"),
        include_str!("../../../tests/fixtures/match_p2_exits_st.ndjson"),
    ]
    .map(replay_player_one);
    assert_eq!(compared, [83, 359, 122]);
}
