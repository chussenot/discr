//! Replays `tests/fixtures/match_p2*.ndjson` with player 2 computed and never
//! fed. Each frame starts from the recording for everything else (discs, tiles,
//! player 1) and from the simulation for player 2, runs one tick, and compares
//! player 2's state, position, cell and animation. Disc counts and energy are
//! taken from the recording: player 1's shield, which moves them, is not
//! modelled.

use std::cell::Cell;

use super::{NO_CELL, anim_cell_for_cursor};
use crate::{DirBits, DiscSlot, GameState, Input, Player, PlayerId, SteerHook, Tile};

thread_local! {
    static UNFED: Cell<bool> = const { Cell::new(false) };
}

/// Whether [`super::step`] keeps player 2's computed animation fields on this
/// thread. The feed it otherwise protects is retired by group 3 of the change.
pub(super) fn unfed() -> bool {
    UNFED.get()
}

#[derive(serde::Deserialize)]
struct Row {
    f: u32,
    u: u16,
    o: usize,
    j: Vec<u8>,
    a: Vec<u8>,
    p: [Vec<i64>; 2],
    d: Vec<Vec<i64>>,
    g: Option<Vec<(u16, i16)>>,
    b: Option<Vec<(u16, i16)>>,
}

/// One player's recorded columns, in the order `scripts/thin_p2_trace.py`
/// writes them.
fn player(c: &[i64]) -> Player {
    let h = |i: usize| i16::try_from(c[i]).expect("word column");
    Player {
        world_x: h(0),
        world_y: h(1),
        facing: c[2] as u8,
        state_index: c[3] as u8,
        grid_cell: c[4] as u16,
        anim_cursor: c[5] as u32,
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
            // $a7cc, player 1's right-hand hook. Player 2 never reads it.
            0xa7cc => SteerHook::None,
            other => panic!("unknown hook ${other:x}"),
        },
        damage: h(10),
    }
}

fn input(byte: u8, previous: u8) -> Input {
    Input {
        dir: DirBits(byte & 0x0f),
        fire_edge: byte & 0x80 != 0 && previous & 0x80 == 0,
        fire_held: byte & 0x80 != 0,
    }
}

/// Player 2's compared columns.
fn seen(p: &Player) -> [(&'static str, i64); 8] {
    let [a, b, c, d] = p.hit_box.map(i64::from);
    [
        ("state", p.state_index.into()),
        ("x", p.world_x.into()),
        ("y", p.world_y.into()),
        ("facing", p.facing.into()),
        ("cell", p.grid_cell.into()),
        ("anim", p.anim_cursor.into()),
        ("x_delta", p.x_delta.into()),
        (
            "box",
            (a << 48) | ((b & 0xffff) << 32) | ((c & 0xffff) << 16) | (d & 0xffff),
        ),
    ]
}

/// Runs a whole recording; returns the states player 2 was seen in, or the
/// first frame and field that differ.
fn replay(text: &str) -> Result<Vec<u8>, String> {
    UNFED.set(true);
    let rows: Vec<Row> = text
        .lines()
        .map(|l| serde_json::from_str(l).expect("row"))
        .collect();
    let mut states = Vec::new();
    let mut p2 = player(&rows[0].p[1]);
    let (anim, cell) = anim_cell_for_cursor(p2.anim_cursor).expect("frame 0 cursor");
    (p2.anim_base, p2.anim_cell, p2.anim_shown) = (anim.start, cell, NO_CELL);
    p2.anim_hold = rows
        .iter()
        .take_while(|r| r.p[1][5] == rows[0].p[1][5])
        .count() as u16;

    let mut tiles = GameState::default();
    let (mut joy, mut ai) = (0, rows[1].a[0]);
    for pair in rows.windows(2) {
        let (prev, row) = (&pair[0], &pair[1]);
        let fill = |bank: &mut [Tile], cells: &[(u16, i16)]| {
            for (t, &(tile_type, hp)) in bank.iter_mut().zip(cells) {
                *t = Tile { tile_type, hp };
            }
        };
        if let Some(g) = &prev.g {
            fill(&mut tiles.tiles, g);
        }
        if let Some(b) = &prev.b {
            fill(&mut tiles.tiles_far, b);
        }

        let mut st = tiles.clone();
        st.players[0] = player(&prev.p[0]);
        let truth = player(&prev.p[1]);
        st.players[1] = Player {
            energy: truth.energy,
            discs_out: truth.discs_out,
            disc_cap: truth.disc_cap,
            reach: truth.reach,
            throw_dir_kind: truth.throw_dir_kind,
            throw_damage: truth.throw_damage,
            ..p2
        };
        for d in &prev.d {
            st.discs[d[0] as usize] = disc(d);
        }

        let passes: Vec<[Input; 2]> = (0..usize::from(row.u))
            .map(|k| {
                let one = input(row.j[k], joy);
                let two = input(row.a[k], ai);
                (joy, ai) = (row.j[k], row.a[k]);
                [one, two]
            })
            .collect();
        st.tick_frame(&passes, row.o);
        p2 = st.players[1];

        let want = player(&row.p[1]);
        for ((field, got), (_, expected)) in seen(&p2).into_iter().zip(seen(&want)) {
            if got != expected {
                return Err(format!(
                    "frame {} {field}: expected {expected}, got {got} (state {} -> {}, ai {:?})",
                    row.f, prev.p[1][3], want.state_index, row.a
                ));
            }
        }
        if !states.contains(&p2.state_index) {
            states.push(p2.state_index);
        }
    }
    states.sort_unstable();
    Ok(states)
}

/// The states of every run in a file of concatenated recordings.
fn replay_runs(text: &str) -> Result<Vec<u8>, String> {
    let mut states = Vec::new();
    for run in text
        .split_inclusive('\n')
        .fold(Vec::new(), |mut runs, line| {
            if line.starts_with("{\"f\":0,") {
                runs.push(String::new());
            }
            if let Some(run) = runs.last_mut() {
                run.push_str(line);
            }
            runs
        })
    {
        states.extend(replay(&run)?);
    }
    states.sort_unstable();
    states.dedup();
    Ok(states)
}

#[test]
fn player_two_matches_the_recorded_match() {
    let text = include_str!("../../../../tests/fixtures/match_p2.ndjson");
    let states = vec![
        0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 15, 16, 17, 18, 19, 20, 26, 27,
    ];
    assert_eq!(replay_runs(text), Ok(states));
}

#[test]
fn player_two_matches_the_recorded_knockout() {
    let text = include_str!("../../../../tests/fixtures/match_p2_ko.ndjson");
    let states = vec![0, 1, 2, 3, 5, 6, 7, 8, 12, 15, 16, 17, 18, 19, 20, 23, 27];
    assert_eq!(replay_runs(text), Ok(states));
}

#[test]
fn player_two_matches_the_recorded_exits() {
    let text = include_str!("../../../../tests/fixtures/match_p2_exits.ndjson");
    let states = vec![
        0, 1, 2, 3, 5, 6, 8, 10, 11, 12, 15, 16, 17, 18, 19, 20, 26, 27,
    ];
    assert_eq!(replay_runs(text), Ok(states));
}
