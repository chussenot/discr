//! What a held power does. OpenSpec change `bonus-system`, groups 4 and 5.
//!
//! [`crate::bonus`] says who holds what and for how long; the damage, throw and
//! reach sites ask here. Measured in `tests/fixtures/bonus_probes.ndjson`
//! (`tile_hit`, `body_hit`, `throw`, `reach`; oracle-only), replayed by
//! `tests/powers.rs`.
//!
//! ```text
//! $9f90 / $a282   code 3 skips the indestructible test
//! $9fe6.. / $a314 code 1 takes the tile's damage twice
//! $11178 / $c9b0  code 4 of the struck fighter takes nothing; else code 1 of
//!                 the thrower takes it twice
//! the 8 throws    code 2 replaces the depth speed with 5 toward the opponent
//! $cb56 / $1131a  code 5 replaces the reach with 50
//! ```

use crate::bonus::{self, Held};
use crate::tile::INDESTRUCTIBLE_HP;
use crate::{DiscSlot, Player, PlayerId};

/// The depth speed of a throw under [`bonus::FAST_THROW`], before its sign.
pub const FAST_SPEED: i16 = 5;

/// The reach under [`bonus::LONG_REACH`]. `$cb5e`, `subi.w #$32,D5`.
pub const LONG_REACH_DEPTH: i16 = 0x32;

/// Whether a disc of a holder of `power` takes hit points off a tile holding
/// `hp`. The caller has already skipped a destroyed cell.
#[must_use]
pub fn damages(power: Held, hp: i16) -> bool {
    hp != INDESTRUCTIBLE_HP || power.code == bonus::TILE_BREAKER
}

/// The hit points one disc of damage `damage` takes off a tile.
#[must_use]
pub fn tile_damage(power: Held, damage: i16) -> i16 {
    if power.code == bonus::DOUBLE_DAMAGE {
        damage.saturating_mul(2)
    } else {
        damage
    }
}

/// The energy a strike on `struck` costs, from the other fighter's disc.
#[must_use]
pub fn body_damage(held: &[Held; 2], struck: PlayerId, damage: i16) -> i16 {
    let i = struck.index();
    if held[i].code == bonus::SHIELD {
        0
    } else {
        tile_damage(held[1 - i], damage)
    }
}

/// The signed depth speed `who` throws at, `own` being the fighter's own
/// (`$6d0e` positive, `$6d8e` negative). It replaces the speed before the
/// throw looks at it, so the sideways step is the doubled one (`$c0d0`).
#[must_use]
pub fn throw_speed(power: Held, who: PlayerId, own: i16) -> i16 {
    match (power.code, who) {
        (bonus::FAST_THROW, PlayerId::One) => FAST_SPEED,
        (bonus::FAST_THROW, PlayerId::Two) => -FAST_SPEED,
        _ => own,
    }
}

/// How deep a disc is when the holder starts to meet it, `own` being
/// [`Player::reach`]. The catch window does not move (`$cb78`-`$cb8c`).
#[must_use]
pub fn reach(power: Held, own: i16) -> i16 {
    if power.code == bonus::LONG_REACH {
        LONG_REACH_DEPTH
    } else {
        own
    }
}

/// Run one fighter's hit test with both powers applied: the reach the test
/// reads and the damage the disc carries, both put back afterwards. The test
/// writes neither.
pub(crate) fn hit_with<T>(
    held: &[Held; 2],
    struck: PlayerId,
    player: &mut Player,
    disc: &mut DiscSlot,
    test: impl FnOnce(&mut Player, &mut DiscSlot) -> T,
) -> T {
    let (own_reach, own_damage) = (player.reach, disc.damage);
    player.reach = reach(held[struck.index()], own_reach);
    disc.damage = body_damage(held, struck, own_damage);
    let result = test(player, disc);
    player.reach = own_reach;
    disc.damage = own_damage;
    result
}
