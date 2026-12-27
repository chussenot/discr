//! A match as one native frame: the original's backdrop, tiles and palette,
//! and on them what the front end can draw so far.
//!
//! **Placeholders.** The discs are not the original's yet: group 5 of
//! `faithful-arena-rendering` replaces them. They are placed over the screen
//! areas the original uses, without interpolation between ticks.

use disc_core::GameState;

use crate::backdrop::Backdrop;
use crate::frame::{Fade, Frame, HEIGHT};
use crate::gfx::SpriteAtlas;
use crate::marks;
use crate::players;
use crate::tiles::{TileArt, WallHits};

/// Where the far floor's left edge lies.
const FAR_LEFT: i32 = 82;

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

    // The farther player, then the nearer, which covers it.
    let floor = tiles.floor_mask(state);
    let [far, near] = players::far_to_near(state);
    players::draw(&mut frame, state, far, sprites, &floor);
    // The barrier stands between the two (depth 40). That the ST draws it in
    // this order is assumed, not traced.
    tiles.draw_barrier(&mut frame, state);
    players::draw(&mut frame, state, near, sprites, &floor);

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
