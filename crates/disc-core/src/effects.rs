//! What the original keeps for pictures that outlive the event that made them:
//! the discs' trails, the marks of a disc or a player against a wall, and the
//! barrier's animation cursor. Nothing here changes how a match plays.
//!
//! The original advances these inside its draw routines, once per iteration of
//! the main loop (`$12b2a`, `$14d74`, `$12438`), so [`Effects::age`] runs at
//! the start of an iteration and [`Effects::drawn`] at its end, and `age` is
//! the age of the picture on the screen. Recorded in
//! `tests/fixtures/effect_frames.ndjson`.
//!
//! ```text
//! $a518-$a530  the disc's two trail records take the last pass's position
//! $a6be        a disc that struck a wall leaves a mark     -> $aae8, $722e
//! $a3ba        ...and the near wall flashes a rectangle    -> $a434, $770e
//! $f74e ...    a player walking into the side limit marks it, $aae8 too
//! ```

use crate::{DISC_SLOTS, DiscSlot, Player, PlayerId, WALK_X_MAX, WALK_X_MIN, player};

/// The slots of `$722e`.
pub const IMPACT_SLOTS: usize = 6;
/// The slots of `$770e`.
pub const NEAR_HIT_SLOTS: usize = 4;
/// Iterations an [`Impact`] is on screen: five pictures of three each.
pub const IMPACT_SHOWN: u8 = 15;
/// The age at which its slot is free again (`$a` of the slot: `$ff + 3`).
const IMPACT_FREE: u8 = 17;
/// Iterations a [`NearHit`] is on screen (`$5efc`).
pub const NEAR_HIT_SHOWN: u8 = 4;
/// The age at which its slot is free again.
const NEAR_HIT_FREE: u8 = 6;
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
    /// How often the barrier has been drawn since it appeared: its animation
    /// cursor `$6e18`.
    pub barrier_draws: u32,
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
            if let Some(slot) = self.near_hits.iter_mut().find(|s| s.is_none()) {
                *slot = Some(NearHit {
                    cell,
                    tile_type,
                    age: 0,
                });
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

    /// The start of a main-loop iteration: what is up grows one older, and
    /// what is over leaves its slot.
    pub fn age(&mut self) {
        for slot in &mut self.impacts {
            if let Some(mark) = slot {
                mark.age += 1;
                if mark.age >= IMPACT_FREE {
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
    }

    /// The draw of an iteration: `$12438` steps the barrier's animation each
    /// time it draws it, which it does while `$6e17` is `$ff`.
    pub fn drawn(&mut self, barrier: u8) {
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
