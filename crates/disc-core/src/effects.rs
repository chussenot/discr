//! What the original keeps for pictures that outlive the event that made them:
//! the discs' trails, the marks of a disc or a player against a wall, the far
//! wall's flashes, the barrier's animation cursor, and which routine draws each
//! player. Nothing here changes how a match plays.
//!
//! The original advances these inside its draw routines, once per iteration of
//! the main loop (`$12b2a`, `$14d74`, `$12438`), so [`Effects::age`] runs at
//! the start of an iteration and [`Effects::drawn`] at its end, and `age` is
//! the age of the picture on the screen. Recorded in
//! `tests/fixtures/effect_frames.ndjson`, and compared iteration by iteration
//! over whole runs with `tests/fixtures/effect_runs.ndjson`.
//!
//! The original also ends a mark at its first picture that is off the screen
//! (`$12c00`, `$12ac8`), which frees the slot early: [`first_picture_off`].
//!
//! ```text
//! $a518-$a530  the disc's two trail records take the last pass's position
//! $a6be        a disc that struck a wall leaves a mark     -> $aae8, $722e
//! $a3ba        ...and the near wall flashes a rectangle    -> $a434, $770e
//! $a0c0        a far tile that stands after a hit flashes  -> $9eea, $769e
//! $f74e ...    a player walking into the side limit marks it, $aae8 too
//! $11242 ...   a player struck walking turns silhouette, a faller sinks
//! ```

use crate::{DISC_SLOTS, DiscSlot, Player, PlayerId, Tile, WALK_X_MAX, WALK_X_MIN, player};

/// The slots of `$722e`.
pub const IMPACT_SLOTS: usize = 6;
/// The slots of `$770e`.
pub const NEAR_HIT_SLOTS: usize = 4;
/// Iterations an [`Impact`] is on screen: five pictures of three each.
pub const IMPACT_SHOWN: u8 = 15;
/// The age at which its slot is free again (`$a` of the slot: `$ff + 3`).
const IMPACT_FREE: u8 = 17;
/// Iterations each of a mark's five pictures stays (`+$14` of the slot).
pub const IMPACT_HOLD: u8 = IMPACT_SHOWN / 5;
/// Iterations a [`NearHit`] is on screen (`$5efc`).
pub const NEAR_HIT_SHOWN: u8 = 4;
/// The age at which its slot is free again.
const NEAR_HIT_FREE: u8 = 6;
/// The slots of `$769e`.
pub const TILE_FLASH_SLOTS: usize = 4;
/// Iterations a [`TileFlash`] shows the flash: the four entries of its list.
pub const TILE_FLASH_PICTURES: u8 = 4;
/// The age at which its slot is free: after the flash the slot writes the new
/// picture twice, once per screen buffer (`$14ebe`, `$ff + 3`).
const TILE_FLASH_FREE: u8 = TILE_FLASH_PICTURES + 2;
/// Cells of the far wall that show a picture, 1..=8.
const WALL_CELLS: usize = 9;
/// The height a walking player's mark is put at, `$f6f6`.
const BUMP_HEIGHT: i16 = 0x50;
/// The x it is put at on the right wall, `$fbfa`. On the left it is 0.
const BUMP_RIGHT_X: i16 = 0x9f;

/// Which wall a mark is on: the animation list it plays.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Wall {
    /// `$4f00`, the left and right walls.
    Side,
    /// `$4eb6`, player 2's wall.
    Far,
    /// `$4f4a`, player 1's wall, behind the viewer.
    Near,
}

/// A mark on a wall, one slot of `$722e`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Impact {
    pub wall: Wall,
    /// The point in the world it is drawn at.
    pub x: i16,
    pub height: i16,
    pub depth: i16,
    /// `+$04`: at 0 it is drawn over the players, otherwise under them and
    /// only where no floor tile is.
    pub layer: i16,
    /// Iterations since it was made.
    pub age: u8,
}

/// The picture (0..=4) at which the original finds `mark` off the screen and
/// ends it, if any: `$12a0c` (a mark with no layer) tests `x + dx` against 0
/// and 300, `$12b2a` (a layered one) `x + dx` and `y + dy` against 0 only.
///
/// The point projected (`CONVERTX.DAT`) plus the pictures' offsets (`$4eb6`,
/// `$4f00`, `$4f4a`), worked out here for every place a mark is made: heights
/// never matter (from 60 up no line comes out negative), a mark on the far wall
/// is always on screen, and elsewhere it is the marks near the front corners.
/// `disc-app`'s test `the_marks_the_core_cuts_are_the_art_s` holds this to
/// the game's tables.
#[must_use]
pub fn first_picture_off(mark: &Impact) -> Option<u8> {
    match (mark.wall, mark.x) {
        // The left wall projects to x = 1 + 2 * depth, and picture n is
        // drawn 2, 4, 6, 8 left of it from picture 1 on.
        (Wall::Side, 0) => u8::try_from(mark.depth)
            .ok()
            .filter(|&d| d < 4)
            .map(|d| d + 1),
        // The right wall at the front is past 300; only `$12a0c` minds.
        (Wall::Side, _) => (mark.layer == 0 && mark.depth == 0).then_some(0),
        (Wall::Near, x @ 0..=3) => Some(x as u8),
        (Wall::Near, 4..=6) => Some(4),
        (Wall::Near, 152..) => Some(0),
        _ => None,
    }
}

/// The near wall's flash, one slot of `$770e`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NearHit {
    /// 1..=8, the cell of the near floor the disc struck.
    pub cell: u8,
    /// That cell's type word when it was struck, which picks the colour.
    pub tile_type: u16,
    /// Iterations since it was made.
    pub age: u8,
}

/// A far wall tile that was hit and stands: a surviving hit, a hit on an
/// indestructible tile or the claim of a bonus, one slot of `$769e`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TileFlash {
    /// 1..=8.
    pub cell: u8,
    /// The tile as it was: on the iteration of the hit the screen still shows
    /// its picture.
    pub before: Tile,
    /// The tile as the hit left it: its type picks the flash, and its picture
    /// follows the flash.
    pub after: Tile,
    /// Iterations since the one that hit.
    pub age: u8,
}

/// Where a disc was one or two passes ago.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Ghost {
    pub x: i16,
    pub height: i16,
    pub depth: i16,
    /// The disc's owner then (`disc+$11`), which picks the colour.
    pub owner: PlayerId,
    /// The depth that picks its size. Both trails take the disc's last one:
    /// `$a510`-`$a520` read `disc+$1a` for both.
    pub size_depth: i16,
}

/// What one disc's step put against a wall.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Strike {
    /// The mark's wall and its `+$04`; `None` where a tile took the hit.
    pub mark: Option<(Wall, i16)>,
    /// The near wall's flash: cell and tile type.
    pub near_hit: Option<(u8, u16)>,
    /// A far wall tile that was there: cell, the tile before and after.
    pub tile: Option<(u8, Tile, Tile)>,
}

/// A player struck in one of these states is drawn as a silhouette
/// (`$111da`-`$11208`, `$ca12`-`$ca40`): the walks and turns.
const fn walking(state: u8) -> bool {
    matches!(state, 1..=4 | 0x15 | 0x16)
}
/// The draw hook's counter for a silhouette (`move.w #$4`, `$1124a`,
/// `$ca82`): it is drawn this often plus one.
const SILHOUETTE_COUNT: i16 = 4;
/// Lines a faller drops per draw (`addq.w #2`).
const SINK_STEP: i16 = 2;

/// Player 2's faller is drawn down to this many lines under the projected
/// point: `$6d58`, the point plus `$1a`.
const FAR_SINK_LIMIT: i16 = 26;
/// The line offset (`+$08` of the frame block) of each cell of player 2's four
/// falling sequences. It is all the clip against [`FAR_SINK_LIMIT`] needs,
/// both sides being measured from the projected point.
const FAR_FALL_DY: [(u32, [i16; 6]); 4] = [
    (0x49a6, [-26, -25, -27, -26, -27, -25]),
    (0x49ce, [-25, -24, -26, -25, -26, -27]),
    (0x49f6, [-22, -25, -22, -24, -24, -22]),
    (0x4a1e, [-22, -25, -22, -24, -24, -22]),
];

/// Whether player 2, `sunk` lines into its fall, is below the clip: the hook
/// then draws nothing and leaves its counter (`$1435c`-`$143ac`). Player 1's
/// clip is the bottom of the picture (`$6cd8`, line 200), which no fall
/// reaches.
fn under_the_floor(player: &Player, sunk: i16) -> bool {
    FAR_FALL_DY
        .iter()
        .find(|(start, _)| *start == player.anim_base)
        .and_then(|(_, dy)| dy.get(usize::from(player.anim_shown)))
        .is_some_and(|dy| dy + sunk >= FAR_SINK_LIMIT)
}

/// Which routine draws a player: the long at `$6cce` / `$6d4e`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Hook {
    /// `$12d30`, `$14072`: the shadow and the picture.
    #[default]
    Standing,
    /// `$130da`, `$141f6`.
    Silhouette,
    /// `$1334a` and `$14324` sink behind the floor; `$138e4` and `$1455c`
    /// in front of it.
    Sinking { behind_floor: bool },
}

/// What the last draw of a player showed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Shown {
    /// The shadow and the picture.
    #[default]
    Standing,
    /// The shadow and the picture's shape in one colour.
    Silhouette,
    /// The picture `drop` lines lower, and no shadow.
    Sinking { drop: i16, behind_floor: bool },
}

/// How a player is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Body {
    pub hook: Hook,
    /// `$6cd2` / `$6d52`: draws left of a silhouette, lines sunk by a faller.
    pub counter: i16,
    pub shown: Shown,
}

/// All of them.
#[derive(Clone, PartialEq, Eq, Debug, Default, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Effects {
    /// Per disc slot, the depth at its last projection, which picks the
    /// disc's size (`disc+$1a`, set at `$a70c`). A serve projects the new disc
    /// but leaves this, so on that frame it has the size of the slot's last
    /// disc. **ST bug**, kept.
    pub size_depth: [i16; DISC_SLOTS],
    /// Per disc slot, one and two passes ago; `None` where the disc was not
    /// simulated then.
    pub trail: [[Option<Ghost>; 2]; DISC_SLOTS],
    pub impacts: [Option<Impact>; IMPACT_SLOTS],
    pub near_hits: [Option<NearHit>; NEAR_HIT_SLOTS],
    pub tile_flashes: [Option<TileFlash>; TILE_FLASH_SLOTS],
    /// By cell, a far wall tile destroyed on this iteration, as it was. Its
    /// picture stays up until the collapse draws over it on the next one.
    pub broken: [Option<Tile>; WALL_CELLS],
    /// How often the barrier has been drawn since it appeared: its animation
    /// cursor `$6e18`.
    pub barrier_draws: u32,
    /// `$6c97`: the two players of a series have exchanged sides. The front
    /// end sets it; only the colours depend on it.
    pub exchanged: bool,
    /// Indexed by [`PlayerId::index`].
    pub bodies: [Body; 2],
    /// The long at `$7718`, the screen address of the near wall's first flash
    /// slot, is not zero: set by each picture it draws (`$14d92`, `$14e38`)
    /// and cleared by the first draw after the last (`$14d80`, `$14e26`).
    /// `$a4d6` clears only the slot's state byte, so it can outlive the slot.
    /// The opponent reads it as a tile's hit points ([`crate::ai`]).
    pub near_address_set: bool,
    /// The third slot of `$770e` has been used: its routine pointer at
    /// `$7738` stays in RAM. The opponent reads that too.
    pub near_third_used: bool,
    /// The fourth slot of `$769e` has been used: the list pointer it left at
    /// `$76d6` stays in RAM, and its low word, never zero in the low bits, is
    /// what the opponent reads as a tile's hit points.
    pub flash_fourth_used: bool,
}

impl Effects {
    /// `$a4f0`-`$a530`, before a disc's step, in every pass.
    pub fn trail_pass(&mut self, slot: usize, disc: &DiscSlot) {
        let trail = &mut self.trail[slot];
        if !disc.occupied() {
            *trail = [None; 2];
            return;
        }
        let size_depth = self.size_depth[slot];
        trail[1] = trail[0].map(|ghost| Ghost {
            size_depth,
            ..ghost
        });
        trail[0] = disc.simulated().then_some(Ghost {
            x: disc.world_x,
            height: disc.world_y,
            depth: disc.world_z,
            owner: disc.aim,
            size_depth,
        });
    }

    /// `$a668`-`$a70c`, after a simulated disc's step.
    pub fn projected(&mut self, slot: usize, disc: &DiscSlot) {
        if disc.occupied() {
            self.size_depth[slot] = disc.world_z;
        }
    }

    /// The pictures of a disc's `strike`, `disc` as the step left it.
    pub fn strike(&mut self, strike: Strike, disc: &DiscSlot) {
        if let Some((wall, layer)) = strike.mark {
            self.mark(wall, (disc.world_x, disc.world_y, disc.world_z), layer);
        }
        if let Some((cell, tile_type)) = strike.near_hit {
            // $a436: the first free slot; none free, no picture.
            if let Some(i) = self.near_hits.iter().position(Option::is_none) {
                self.near_third_used |= i == 2;
                self.near_hits[i] = Some(NearHit {
                    cell,
                    tile_type,
                    age: 0,
                });
            }
        }
        if let Some((cell, before, after)) = strike.tile {
            if after.walkable() {
                // $9eea: the first free slot; none free, no flash.
                if let Some((i, slot)) = self
                    .tile_flashes
                    .iter_mut()
                    .enumerate()
                    .find(|(_, s)| s.is_none_or(|f| f.age >= TILE_FLASH_FREE))
                {
                    self.flash_fourth_used |= i == 3;
                    *slot = Some(TileFlash {
                        cell,
                        before,
                        after,
                        age: 0,
                    });
                }
            } else if let Some(broken) = self.broken.get_mut(usize::from(cell)) {
                *broken = Some(before);
            }
        }
    }

    /// A player pushed against a side limit marks that wall.
    pub fn bump(&mut self, right: bool, depth: i16) {
        let x = if right { BUMP_RIGHT_X } else { 0 };
        self.mark(Wall::Side, (x, BUMP_HEIGHT, depth), depth);
    }

    /// `$aae8`: the first free slot; none free, no mark.
    fn mark(&mut self, wall: Wall, (x, height, depth): (i16, i16, i16), layer: i16) {
        if let Some(slot) = self.impacts.iter_mut().find(|s| s.is_none()) {
            *slot = Some(Impact {
                wall,
                x,
                height,
                depth,
                layer,
                age: 0,
            });
        }
    }

    /// A disc struck `who`, who is in `state`.
    pub fn struck(&mut self, who: PlayerId, state: u8) {
        if walking(state) {
            let body = &mut self.bodies[who.index()];
            body.hook = Hook::Silhouette;
            body.counter = SILHOUETTE_COUNT;
        }
    }

    /// Around a player's dispatch: what the handlers do to the draw hook. Each
    /// site that enters state 31 installs its own routine and clears the
    /// counter; entering the victory sequence clears the counter alone
    /// (`$f168`, `$ac14`).
    pub fn dispatched(&mut self, who: PlayerId, before: &Player, after: &Player) {
        let entered = |state| after.state_index == state && before.state_index != state;
        if entered(player::STATE_WON) {
            self.bodies[who.index()].counter = 0;
        }
        if !entered(player::STATE_FALLING) {
            return;
        }
        // Told apart by the sequence the site starts, `+$0c` of the block.
        let behind_floor = match (who, after.anim_base) {
            // $10bfa: walked off the near edge.
            (PlayerId::One, 0x2fba) => false,
            (PlayerId::One, _) => true,
            // The stumbles, $bf6e and $c02a.
            (PlayerId::Two, 0x49f6 | 0x4a1e) => true,
            // Off the back walking ($c43a); knocked over it ($bece) is not.
            (PlayerId::Two, 0x49ce) => before.state_index != player::STATE_STRUCK_UP,
            (PlayerId::Two, _) => false,
        };
        self.sink(who, behind_floor);
    }

    /// The floor under `who` vanished (`$10fb6`, `$c804`): the row picks the
    /// routine.
    pub fn floor_gone(&mut self, who: PlayerId, cell: u16) {
        self.sink(who, (cell >= 13) == (who == PlayerId::One));
    }

    fn sink(&mut self, who: PlayerId, behind_floor: bool) {
        let body = &mut self.bodies[who.index()];
        body.hook = Hook::Sinking { behind_floor };
        body.counter = 0;
    }

    /// The players' draw of an iteration. A player whose end sequence is over
    /// is not drawn and its counter stands still (`$6cab`).
    ///
    /// Player 2 first, the farther one, which is the order the depth sort gives
    /// (`$9d9c`). Player 1's sinking draw steps player 2's counter as well as
    /// its own (`$13418`, `$139a4`). **ST bug**, kept.
    pub fn draw_bodies(&mut self, players: &[Player; 2]) {
        for who in [PlayerId::Two, PlayerId::One] {
            if players[who.index()].end_done {
                continue;
            }
            let body = &mut self.bodies[who.index()];
            match body.hook {
                Hook::Standing => body.shown = Shown::Standing,
                Hook::Silhouette => {
                    body.shown = Shown::Silhouette;
                    body.counter -= 1;
                    if body.counter < 0 {
                        body.hook = Hook::Standing;
                    }
                }
                Hook::Sinking { behind_floor } => {
                    body.shown = Shown::Sinking {
                        drop: body.counter,
                        behind_floor,
                    };
                    if who == PlayerId::Two && under_the_floor(&players[1], body.counter) {
                        continue;
                    }
                    body.counter += SINK_STEP;
                    if who == PlayerId::One {
                        self.bodies[1].counter += SINK_STEP;
                    }
                }
            }
        }
    }

    /// The start of a main-loop iteration: what is up grows one older, and
    /// what is over leaves its slot.
    pub fn age(&mut self) {
        for slot in &mut self.impacts {
            if let Some(mark) = slot {
                mark.age += 1;
                // A mark cut at picture n is drawn last on iteration
                // `IMPACT_HOLD * n` (its state goes to 1, not 2); its slot is
                // free for the passes two iterations on.
                let cut = first_picture_off(mark).map(|n| IMPACT_HOLD * n + 2);
                if mark.age >= cut.unwrap_or(IMPACT_FREE) {
                    *slot = None;
                }
            }
        }
        for slot in &mut self.near_hits {
            if let Some(hit) = slot {
                hit.age += 1;
                if hit.age >= NEAR_HIT_FREE {
                    *slot = None;
                }
            }
        }
        for slot in &mut self.tile_flashes {
            if let Some(flash) = slot {
                flash.age += 1;
                if flash.age > TILE_FLASH_FREE {
                    *slot = None;
                }
            }
        }
        self.broken = [None; WALL_CELLS];
    }

    /// The draw of an iteration: `$12438` steps the barrier's animation each
    /// time it draws it, which it does while `$6e17` is `$ff`.
    pub fn drawn(&mut self, barrier: u8) {
        if let Some(hit) = self.near_hits[0] {
            self.near_address_set = hit.age < NEAR_HIT_SHOWN;
        }
        match barrier {
            0 => self.barrier_draws = 0,
            0xff => self.barrier_draws += 1,
            _ => {}
        }
    }
}

/// The wall a dispatch pushed a player against: `Some(true)` the right one.
/// `before` and `after` are the player around it.
///
/// The original calls `$aae8` where it clamps X, in the walks (`$f74e`,
/// `$f964`) and the depth moves (`$fc56`-`$ff98`), and every one of them goes
/// on to the stumble (`bra $f9f6`). A stumble before a hole takes its step
/// back instead, and no hole's edge is at X 8 or 152.
#[must_use]
pub fn side_bump(before: &Player, after: &Player) -> Option<bool> {
    let stumbled = |state| after.state_index == state && before.state_index != state;
    if stumbled(player::STATE_STUMBLE_LEFT) && after.world_x == WALK_X_MIN {
        return Some(false);
    }
    (stumbled(player::STATE_STUMBLE_RIGHT) && after.world_x == WALK_X_MAX).then_some(true)
}
