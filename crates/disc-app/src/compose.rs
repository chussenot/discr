//! A match as one native frame: the original's backdrop, tiles, players,
//! discs, effects and status display, without interpolation between ticks.

use disc_core::GameState;
use disc_core::match_setup::Mode;

use crate::backdrop::Backdrop;
use crate::frame::{Fade, Frame, HEIGHT};
use crate::gfx::SpriteAtlas;
use crate::players;
use crate::status::{Name, StatusArt, Values};
use crate::tiles::TileArt;

/// The court of a match: backdrop, floors and far wall, with the original's
/// pixels. While `opening` runs, every line has its colours; after it the
/// original's bands apply.
pub fn court(
    state: &GameState,
    backdrop: &Backdrop,
    tiles: &TileArt,
    opening: Option<&Fade>,
) -> Frame {
    let mut frame = if state.match_record.mode == Mode::TwoPlayers {
        backdrop.series_frame(state.effects.exchanged)
    } else {
        backdrop.frame()
    };
    if let Some(fade) = opening.filter(|f| f.running()) {
        frame.palette = [fade.colours; HEIGHT];
    }
    tiles.draw(&mut frame, state);
    frame
}

/// The frame of a match: the [`court`] and on it what the main loop draws
/// after the simulation (`$96d8`-`$96fc`). `status` is the display's pictures
/// and the two names it shows.
pub fn match_frame(
    state: &GameState,
    backdrop: &Backdrop,
    sprites: &SpriteAtlas,
    tiles: &TileArt,
    opening: Option<&Fade>,
    status: (&StatusArt, [Name; 2]),
) -> Frame {
    let mut frame = court(state, backdrop, tiles, opening);
    let floor = tiles.floor_mask(state);
    let projection = &sprites.projection;

    // $ab42, $9c36.
    sprites
        .effects
        .draw_marks(&mut frame, state, false, projection, &floor);
    sprites.effects.draw_icon(&mut frame, state);
    // $9d9c.
    for item in far_to_near(state) {
        match item {
            Item::Disc(slot) => sprites
                .discs
                .draw(&mut frame, state, slot, projection, &floor),
            Item::Player(who) => players::draw(&mut frame, state, who, sprites, &floor),
            Item::Barrier => tiles.draw_barrier(&mut frame, state),
        }
    }
    // $ab64, $a484.
    sprites
        .effects
        .draw_marks(&mut frame, state, true, projection, &floor);
    sprites.effects.draw_near_hits(&mut frame, state);

    // $9970-$9a36, over everything.
    status.0.draw(&mut frame, &Values::of(state, status.1));
    frame
}

/// The depth the barrier is sorted at (`$9e34`).
const BARRIER_DEPTH: i16 = 40;

/// One entry of the original's list at `$731e`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Disc(usize),
    Player(usize),
    Barrier,
}

/// The discs, players and barrier in drawing order (`$9d9c`-`$9e76`): the
/// farthest first. The list holds the occupied disc slots, then player 1,
/// player 2 and the barrier, and of equal depths the later entry is drawn
/// first, so that a disc covers a player at its depth.
///
/// A slot with a trail counts as occupied: `$12582` takes the last step off a
/// retiring disc (`$10`) as it draws it, and disc-core before it is drawn.
fn far_to_near(state: &GameState) -> Vec<Item> {
    let discs = (0..state.discs.len())
        .filter(|&i| state.discs[i].occupied() || state.effects.trail[i] != [None; 2])
        .map(|i| (state.discs[i].world_z, Item::Disc(i)));
    let players = (0..2)
        .filter(|&who| !state.players[who].end_done)
        .map(|who| (state.players[who].world_y, Item::Player(who)));
    let barrier = (state.bonus.barrier != 0).then_some((BARRIER_DEPTH, Item::Barrier));
    let mut list: Vec<_> = discs.chain(players).chain(barrier).collect();
    list.reverse();
    // Stable: the later entry of a depth stays first.
    list.sort_by_key(|&(depth, _)| std::cmp::Reverse(depth));
    list.into_iter().map(|(_, item)| item).collect()
}

#[cfg(test)]
mod gate;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_farther_is_drawn_first_and_a_disc_covers_its_depth() {
        let mut state = GameState::default();
        (state.players[0].world_y, state.players[1].world_y) = (18, 54);
        for (i, depth) in [(0, 18), (1, 40), (2, 18)] {
            state.discs[i].active = 0xff;
            state.discs[i].world_z = depth;
        }
        state.bonus.barrier = 0xff;
        use Item::{Barrier, Disc, Player};
        assert_eq!(
            far_to_near(&state),
            [Player(1), Barrier, Disc(1), Player(0), Disc(2), Disc(0)]
        );
    }
}
