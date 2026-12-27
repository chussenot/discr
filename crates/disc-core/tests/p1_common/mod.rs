//! The replay the player-1 offense tests share. Player 1 and the discs it
//! owns are computed from the first row of a run on and never fed. Player 2,
//! its discs and the tiles are copied from the previous row before each tick.
//! A row whose frame does not follow the previous one starts a new run.

use disc_core::disc::ACTIVE_LIVE;
use disc_core::player::{anim_cell_for_cursor, idle_anim};
use disc_core::{DirBits, DiscSlot, GameState, Input, Player, PlayerId, SteerHook, Tile};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Row {
    pub frame: u32,
    joy_6c58: u8,
    updates: usize,
    outer: usize,
    #[serde(default)]
    pass_joy: Vec<u8>,
    #[serde(default)]
    pass_ai: Vec<u8>,
    pub player: [Recorded; 2],
    pub disc: Vec<Disc>,
    grid: Vec<(u16, i16)>,
    banks: Vec<(u16, i16)>,
}

#[derive(Deserialize)]
pub struct Recorded {
    pub x: i16,
    pub y: i16,
    facing: u8,
    pub state: u8,
    cell: u16,
    pub anim: u32,
    throw_dk: i16,
    throw_mag: i16,
    #[serde(rename = "box")]
    hit_box: [i16; 4],
    pub energy: i16,
    reach: i16,
    pub discs_out: i16,
    pub disc_cap: i16,
    x_delta: i16,
}

#[derive(Deserialize)]
pub struct Disc {
    wx: i16,
    wy: i16,
    wz: i16,
    pub vx: i16,
    pub vy: i16,
    dk: i16,
    pub act: u8,
    pub own: u8,
    hook: u32,
    dmg: i16,
}

impl Recorded {
    fn player(&self) -> Player {
        let (anim, cell) =
            anim_cell_for_cursor(self.anim).unwrap_or((&disc_core::player::ANIM_P2_IDLE, 0));
        Player {
            world_x: self.x,
            world_y: self.y,
            facing: self.facing,
            state_index: self.state,
            grid_cell: self.cell,
            anim_cursor: self.anim,
            anim_base: anim.start,
            anim_cell: cell,
            anim_hold: anim.holds[usize::from(cell)],
            throw_dir_kind: self.throw_dk,
            throw_damage: self.throw_mag,
            hit_box: self.hit_box,
            energy: self.energy,
            reach: self.reach,
            discs_out: self.discs_out,
            disc_cap: self.disc_cap,
            x_delta: self.x_delta,
            ..Player::default()
        }
    }
}

impl Disc {
    fn slot(&self) -> DiscSlot {
        DiscSlot {
            active: self.act,
            aim: if self.own == 0 {
                PlayerId::Two
            } else {
                PlayerId::One
            },
            hook: match self.hook {
                0 => SteerHook::None,
                0xa71a => SteerHook::AtP1,
                0xa7cc => SteerHook::AtP1Right,
                0xa78e => SteerHook::AtP1Wide,
                0xa7d8 => SteerHook::AtP2Wide,
                0xa816 => SteerHook::AtP2Deep,
                0xa88a => SteerHook::AtP2Right,
                other => panic!("unknown hook ${other:x}"),
            },
            world_x: self.wx,
            world_y: self.wy,
            world_z: self.wz,
            vel_x: self.vx,
            vel_y: self.vy,
            dir_kind: self.dk,
            damage: self.dmg,
        }
    }
}

fn input(byte: u8, previous: u8) -> Input {
    Input {
        dir: DirBits(byte & 0x0f),
        fire_edge: byte & 0x80 != 0 && previous & 0x80 == 0,
        fire_held: byte & 0x80 != 0,
    }
}

fn tiles(bank: &mut [Tile], cells: &[(u16, i16)]) {
    for (t, &(tile_type, hp)) in bank.iter_mut().zip(cells) {
        *t = Tile { tile_type, hp };
    }
}

/// Replay every run of `text`, comparing player 1 and its discs on every row.
/// `seen` gets each pair of consecutive rows once it has matched.
pub fn replay(text: &str, mut seen: impl FnMut(&Row, &Row)) -> usize {
    let rows: Vec<Row> = text
        .lines()
        .map(|l| serde_json::from_str(l).expect("row"))
        .collect();
    let mut st = GameState::default();
    let (mut joy, mut ai) = (0, 0);
    for (n, row) in rows.iter().enumerate() {
        let prev = n.checked_sub(1).map(|p| &rows[p]);
        let Some(prev) = prev.filter(|p| p.frame + 1 == row.frame) else {
            st = start(&rows[n..]);
            (joy, ai) = (row.joy_6c58, 0);
            continue;
        };
        step(&mut st, prev, row, &mut joy, &mut ai);
        seen(prev, row);
    }
    rows.len()
}

/// The state a run starts from: its first row. The run must begin with player 1
/// idle, since the pending state and the last throw's side are not recorded.
fn start(rows: &[Row]) -> GameState {
    let mut st = GameState::default();
    st.players[0] = rows[0].player[0].player();
    assert_eq!(st.players[0].anim_base, idle_anim(PlayerId::One).start);
    st.players[0].anim_hold = rows
        .iter()
        .take_while(|r| r.player[0].anim == rows[0].player[0].anim)
        .count() as u16;
    for (slot, d) in st.discs.iter_mut().zip(&rows[0].disc) {
        *slot = d.slot();
    }
    st
}

fn step(st: &mut GameState, prev: &Row, row: &Row, joy: &mut u8, ai: &mut u8) {
    tiles(&mut st.tiles, &prev.grid);
    tiles(&mut st.tiles_far, &prev.banks);
    st.players[1] = prev.player[1].player();
    for (slot, d) in st.discs.iter_mut().zip(&prev.disc) {
        if d.own == 0 {
            *slot = d.slot();
        }
    }
    let passes: Vec<[Input; 2]> = (0..row.updates)
        .map(|k| {
            let (one, two) = (row.pass_joy[k], row.pass_ai[k]);
            let both = [input(one, *joy), input(two, *ai)];
            (*joy, *ai) = (one, two);
            both
        })
        .collect();
    st.tick_frame(&passes, row.outer);

    let (w, g) = (&row.player[0], &st.players[0]);
    assert_eq!(
        (
            g.state_index,
            g.facing,
            g.world_x,
            g.world_y,
            g.grid_cell,
            g.anim_cursor,
            g.x_delta,
            g.hit_box,
            g.discs_out,
            g.disc_cap,
            g.energy,
        ),
        (
            w.state,
            w.facing,
            w.x,
            w.y,
            w.cell,
            w.anim,
            w.x_delta,
            w.hit_box,
            w.discs_out,
            w.disc_cap,
            w.energy,
        ),
        "player 1 at frame {}",
        row.frame
    );
    for (i, (slot, d)) in st.discs.iter().zip(&row.disc).enumerate() {
        if d.own != 0 && d.act != 0 {
            // A retired slot's countdown byte is not compared: the original
            // lowers it in the render pass, once per iteration and sometimes a
            // row late, and disc-core lowers it once per update pass.
            let mut want = d.slot();
            if want.active != ACTIVE_LIVE {
                assert_ne!(slot.active, ACTIVE_LIVE, "disc {i} at frame {}", row.frame);
                want.active = slot.active;
            }
            assert_eq!(*slot, want, "disc {i} at frame {}", row.frame);
        }
    }
}
