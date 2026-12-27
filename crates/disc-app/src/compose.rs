//! A match as one native frame: the original's backdrop and palette, and on
//! them what the front end can draw so far.
//!
//! **Placeholders.** Floors, walls, player positions and discs are not the
//! original's yet: groups 3 to 5 of `faithful-arena-rendering` replace them.
//! They are placed over the screen areas the original uses for each, without
//! interpolation between ticks.

use disc_core::{GameState, TILE_TYPE_DESTROYED, tile};

use crate::backdrop::Backdrop;
use crate::frame::{Fade, Frame, HEIGHT};
use crate::gfx::{SpriteAtlas, TileAtlas, TileShape};

/// A bank is eight tiles held twice (`tile.rs`): four columns, two rows.
const BANK_COLS: usize = 4;
/// The eight entries of a bank that carry the damage.
const BANK_REAL_CELLS: usize = 8;

/// Where a player's world-Y places it on its floor: assumed ranges, not
/// decoded ones. Player 1's is small (2..25), player 2's sits much higher
/// (50..90), so one range for both would pin player 2 to an edge.
const PLAYER_Y_RANGE: [(i16, i16); 2] = [(0, 32), (32, 90)];

/// The screen rows of each player's floor, as the original's tiles lie
/// (`$121d0`): first line and height of the whole 2x4 field.
const FLOORS: [(i32, i32); 2] = [(157, 41), (111, 13)];
/// Left edge and width of each row of each floor, near row last.
const FLOOR_ROWS: [[(i32, i32); 2]; 2] = [[(48, 224), (0, 320)], [(92, 138), (82, 154)]];
/// Top left of the far wall's tiles; each is one 32x16 icon.
const FAR_WALL: (i32, i32) = (96, 75);
const FAR_WALL_PITCH: i32 = 17;

/// The frame of a match. While `opening` runs, every line has its colours;
/// after it the original's bands apply.
pub fn match_frame(
    state: &GameState,
    backdrop: &Backdrop,
    sprites: &SpriteAtlas,
    icons: &TileAtlas,
    opening: Option<&Fade>,
) -> Frame {
    let mut frame = backdrop.frame();
    if let Some(fade) = opening.filter(|f| f.running()) {
        frame.palette = [fade.colours; HEIGHT];
    }

    floor(&mut frame, &state.tiles_far, FLOORS[1], FLOOR_ROWS[1]);
    far_wall(&mut frame, state, icons);
    floor(&mut frame, &state.tiles, FLOORS[0], FLOOR_ROWS[0]);

    // Far player first, so the near one covers them.
    for i in [1, 0] {
        let player = &state.players[i];
        let t = y_in_band(player.world_y, PLAYER_Y_RANGE[i]);
        let (top, height) = FLOORS[i];
        let feet = top + (t * (height - 1) as f32) as i32;
        let x = if i == 0 {
            2 * i32::from(player.world_x)
        } else {
            FLOOR_ROWS[1][1].0 + i32::from(player.world_x)
        };
        match sprites.picture(player) {
            Some(p) => frame.blit(
                x - i32::from(p.width) / 2,
                feet - i32::from(p.height),
                p.width,
                &p.indices,
            ),
            None => frame.fill(x - 4, feet - 20, 8, 20, 1),
        }
    }

    discs(&mut frame, state);
    frame
}

/// A flat quadrilateral stand-in per intact tile, in two colours.
fn floor(
    frame: &mut Frame,
    bank: &[disc_core::Tile; disc_core::TILE_CELLS],
    (top, height): (i32, i32),
    rows: [(i32, i32); 2],
) {
    // Entry 0 is not a tile: cell numbers run from 1.
    for (i, t) in bank.iter().skip(1).take(BANK_REAL_CELLS).enumerate() {
        if t.tile_type == TILE_TYPE_DESTROYED {
            continue;
        }
        let (row, column) = (i / BANK_COLS, i % BANK_COLS);
        let (left, width) = rows[row];
        let cell = width / BANK_COLS as i32;
        let colour = if (row + column) % 2 == 0 { 8 } else { 4 };
        frame.fill(
            left + column as i32 * cell + 1,
            top + row as i32 * height / 2 + 1,
            cell - 2,
            height / 2 - 2,
            colour,
        );
    }
}

/// The DALLES01 icons of the far wall. A destroyed tile leaves the backdrop;
/// a collapsing one flickers.
fn far_wall(frame: &mut Frame, state: &GameState, icons: &TileAtlas) {
    let bank = state.tiles_far.iter().skip(1).take(BANK_REAL_CELLS);
    for (i, t) in bank.enumerate() {
        // `tile.rs`: the collapse of tile `i` targets its copy, 8 cells on.
        let collapsing = state
            .collapse_far
            .iter()
            .flatten()
            .any(|c| c.cell == i + 1 + tile::WALK_COPY_OFFSET);
        if (t.tile_type == TILE_TYPE_DESTROYED && !collapsing)
            || (collapsing && state.frame % 6 >= 3)
        {
            continue;
        }
        let x = FAR_WALL.0 + (i % BANK_COLS) as i32 * 32;
        let y = FAR_WALL.1 + (i / BANK_COLS) as i32 * FAR_WALL_PITCH;
        // Bit 7 of the HP word is the bonus flag, not damage.
        match icons.picture(tile_shape_for_hp(t.hp & 0x7f)) {
            Some(p) => frame.blit(x, y, p.width, &p.indices),
            None => frame.fill(x + 1, y + 1, 30, 14, 9),
        }
    }
}

/// Squares, smaller with depth (the original projects discs through tables at
/// `$a6b2`, group 3).
fn discs(frame: &mut Frame, state: &GameState) {
    // `disc+$10` bit 7: the ST simulates a record only while it is set.
    for disc in state.discs.iter().filter(|d| d.simulated()) {
        let z = f32::from(disc.world_z) / f32::from(disc_core::disc::Z_FAR).max(1.0);
        let z = z.clamp(0.0, 1.0);
        let near_x = 2.0 * f32::from(disc.world_x);
        let far_x = FLOOR_ROWS[1][1].0 as f32 + f32::from(disc.world_x);
        let x = near_x + (far_x - near_x) * z;
        let y = 140.0 - 45.0 * z + (f32::from(disc.world_y) - 40.0) * 0.25;
        let size = 8 - (5.0 * z) as i32;
        frame.fill(x as i32 - size / 2, y as i32 - size / 2, size, size, 4);
    }
}

/// Which DALLES01 shape stands for `hp`. **A display heuristic, not a decoded
/// fact**: the manual describes a wear cycle across these six shapes; the
/// original's own rule is group 4's to measure.
fn tile_shape_for_hp(hp: i16) -> TileShape {
    TileShape::ALL[hp.clamp(0, 5) as usize]
}

/// `0.0` at `range.0`, `1.0` at `range.1`.
fn y_in_band(world_y: i16, (min, max): (i16, i16)) -> f32 {
    if max <= min {
        return 0.0;
    }
    ((f32::from(world_y) - f32::from(min)) / f32::from(max - min)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bank_is_four_columns_of_two_rows() {
        assert_eq!(2 * BANK_COLS, BANK_REAL_CELLS);
        assert_eq!(BANK_REAL_CELLS, tile::WALK_COPY_OFFSET);
    }

    #[test]
    fn each_player_s_range_spans_its_floor() {
        for range in PLAYER_Y_RANGE {
            assert_eq!(y_in_band(range.0 - 1, range), 0.0);
            assert_eq!(y_in_band(range.1 + 1, range), 1.0);
        }
    }
}
