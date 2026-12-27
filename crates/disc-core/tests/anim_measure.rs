//! Player 2's animation is compared, not fed: `player+$3a` (`anim_cursor`),
//! `+$1a` (`x_delta`) and `+$1c`..`+$22` (`hit_box`) of BOTH players come from
//! `disc-core` alone after the seeding frame, and must equal the recording's
//! (OpenSpec change `live-opponent-animation`; beads `discr-rxx.1`,
//! `discr-rxx.2`).
//!
//! The trace-replay machinery (`Frame`/`seed`/`passes`/`feed_disc_inputs`) is
//! a copy of `disc-tools/src/main.rs`'s. Each fixture runs until the first
//! field that differs; the test asserts that this is no earlier than it has
//! been measured to be, for reasons unrelated to the animation.
//!
//! Run with `ANIM_DIAG=1` for a per-mismatch dump.

use disc_core::player::{Anim, NO_CELL, anim_cell_for_cursor, idle_anim};
use disc_core::{
    DISC_SLOTS, DirBits, DiscSlot, GameState, Input, Player, PlayerId, SteerHook, TILE_CELLS, Tile,
};
use serde::Deserialize;

/// `disc-tools`' real `seed()` hardcodes `anim_cell`/`anim_hold` to `0` at
/// frame 0 because those two fields have no trace column of their own -- a
/// harmless simplification while `anim_cursor` was fed every tick regardless,
/// but it silently assumes frame 0 catches the idle sequence at its FIRST
/// cell, which `golden.ndjson`'s own frame 0 (`anim` = 11408 = `$2c90`, cell 4
/// of `ANIM_P1_IDLE`, one of the 48-hold pauses) shows is not true here.
/// `anim_cursor` (`t.anim`) HAS a trace column at frame 0, and every cursor
/// this crate's tables produce is `base + 6*cell`, so the starting cell (and
/// a first-cell hold estimate) is recoverable from it instead of assumed.
///
/// discr-rxx.1 wrote this checking only the seeded player's OWN idle table,
/// which is all player 1 ever needed (every committed fixture starts it
/// idle or on a table `seed_anim_cell` could still get right by accident).
/// Player 2 routinely starts a fixture mid-walk or mid-throw instead --
/// `golden.ndjson`/`tile_damage.ndjson`/`p1_walk.ndjson` all seed it on
/// `ANIM_P2_WALK_LEFT` cell 4, well off `ANIM_P2_IDLE` -- so discr-rxx.2
/// generalises this to [`anim_cell_for_cursor`], which checks every
/// catalogued table, not just the one sequence a state happens to fall back
/// to. `idle` is now only the last-resort default when the cursor is not on
/// ANY catalogued table (a trace seeded mid-sequence this crate still has no
/// data for), same fallback shape as before.
fn seed_anim_cell(idle: Anim, cursor: u32) -> (u8, u16, u8, u32) {
    if let Some((anim, cell)) = anim_cell_for_cursor(cursor) {
        return (cell, anim.holds[cell as usize], NO_CELL, anim.start);
    }
    (
        0,
        idle.holds.first().copied().unwrap_or(1),
        NO_CELL,
        idle.start,
    )
}

fn one() -> u16 {
    1
}

#[derive(Deserialize)]
struct TracePlayer {
    x: i16,
    y: i16,
    facing: u8,
    state: u8,
    cell: u16,
    #[serde(default)]
    anim: u32,
    #[serde(default)]
    throw_dk: i16,
    #[serde(default)]
    throw_mag: i16,
    #[serde(default, rename = "box")]
    hit_box: [i16; 4],
    #[serde(default)]
    energy: i16,
    #[serde(default)]
    reach: i16,
    #[serde(default)]
    discs_out: i16,
    #[serde(default)]
    disc_cap: i16,
    #[serde(default)]
    x_delta: i16,
}

#[derive(Deserialize)]
struct TraceDisc {
    wx: i16,
    wy: i16,
    wz: i16,
    vx: i16,
    flag: u16,
    #[serde(default)]
    vy: i16,
    #[serde(default)]
    act: Option<u8>,
    #[serde(default)]
    own: Option<u8>,
    #[serde(default)]
    hook: Option<u32>,
    #[serde(default)]
    dmg: Option<i16>,
}

fn steer_hook(raw: u32) -> SteerHook {
    match raw {
        0 => SteerHook::None,
        0xa71a => SteerHook::AtP1,
        0xa78e => SteerHook::AtP1Wide,
        0xa7d8 => SteerHook::AtP2Wide,
        0xa816 => SteerHook::AtP2Deep,
        0xa88a => SteerHook::AtP2Right,
        other => panic!("trace has an unknown disc+$12 hook: ${other:x}"),
    }
}

#[derive(Deserialize)]
struct Frame {
    frame: u32,
    vbl_6ab4: u16,
    joy_6c58: u8,
    #[serde(default = "one")]
    updates: u16,
    #[serde(default)]
    pass_joy: Vec<u8>,
    #[serde(default)]
    pass_ai: Vec<u8>,
    #[serde(default = "one")]
    outer: u16,
    #[serde(default)]
    ai_6da1: u8,
    player: [TracePlayer; 2],
    disc: [TraceDisc; DISC_SLOTS],
    #[serde(deserialize_with = "grid_column")]
    grid: Vec<(u16, i16)>,
    #[serde(default)]
    banks: Vec<(u16, i16)>,
}

fn grid_column<'de, D>(de: D) -> Result<Vec<(u16, i16)>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let pairs = Vec::<(u16, i16)>::deserialize(de)?;
    if pairs.len() != TILE_CELLS && pairs.len() != TILE_CELLS - 1 {
        return Err(serde::de::Error::invalid_length(
            pairs.len(),
            &"17 tile bank entries (or 16 in an older trace)",
        ));
    }
    Ok(pairs)
}

impl Frame {
    fn passes(&self, prev_joy: u8, prev_ai: u8) -> Vec<[Input; 2]> {
        let n = usize::from(self.updates);
        let mut out = Vec::with_capacity(n);
        let (mut pj, mut pa) = (prev_joy, prev_ai);
        for k in 0..n {
            let j = self.pass_joy.get(k).copied().unwrap_or(self.joy_6c58);
            let a = self.pass_ai.get(k).copied().unwrap_or(self.ai_6da1);
            out.push([
                Input {
                    dir: DirBits(j & 0x0f),
                    fire_edge: j & 0x80 != 0 && pj & 0x80 == 0,
                    fire_held: j & 0x80 != 0,
                },
                Input {
                    dir: DirBits(a & 0x0f),
                    fire_edge: a & 0x80 != 0 && pa & 0x80 == 0,
                    fire_held: a & 0x80 != 0,
                },
            ]);
            pj = j;
            pa = a;
        }
        out
    }

    fn last_bytes(&self, prev_joy: u8, prev_ai: u8) -> (u8, u8) {
        (
            self.pass_joy.last().copied().unwrap_or(prev_joy),
            self.pass_ai.last().copied().unwrap_or(prev_ai),
        )
    }

    /// Identical to `disc-tools`' `Frame::seed`, field for field.
    fn seed(&self) -> GameState {
        let mut st = GameState {
            frame: u32::from(self.vbl_6ab4),
            updates: self.updates,
            ..GameState::default()
        };
        for (i, (p, t)) in st.players.iter_mut().zip(&self.player).enumerate() {
            let idle = idle_anim(if i == 0 { PlayerId::One } else { PlayerId::Two });
            let (anim_cell, anim_hold, anim_shown, anim_base) = seed_anim_cell(idle, t.anim);
            *p = Player {
                world_x: t.x,
                world_y: t.y,
                facing: t.facing,
                state_index: t.state,
                grid_cell: t.cell,
                pending_state: 0,
                anim_hold,
                anim_cell,
                anim_shown,
                anim_base,
                anim_cursor: t.anim,
                throw_dir_kind: t.throw_dk,
                throw_damage: t.throw_mag,
                hit_box: t.hit_box,
                energy: t.energy,
                reach: t.reach,
                discs_out: t.discs_out,
                disc_cap: t.disc_cap,
                x_delta: t.x_delta,
                threw_left: false,
                round_over: false,
                down: false,
                end_done: false,
            };
        }
        for (d, t) in st.discs.iter_mut().zip(&self.disc) {
            *d = DiscSlot {
                active: t.act.unwrap_or(if t.flag != 0 { 0xff } else { 0 }),
                aim: match t.own {
                    Some(0) | None => PlayerId::Two,
                    Some(_) => PlayerId::One,
                },
                hook: t.hook.map_or(SteerHook::None, steer_hook),
                world_x: t.wx,
                world_y: t.wy,
                world_z: t.wz,
                vel_x: t.vx,
                vel_y: t.vy,
                dir_kind: t.flag as i16,
                damage: t.dmg.unwrap_or(0),
            };
        }
        // As disc-tools' seed(): entry 0 is `tiles_far[16]`, and a 16-pair
        // trace lacks near entry 16.
        for (tile, &(tile_type, hp)) in st.tiles.iter_mut().zip(&self.grid).skip(1) {
            *tile = Tile { tile_type, hp };
        }
        if self.grid.len() < TILE_CELLS && st.tiles[8].walkable() {
            st.tiles[16] = Tile {
                tile_type: 1,
                hp: 1,
            };
        }
        for (tile, &(tile_type, hp)) in st.tiles_far.iter_mut().zip(&self.banks) {
            *tile = Tile { tile_type, hp };
        }
        st
    }
}

/// `disc-tools`' `feed_disc_inputs`: what has no writer in this crate. No
/// animation field of either player is in it.
fn feed_disc_inputs(state: &mut GameState, want: &GameState) {
    for (s, w) in state.players.iter_mut().zip(&want.players) {
        s.throw_dir_kind = w.throw_dir_kind;
        s.throw_damage = w.throw_damage;
        s.reach = w.reach;
    }
    for (s, w) in state.discs.iter_mut().zip(&want.discs) {
        s.aim = w.aim;
    }
}

/// One compared value, `main.rs`'s `Check`.
struct Check {
    field: String,
    expected: i64,
    got: i64,
}

/// The rows of `main.rs`'s `checks()` this harness needs: frame, players
/// (with all three animation fields of both), discs, near tiles.
fn checks(expected: &Frame, got: &GameState) -> Vec<Check> {
    let mut v = Vec::new();
    let mut push = |field: String, e: i64, g: i64| {
        v.push(Check {
            field,
            expected: e,
            got: g,
        });
    };

    push(
        "frame".into(),
        i64::from(expected.vbl_6ab4),
        i64::from(got.frame as u16),
    );

    for (n, (e, g)) in expected.player.iter().zip(&got.players).enumerate() {
        push(
            format!("players[{n}].world_x"),
            e.x.into(),
            g.world_x.into(),
        );
        push(
            format!("players[{n}].world_y"),
            e.y.into(),
            g.world_y.into(),
        );
        push(
            format!("players[{n}].facing"),
            e.facing.into(),
            g.facing.into(),
        );
        push(
            format!("players[{n}].state_index"),
            e.state.into(),
            g.state_index.into(),
        );
        push(
            format!("players[{n}].grid_cell"),
            e.cell.into(),
            g.grid_cell.into(),
        );
        push(
            format!("players[{n}].energy"),
            e.energy.into(),
            g.energy.into(),
        );
        push(
            format!("players[{n}].anim_cursor"),
            i64::from(e.anim),
            i64::from(g.anim_cursor),
        );
        push(
            format!("players[{n}].x_delta"),
            e.x_delta.into(),
            g.x_delta.into(),
        );
        for k in 0..4 {
            push(
                format!("players[{n}].hit_box[{k}]"),
                e.hit_box[k].into(),
                g.hit_box[k].into(),
            );
        }
    }

    for (n, (e, g)) in expected.disc.iter().zip(&got.discs).enumerate() {
        push(format!("discs[{n}].world_x"), e.wx.into(), g.world_x.into());
        push(format!("discs[{n}].world_y"), e.wy.into(), g.world_y.into());
        push(format!("discs[{n}].world_z"), e.wz.into(), g.world_z.into());
        push(format!("discs[{n}].vel_x"), e.vx.into(), g.vel_x.into());
        push(
            format!("discs[{n}].dir_kind"),
            i64::from(e.flag as i16),
            g.dir_kind.into(),
        );
        push(format!("discs[{n}].vel_y"), e.vy.into(), g.vel_y.into());
        if let Some(act) = e.act {
            push(format!("discs[{n}].active"), act.into(), g.active.into());
        }
        if let Some(dmg) = e.dmg {
            push(format!("discs[{n}].damage"), dmg.into(), g.damage.into());
        }
    }

    let near = expected.grid.iter().zip(&got.tiles).enumerate().skip(1);
    for (n, (&(tile_type, hp), g)) in near {
        push(
            format!("tiles[{n}].tile_type"),
            tile_type.into(),
            g.tile_type.into(),
        );
        push(format!("tiles[{n}].hp"), hp.into(), g.hp.into());
    }

    v
}

/// Per-fixture result: the first divergence, as `(frame, field, expected,
/// got)`, and the number of ticks run (that one included).
struct Result_ {
    first_divergence: Option<(u32, String, i64, i64)>,
    ticks_run: usize,
}

fn measure(path: &str) -> Result_ {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let frames: Vec<Frame> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{path}: {e}")))
        .collect();
    let [first, rest @ ..] = frames.as_slice() else {
        panic!("{path}: empty trace");
    };

    let mut state = first.seed();
    // `anim_hold` (ST `$6ce2`) has no trace column and cannot be recovered
    // from frame 0 alone: `anim_cursor` names the cell exactly, but not how
    // many ticks are left on it -- `golden.ndjson`'s own frame 0 sits on
    // `ANIM_P1_IDLE` cell 4 (hold 48) with only 7 ticks left on it, which
    // `seed_anim_cell`'s "freshly entered" guess gets wrong by 41. This is a
    // seeding-only gap (once a real `enter_anim` fires, the hold it loads is
    // exact), not a flaw in the cell-advance mechanism itself, and the whole
    // fixture is on disk already -- so the remaining hold at frame 0 is
    // recovered by counting how many leading frames share frame 0's own
    // `anim` value, which is exactly how many ticks this crate's tail has
    // left to run before it advances.
    for (i, p) in state.players.iter_mut().enumerate() {
        let start = first.player[i].anim;
        let run = frames
            .iter()
            .take_while(|f| f.player[i].anim == start)
            .count();
        if run > 0 {
            p.anim_hold = run as u16;
        }
    }
    let mut prev_joy = first.joy_6c58;
    let mut prev_ai = first.ai_6da1;
    let mut prev = first;

    let mut first_divergence = None;
    let mut ticks_run = 0;

    for expected in rest {
        feed_disc_inputs(&mut state, &prev.seed());
        let passes = expected.passes(prev_joy, prev_ai);
        state.tick_frame(&passes, usize::from(expected.outer));
        ticks_run += 1;

        let cs = checks(expected, &state);

        if std::env::var("ANIM_DIAG").is_ok() {
            for c in cs.iter().filter(|c| c.expected != c.got) {
                eprintln!(
                    "{path} frame {}: {} expected={} got={}",
                    expected.frame, c.field, c.expected, c.got
                );
            }
        }

        if first_divergence.is_none()
            && let Some(d) = cs.iter().find(|c| c.expected != c.got)
        {
            first_divergence = Some((expected.frame, d.field.clone(), d.expected, d.got));
            break;
        }

        (prev_joy, prev_ai) = expected.last_bytes(prev_joy, prev_ai);
        prev = expected;
    }

    Result_ {
        first_divergence,
        ticks_run,
    }
}

fn fixture(name: &str) -> String {
    format!("{}/../../tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// Ticks matched before the first divergence, with the three animation fields
/// of both players matching on every one of them.
fn assert_fixture(name: &str, at_least: usize) {
    let r = measure(&fixture(name));
    let matched = match &r.first_divergence {
        Some((frame, field, expected, got)) => {
            println!("{name}: frame {frame} {field} expected={expected} got={got}");
            assert!(
                !["anim_cursor", "x_delta", "hit_box"]
                    .iter()
                    .any(|f| field.contains(f)),
                "{name}: frame {frame} {field}: expected {expected}, got {got}"
            );
            r.ticks_run - 1
        }
        None => r.ticks_run,
    };
    assert!(
        matched >= at_least,
        "{name}: {matched} tick(s) matched, {at_least} required"
    );
}

#[test]
fn both_players_animate_as_recorded() {
    for (name, at_least) in [
        ("golden.ndjson", 99),
        ("tile_damage.ndjson", 214),
        ("p1_walk.ndjson", 274),
        ("handover.ndjson", 222),
        ("bonus.ndjson", 150),
        ("farbank.ndjson", 34),
    ] {
        assert_fixture(name, at_least);
    }
}

/// Player 1 walking to both edges of the floor (`p1_edges.provenance.md`): the
/// cursor, hit box, position and state must equal the original's on every
/// frame. Player 2, the discs and the tiles are copied from the trace after
/// each tick, because the recording reaches a bonus placement this crate does
/// not model (frame 37) and only player 1 is under test.
#[test]
fn player_one_holds_its_walk_cell_beside_the_edge() {
    let text = std::fs::read_to_string(fixture("p1_edges.ndjson")).expect("p1_edges.ndjson");
    let frames: Vec<Frame> = text
        .lines()
        .map(|l| serde_json::from_str(l).expect("p1_edges.ndjson"))
        .collect();
    let first = &frames[0];
    let mut state = first.seed();
    state.players[0].anim_hold = frames
        .iter()
        .take_while(|f| f.player[0].anim == first.player[0].anim)
        .count() as u16;
    let (mut prev_joy, mut prev_ai) = (first.joy_6c58, first.ai_6da1);

    for expected in &frames[1..] {
        state.tick_frame(
            &expected.passes(prev_joy, prev_ai),
            usize::from(expected.outer),
        );
        let (want, got) = (&expected.player[0], &state.players[0]);
        assert_eq!(
            (got.anim_cursor, got.hit_box, got.world_x, got.state_index),
            (want.anim, want.hit_box, want.x, want.state),
            "frame {}: player 1 (cursor, hit box, x, state)",
            expected.frame
        );

        let truth = expected.seed();
        state.players[1] = truth.players[1];
        state.discs = truth.discs;
        state.tiles = truth.tiles;
        state.tiles_far = truth.tiles_far;
        (prev_joy, prev_ai) = expected.last_bytes(prev_joy, prev_ai);
    }
    assert_eq!(frames.len(), 169);
}

/// Replay `name` with player 1 under test, up to and excluding `end`: player 2,
/// the discs and the tiles are copied from the trace after each tick. Returns
/// the last pair (the original's row, disc-core's state) for further checks.
fn replay_player_one(name: &str, end: usize) -> (Vec<Frame>, GameState) {
    let text = std::fs::read_to_string(fixture(name)).expect(name);
    let mut frames: Vec<Frame> = text
        .lines()
        .map(|l| serde_json::from_str(l).expect(name))
        .collect();
    // Late in `p1_depth.ndjson` a disc carries steering hook `$a88a`, which
    // this crate does not have. The discs are copied, not under test.
    for disc in frames.iter_mut().flat_map(|f| &mut f.disc) {
        disc.hook = disc.hook.filter(|&h| h != 0xa88a);
    }
    let first = &frames[0];
    let mut state = first.seed();
    state.players[0].anim_hold = frames
        .iter()
        .take_while(|f| f.player[0].anim == first.player[0].anim)
        .count() as u16;
    let (mut prev_joy, mut prev_ai) = (first.joy_6c58, first.ai_6da1);

    for expected in &frames[1..end] {
        state.tick_frame(
            &expected.passes(prev_joy, prev_ai),
            usize::from(expected.outer),
        );
        let (w, g) = (&expected.player[0], &state.players[0]);
        assert_eq!(
            (
                g.state_index,
                g.facing,
                g.world_x,
                g.world_y,
                g.grid_cell,
                g.anim_cursor,
                g.x_delta,
                g.hit_box
            ),
            (
                w.state, w.facing, w.x, w.y, w.cell, w.anim, w.x_delta, w.hit_box
            ),
            "{name} frame {}: player 1 (state, facing, x, y, cell, cursor, x delta, hit box)",
            expected.frame
        );

        let truth = expected.seed();
        state.players[1] = truth.players[1];
        state.discs = truth.discs;
        state.tiles = truth.tiles;
        state.tiles_far = truth.tiles_far;
        (prev_joy, prev_ai) = expected.last_bytes(prev_joy, prev_ai);
    }
    (frames, state)
}

/// Depth movement, the four diagonals, both long walks, and fire while idle and
/// while moving (`p1_depth.provenance.md`): player 1 equals the original on
/// every frame.
#[test]
fn player_one_moves_in_depth_as_the_original_does() {
    let (frames, _) = replay_player_one("p1_depth.ndjson", 212);
    assert_eq!(frames.len(), 212);
}

/// The row limits. On its last row each recording enters state 24 or 25, which
/// this crate does not have; everything before matches, and on that frame the
/// position still does.
#[test]
fn player_one_stops_at_the_depth_limits() {
    for (name, rows, state_there) in [
        ("p1_depth_up.ndjson", 16, 24),
        ("p1_depth_down.ndjson", 25, 25),
    ] {
        let (frames, mut state) = replay_player_one(name, rows - 1);
        assert_eq!(frames.len(), rows, "{name}");
        let (prev, last) = (&frames[rows - 2], &frames[rows - 1]);
        state.tick_frame(
            &last.passes(prev.joy_6c58, prev.ai_6da1),
            usize::from(last.outer),
        );
        let (w, g) = (&last.player[0], &state.players[0]);
        assert_eq!(w.state, state_there, "{name}: the recording's own state");
        assert_eq!((g.world_x, g.world_y), (w.x, w.y), "{name}");
    }
}
