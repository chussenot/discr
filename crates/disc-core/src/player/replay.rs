//! Replays `tests/fixtures/match_p2*.ndjson` with player 2 computed and never
//! fed. Each frame starts from the recording for everything else (discs, tiles,
//! player 1) and from the simulation for player 2, runs one tick, and compares
//! player 2's state, position, cell, animation, energy and disc counts.
//!
//! Player 2's releases are compared too: the simulation puts a disc in play on
//! exactly the frames the recorded player 2 leaves a throw state for state 17,
//! and the disc is the recorded one, its depth speed included: -5 while player
//! 2 holds bonus code 2 (`$c094 cmp.w #2,$6d9a`), which the replay takes from
//! the recording's `h` column.

use super::{NO_CELL, anim_cell_for_cursor};
use crate::{DirBits, DiscSlot, Event, GameState, Input, Player, PlayerId, SteerHook, Tile};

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
    /// `$6d9a`, the opponent's held power, absent when zero.
    #[serde(default)]
    h: u16,
    /// Each player's `+$0b`, `+$0c`, `+$0d`, only on rows where one is set.
    /// Only the ST-timing recordings carry it: there a disc is still out when
    /// a match ends, and `$a55e` retires it.
    #[serde(default)]
    e: Option<[[u8; 3]; 2]>,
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
            0xa7cc => SteerHook::AtP1Right,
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

/// Player 2's compared columns.
fn seen(p: &Player) -> [(&'static str, i64); 11] {
    let [a, b, c, d] = p.hit_box.map(i64::from);
    [
        ("state", p.state_index.into()),
        ("x", p.world_x.into()),
        ("y", p.world_y.into()),
        ("facing", p.facing.into()),
        ("cell", p.grid_cell.into()),
        ("anim", p.anim_cursor.into()),
        ("x_delta", p.x_delta.into()),
        ("energy", p.energy.into()),
        ("discs_out", p.discs_out.into()),
        ("disc_cap", p.disc_cap.into()),
        (
            "box",
            (a << 48) | ((b & 0xffff) << 32) | ((c & 0xffff) << 16) | (d & 0xffff),
        ),
    ]
}

/// What a release puts in a disc record, the steering hook apart.
fn released(d: &DiscSlot) -> (i16, i16, i16, i16, i16, i16, u8, PlayerId, i16) {
    (
        d.world_x, d.world_y, d.world_z, d.vel_x, d.vel_y, d.dir_kind, d.active, d.aim, d.damage,
    )
}

/// The states player 2 was seen in, and the frame and throw state of each of
/// its releases.
#[derive(Default)]
struct Seen {
    states: Vec<u8>,
    releases: Vec<(u32, u8)>,
    /// Releases made at the code-2 speed, -5.
    powered: usize,
}

/// Runs a whole recording, or returns the first frame and field that differ.
fn replay(text: &str) -> Result<Seen, String> {
    let rows: Vec<Row> = text
        .lines()
        .map(|l| serde_json::from_str(l).expect("row"))
        .collect();
    let mut out = Seen::default();
    let mut p2 = player(&rows[0].p[1]);
    let (anim, cell) = anim_cell_for_cursor(p2.anim_cursor).expect("frame 0 cursor");
    (p2.anim_base, p2.anim_cell, p2.anim_shown) = (anim.start, cell, NO_CELL);
    p2.anim_hold = rows
        .iter()
        .take_while(|r| r.p[1][5] == rows[0].p[1][5])
        .count() as u16;

    let mut tiles = GameState::default();
    // Player 1's shield box has no column: only the stance handlers write it,
    // so it is carried from the simulation's own pass, as the record holds it.
    let mut p1_box = [0; 3];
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
        st.players[0] = Player {
            shield_box: p1_box,
            ..player(&prev.p[0])
        };
        let truth = player(&prev.p[1]);
        st.players[1] = Player {
            reach: truth.reach,
            throw_dir_kind: truth.throw_dir_kind,
            throw_damage: truth.throw_damage,
            ..p2
        };
        // Where no row says otherwise, the simulation's own.
        if let Some(flags) = prev.e {
            for (player, flags) in st.players.iter_mut().zip(flags) {
                player.down = flags[1] != 0;
                player.round_over = flags[2] != 0;
            }
        }
        st.bonus.held[PlayerId::Two.index()].code = prev.h;
        for d in &prev.d {
            st.discs[d[0] as usize] = disc(d);
        }

        let passes: Vec<[Input; 2]> = (0..usize::from(row.u))
            .map(|k| [input(row.j[k]), input(row.a[k])])
            .collect();
        let events = st.tick_frame(&passes, row.o);
        p2 = st.players[1];
        p1_box = st.players[0].shield_box;

        // ST $c068/$c0fe and $b3ee/$b4a0: the recorded release is the frame
        // the thrower goes from a throw state to 17.
        let was = prev.p[1][3] as u8;
        let recorded = matches!(was, 3 | 4 | 15 | 16) && row.p[1][3] == 0x11;
        let served: Vec<usize> = events
            .iter()
            .filter_map(|e| match *e {
                Event::DiscServed { slot } if st.discs[slot].aim == PlayerId::Two => Some(slot),
                _ => None,
            })
            .collect();
        if served.len() != usize::from(recorded) {
            return Err(format!(
                "frame {} release: recorded {recorded}, served {served:?} (state {was})",
                row.f
            ));
        }
        if let Some(&slot) = served.first() {
            let theirs = row
                .d
                .iter()
                .find(|d| d[0] as usize == slot)
                .map(|d| disc(d));
            if theirs.is_some_and(|d| d.dir_kind == -5) {
                out.powered += 1;
            }
            if theirs.map(|d| released(&d)) != Some(released(&st.discs[slot])) {
                return Err(format!(
                    "frame {} disc {slot}: expected {theirs:?}, got {:?}",
                    row.f, st.discs[slot]
                ));
            }
            out.releases.push((row.f, was));
        }

        let want = player(&row.p[1]);
        for ((field, got), (_, expected)) in seen(&p2).into_iter().zip(seen(&want)) {
            if got != expected {
                return Err(format!(
                    "frame {} {field}: expected {expected}, got {got} (state {} -> {}, ai {:?})",
                    row.f, prev.p[1][3], want.state_index, row.a
                ));
            }
        }
        if !out.states.contains(&p2.state_index) {
            out.states.push(p2.state_index);
        }
    }
    out.states.sort_unstable();
    Ok(out)
}

/// [`replay`] of every run in a file of concatenated recordings.
fn replay_runs(text: &str) -> Result<Seen, String> {
    let mut out = Seen::default();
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
        let seen = replay(&run)?;
        out.states.extend(seen.states);
        out.releases.extend(seen.releases);
        out.powered += seen.powered;
    }
    out.states.sort_unstable();
    out.states.dedup();
    Ok(out)
}

/// How many releases each of states 3, 4, 15 and 16 made.
fn per_throw(seen: &Seen) -> [usize; 4] {
    [3, 4, 15, 16].map(|s| seen.releases.iter().filter(|r| r.1 == s).count())
}

#[test]
fn player_two_matches_the_recorded_match() {
    let text = include_str!("../../../../tests/fixtures/match_p2.ndjson");
    let states = vec![
        0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 15, 16, 17, 18, 19, 20, 26, 27,
    ];
    let seen = replay_runs(text).unwrap();
    assert_eq!(seen.states, states);
    // The running throws: three to the left, one to the right.
    let running: Vec<_> = seen.releases.iter().filter(|r| r.1 < 15).collect();
    assert_eq!(running, [&(19, 3), &(328, 3), &(917, 3), &(1018, 4)]);
    assert_eq!(per_throw(&seen), [3, 1, 2, 5]);
    assert_eq!(seen.powered, 4);
}

#[test]
fn player_two_matches_the_recorded_knockout() {
    let text = include_str!("../../../../tests/fixtures/match_p2_ko.ndjson");
    let states = vec![0, 1, 2, 3, 5, 6, 7, 8, 12, 15, 16, 17, 18, 19, 20, 23, 27];
    let seen = replay_runs(text).unwrap();
    assert_eq!(seen.states, states);
    assert_eq!(per_throw(&seen), [1, 0, 5, 2]);
    assert_eq!(seen.powered, 5);
}

#[test]
fn player_two_matches_the_recorded_exits() {
    let text = include_str!("../../../../tests/fixtures/match_p2_exits.ndjson");
    let states = vec![
        0, 1, 2, 3, 5, 6, 8, 10, 11, 12, 15, 16, 17, 18, 19, 20, 26, 27,
    ];
    let seen = replay_runs(text).unwrap();
    assert_eq!(seen.states, states);
}

/// The same three scripts recorded under the oracle's ST timing
/// (`match_p2_st.provenance.md`). The states and throws are those of the
/// recordings: under the real schedule the scripts play other matches.
#[test]
fn player_two_matches_the_st_timing_recordings() {
    let cases: [(&str, &str, &[u8], [usize; 4]); 3] = [
        (
            "match",
            include_str!("../../../../tests/fixtures/match_p2_st.ndjson"),
            &[0, 1, 2, 3, 6, 11, 16, 17, 18, 19, 20, 26, 27],
            [2, 0, 0, 8],
        ),
        (
            "knockout",
            include_str!("../../../../tests/fixtures/match_p2_ko_st.ndjson"),
            &[0, 1, 2, 3, 5, 6, 11, 12, 15, 16, 17, 18, 20, 26, 27],
            [1, 0, 8, 2],
        ),
        (
            "exits",
            include_str!("../../../../tests/fixtures/match_p2_exits_st.ndjson"),
            &[0, 1, 2, 3, 4, 6, 11, 15, 16, 17, 18, 20, 26, 27],
            [6, 1, 2, 14],
        ),
    ];
    for (name, text, states, throws) in cases {
        let seen = replay_runs(text).unwrap();
        assert_eq!(seen.states, states, "{name}");
        assert_eq!(per_throw(&seen), throws, "{name}");
    }
}
