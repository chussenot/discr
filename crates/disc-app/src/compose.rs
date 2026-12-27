//! A match as one native frame: the original's backdrop, tiles and palette,
//! and on them what the front end can draw so far.
//!
//! **Placeholders.** Player positions and discs are not the original's yet:
//! groups 3 and 5 of `faithful-arena-rendering` replace them. They are placed
//! over the screen areas the original uses for each, without interpolation
//! between ticks.

use disc_core::GameState;

use crate::backdrop::Backdrop;
use crate::frame::{Fade, Frame, HEIGHT};
use crate::gfx::SpriteAtlas;
use crate::marks;
use crate::tiles::{TileArt, WallHits};

/// The screen rows of each player's floor: first line and height.
const FLOORS: [(i32, i32); 2] = [(157, 41), (111, 13)];
/// Where the far floor's left edge lies.
const FAR_LEFT: i32 = 82;

/// Where a player's world-Y places it on its floor: assumed ranges, not
/// decoded ones. Player 1's is small (2..25), player 2's sits much higher
/// (50..90), so one range for both would pin player 2 to an edge.
const PLAYER_Y_RANGE: [(i16, i16); 2] = [(0, 32), (32, 90)];

/// The court of a match: backdrop, floors and far wall, with the original's
/// pixels. While `opening` runs, every line has its colours; after it the
/// original's bands apply.
pub fn court(
    state: &GameState,
    backdrop: &Backdrop,
    tiles: &TileArt,
    hits: &WallHits,
    opening: Option<&Fade>,
) -> Frame {
    let mut frame = backdrop.frame();
    if let Some(fade) = opening.filter(|f| f.running()) {
        frame.palette = [fade.colours; HEIGHT];
    }
    tiles.draw(&mut frame, state, hits);
    frame
}

/// The frame of a match: the [`court`] and on it the players and discs.
pub fn match_frame(
    state: &GameState,
    backdrop: &Backdrop,
    sprites: &SpriteAtlas,
    tiles: &TileArt,
    hits: &WallHits,
    opening: Option<&Fade>,
) -> Frame {
    let mut frame = court(state, backdrop, tiles, hits, opening);

    // Far player first, so the near one covers them.
    for i in [1, 0] {
        let player = &state.players[i];
        let t = y_in_band(player.world_y, PLAYER_Y_RANGE[i]);
        let (top, height) = FLOORS[i];
        let feet = top + (t * (height - 1) as f32) as i32;
        let x = if i == 0 {
            2 * i32::from(player.world_x)
        } else {
            FAR_LEFT + i32::from(player.world_x)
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
    marks::draw(&mut frame, state, tiles);
    frame
}

/// Squares, smaller with depth (the original projects discs through tables at
/// `$a6b2`, group 3).
fn discs(frame: &mut Frame, state: &GameState) {
    // `disc+$10` bit 7: the ST simulates a record only while it is set.
    for disc in state.discs.iter().filter(|d| d.simulated()) {
        let z = f32::from(disc.world_z) / f32::from(disc_core::disc::Z_FAR).max(1.0);
        let z = z.clamp(0.0, 1.0);
        let near_x = 2.0 * f32::from(disc.world_x);
        let far_x = FAR_LEFT as f32 + f32::from(disc.world_x);
        let x = near_x + (far_x - near_x) * z;
        let y = 140.0 - 45.0 * z + (f32::from(disc.world_y) - 40.0) * 0.25;
        let size = 8 - (5.0 * z) as i32;
        frame.fill(x as i32 - size / 2, y as i32 - size / 2, size, size, 4);
    }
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
    fn each_player_s_range_spans_its_floor() {
        for range in PLAYER_Y_RANGE {
            assert_eq!(y_in_band(range.0 - 1, range), 0.0);
            assert_eq!(y_in_band(range.1 + 1, range), 1.0);
        }
    }
}
