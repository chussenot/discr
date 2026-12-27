//! Bonus tiles and held powers, as **placeholders**: plain shapes that are not
//! the original's art (`faithful-arena-rendering` draws that).
//!
//! * A diamond on the far wall tile that carries the bonus. The other copy is on
//!   the wall behind the viewer, which is not on screen.
//! * For each fighter with a power, a row at the left edge (player 2's at the
//!   top, player 1's at the bottom): as many squares as the power's code, then
//!   a bar for what is left of it.

use disc_core::bonus::MARK;
use disc_core::{GameState, PlayerId};

use crate::frame::{Frame, HEIGHT};
use crate::tiles::TileArt;

/// The wall pictures are 32 by 16.
const TILE_CENTRE: (i32, i32) = (16, 8);
/// The diamond's half diagonal.
const RADIUS: i32 = 4;
/// Top row of each fighter's power, by [`PlayerId::index`].
const ROWS: [i32; 2] = [HEIGHT as i32 - 8, 2];
/// The bar's length when the power is new.
const BAR: i32 = 40;

/// Draw `state`'s bonus tile and held powers over `frame`.
pub fn draw(frame: &mut Frame, state: &GameState, tiles: &TileArt) {
    // Entries 1..=8 of the bank are the tiles; the rest are their walk copies.
    for (cell, tile) in state.tiles_far.iter().enumerate().take(9).skip(1) {
        if tile.hp & MARK == 0 {
            continue;
        }
        let Some((x, y)) = tiles.wall_origin(cell) else {
            continue;
        };
        let (x, y) = (x as i32 + TILE_CENTRE.0, y as i32 + TILE_CENTRE.1);
        for dy in -RADIUS..=RADIUS {
            let half = RADIUS - dy.abs();
            line(frame, x - half, y + dy, 2 * half + 1, 1);
        }
    }

    for who in [PlayerId::One, PlayerId::Two] {
        let held = state.bonus.held[who.index()];
        if held.code == 0 {
            continue;
        }
        let top = ROWS[who.index()];
        let code = i32::from(held.code.min(5));
        for n in 0..code {
            line(frame, 4 + 6 * n, top, 4, 4);
        }
        // Uses count from 5 or 3, frames from 500 or 1000.
        let left = if held.frames != 0 {
            i32::from(held.frames) * BAR / 1000
        } else {
            i32::from(held.uses) * BAR / 5
        };
        line(frame, 36, top + 1, left.clamp(1, BAR), 2);
    }
}

/// A rectangle in the brightest colour of its first line.
fn line(frame: &mut Frame, x: i32, y: i32, width: i32, height: i32) {
    let Some(palette) = usize::try_from(y).ok().and_then(|y| frame.palette.get(y)) else {
        return;
    };
    // An ST colour word: three bits each of red, green and blue.
    let light = |c: u16| (c >> 8 & 7) + (c >> 4 & 7) + (c & 7);
    let brightest = (0..16u8)
        .max_by_key(|&i| light(palette[usize::from(i)]))
        .unwrap_or(1);
    frame.fill(x, y, width, height, brightest);
}

#[cfg(test)]
mod tests {
    use super::*;
    use disc_core::bonus::{Held, SHIELD};

    #[test]
    fn nothing_is_marked_without_a_bonus() {
        let mut frame = Frame::new();
        let before = frame.pixels.clone();
        draw(&mut frame, &GameState::default(), &TileArt::default());
        assert_eq!(frame.pixels, before);
    }

    #[test]
    fn a_held_power_is_marked() {
        let mut frame = Frame::new();
        frame.palette = [[0; 16]; HEIGHT];
        for line in &mut frame.palette {
            line[3] = 0x777;
        }
        let mut state = GameState::default();
        state.bonus.held[PlayerId::Two.index()] = Held {
            code: SHIELD,
            uses: 0,
            frames: 500,
        };
        draw(&mut frame, &state, &TileArt::default());
        // Four squares and half a bar.
        let lit = frame.pixels.iter().filter(|&&p| p == 3).count();
        assert_eq!(lit, 4 * 4 * 4 + 20 * 2);
    }
}
