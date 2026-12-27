//! The 18 rule tables of player 2's AI, read out of the ST image.
//!
//! GENERATED from RAM, not typed: the longword list at `$e3f2` points at each
//! table, a row is 14 bytes (`priority:u8, threshold:u8, test, action,
//! identity`), and a zero word ends a table.  `$ce7e` picks one per round:
//! `$6da2 = ($e3f2)[$6c60 - 1]`, and `$6c60` is the opponent.
//!
//! 1..=15 are the fifteen roster opponents; 16 is empty (no AI at all, which
//! is what training mode's `$116c4 move.w #$10,$6c60` selects); 17 and 18 are
//! two short special-purpose lists.

use super::{Action, Latch, Row, Test};

const fn r(priority: u8, threshold: u8, test: Test, action: Action, latch: Latch) -> Row {
    Row {
        priority,
        threshold,
        test,
        action,
        latch,
    }
}

/// `$e43a`.
const T1: [Row; 6] = [
    r(50, 255, Test::Escape, Action::WalkTo, Latch::Move),
    r(30, 120, Test::Avoid, Action::WalkTo, Latch::Move),
    r(20, 200, Test::Strike, Action::StrikeNow, Latch::Strike),
    r(12, 255, Test::Shadow, Action::WalkWait, Latch::Shadow),
    r(9, 60, Test::ThrowBlind, Action::ThrowNow, Latch::Throw),
    r(8, 5, Test::WanderRandom, Action::WalkVia, Latch::Move),
];

/// `$e492`.
const T2: [Row; 9] = [
    r(50, 255, Test::Escape, Action::WalkTo, Latch::Move),
    r(30, 120, Test::Avoid, Action::WalkTo, Latch::Move),
    r(20, 100, Test::Strike, Action::StrikeNow, Latch::Strike),
    r(19, 100, Test::Intercept, Action::WalkStrike, Latch::Strike),
    r(12, 255, Test::Shadow, Action::WalkWait, Latch::Shadow),
    r(10, 20, Test::AimDirect, Action::WalkThrow, Latch::Throw),
    r(10, 60, Test::AimDirect, Action::RunThrow, Latch::Throw),
    r(9, 50, Test::ThrowBlind, Action::ThrowNow, Latch::Throw),
    r(8, 5, Test::WanderRandom, Action::WalkVia, Latch::Move),
];

/// `$e514`.
const T3: [Row; 9] = [
    r(50, 255, Test::Escape, Action::WalkTo, Latch::Move),
    r(30, 200, Test::Avoid, Action::WalkTo, Latch::Move),
    r(20, 150, Test::Strike, Action::StrikeNow, Latch::Strike),
    r(20, 150, Test::Intercept, Action::WalkStrike, Latch::Strike),
    r(20, 230, Test::Shadow, Action::WalkWait, Latch::Shadow),
    r(10, 60, Test::AimBackWall, Action::RunThrow, Latch::Throw),
    r(10, 20, Test::AimBackWall, Action::WalkThrow, Latch::Throw),
    r(9, 40, Test::ThrowBlind, Action::ThrowNow, Latch::Throw),
    r(8, 5, Test::WanderRandom, Action::WalkVia, Latch::Move),
];

/// `$e596`.
const T4: [Row; 11] = [
    r(50, 255, Test::Escape, Action::WalkTo, Latch::Move),
    r(30, 255, Test::Avoid, Action::WalkTo, Latch::Move),
    r(20, 150, Test::Strike, Action::StrikeNow, Latch::Strike),
    r(20, 100, Test::Intercept, Action::WalkStrike, Latch::Strike),
    r(9, 10, Test::Reach, Action::WalkStrike, Latch::Strike),
    r(12, 230, Test::Shadow, Action::WalkWait, Latch::Shadow),
    r(10, 10, Test::AimAny, Action::WalkThrow, Latch::Throw),
    r(10, 50, Test::AimAny, Action::RunThrow, Latch::Throw),
    r(9, 50, Test::ThrowBlind, Action::ThrowNow, Latch::Throw),
    r(8, 10, Test::WanderWorn, Action::WalkVia, Latch::Move),
    r(8, 5, Test::WanderRandom, Action::WalkVia, Latch::Move),
];

/// `$e634`.
const T5: [Row; 16] = [
    r(50, 255, Test::Escape, Action::WalkTo, Latch::Move),
    r(30, 255, Test::Avoid, Action::WalkTo, Latch::Move),
    r(20, 170, Test::Strike, Action::StrikeNow, Latch::Strike),
    r(20, 120, Test::Intercept, Action::WalkStrike, Latch::Strike),
    r(9, 30, Test::Reach, Action::WalkStrike, Latch::Strike),
    r(12, 230, Test::Shadow, Action::WalkWait, Latch::Shadow),
    r(10, 30, Test::AimAny, Action::WalkThrow, Latch::Throw),
    r(10, 70, Test::AimAny, Action::RunThrow, Latch::Throw),
    r(10, 10, Test::TileRandom, Action::WalkThrow, Latch::Throw),
    r(10, 30, Test::TileRandom, Action::RunThrow, Latch::Throw),
    r(10, 10, Test::TileUnderfoot, Action::WalkThrow, Latch::Throw),
    r(10, 30, Test::TileUnderfoot, Action::RunThrow, Latch::Throw),
    r(9, 60, Test::ThrowBlind, Action::ThrowNow, Latch::Throw),
    r(8, 10, Test::Wander, Action::WalkVia, Latch::Move),
    r(8, 8, Test::WanderWorn, Action::WalkVia, Latch::Move),
    r(8, 5, Test::WanderRandom, Action::WalkVia, Latch::Move),
];

/// `$e718`.
const T6: [Row; 18] = [
    r(50, 255, Test::Escape, Action::WalkTo, Latch::Move),
    r(30, 255, Test::Avoid, Action::WalkTo, Latch::Move),
    r(20, 200, Test::Strike, Action::StrikeNow, Latch::Strike),
    r(20, 150, Test::Intercept, Action::WalkStrike, Latch::Strike),
    r(9, 70, Test::Reach, Action::WalkStrike, Latch::Strike),
    r(12, 230, Test::Shadow, Action::WalkWait, Latch::Shadow),
    r(10, 10, Test::TileBonus, Action::WalkThrow, Latch::Throw),
    r(10, 30, Test::TileBonus, Action::RunThrow, Latch::Throw),
    r(10, 30, Test::TileWeakest, Action::WalkThrow, Latch::Throw),
    r(10, 50, Test::TileWeakest, Action::RunThrow, Latch::Throw),
    r(10, 40, Test::TileRandom, Action::WalkThrow, Latch::Throw),
    r(10, 60, Test::TileRandom, Action::RunThrow, Latch::Throw),
    r(10, 70, Test::AimAny, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::AimAny, Action::RunThrow, Latch::Throw),
    r(9, 60, Test::ThrowBlind, Action::ThrowNow, Latch::Throw),
    r(8, 10, Test::Wander, Action::WalkVia, Latch::Move),
    r(8, 8, Test::WanderWorn, Action::WalkVia, Latch::Move),
    r(8, 5, Test::WanderRandom, Action::WalkVia, Latch::Move),
];

/// `$e818`.
const T7: [Row; 18] = [
    r(50, 255, Test::Escape, Action::WalkTo, Latch::Move),
    r(30, 255, Test::Avoid, Action::WalkTo, Latch::Move),
    r(20, 200, Test::Strike, Action::StrikeNow, Latch::Strike),
    r(20, 150, Test::Intercept, Action::WalkStrike, Latch::Strike),
    r(9, 30, Test::Bank, Action::WalkStrike, Latch::Strike),
    r(12, 230, Test::Shadow, Action::WalkWait, Latch::Shadow),
    r(10, 30, Test::TileBonus, Action::WalkThrow, Latch::Throw),
    r(10, 50, Test::TileBonus, Action::RunThrow, Latch::Throw),
    r(
        10,
        30,
        Test::TileWeakestAlt,
        Action::WalkThrow,
        Latch::Throw,
    ),
    r(10, 50, Test::TileWeakestAlt, Action::RunThrow, Latch::Throw),
    r(10, 70, Test::TileRandom, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileRandom, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::AimAny, Action::WalkThrow, Latch::Throw),
    r(10, 100, Test::AimAny, Action::RunThrow, Latch::Throw),
    r(9, 60, Test::ThrowBlind, Action::ThrowNow, Latch::Throw),
    r(8, 10, Test::Wander, Action::WalkVia, Latch::Move),
    r(8, 8, Test::WanderWorn, Action::WalkVia, Latch::Move),
    r(8, 5, Test::WanderRandom, Action::WalkVia, Latch::Move),
];

/// `$e918`.
const T8: [Row; 18] = [
    r(50, 255, Test::Escape, Action::WalkTo, Latch::Move),
    r(30, 255, Test::Avoid, Action::WalkTo, Latch::Move),
    r(20, 200, Test::Strike, Action::StrikeNow, Latch::Strike),
    r(20, 150, Test::Intercept, Action::WalkStrike, Latch::Strike),
    r(9, 50, Test::Bank, Action::WalkStrike, Latch::Strike),
    r(12, 230, Test::Shadow, Action::WalkWait, Latch::Shadow),
    r(10, 70, Test::TileBonus, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileBonus, Action::RunThrow, Latch::Throw),
    r(
        10,
        70,
        Test::TileWeakestAlt,
        Action::WalkThrow,
        Latch::Throw,
    ),
    r(10, 90, Test::TileWeakestAlt, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::TileUnderfoot, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileUnderfoot, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::AimAny, Action::WalkThrow, Latch::Throw),
    r(10, 100, Test::AimAny, Action::RunThrow, Latch::Throw),
    r(9, 60, Test::ThrowBlind, Action::ThrowNow, Latch::Throw),
    r(8, 10, Test::Wander, Action::WalkVia, Latch::Move),
    r(8, 8, Test::WanderWorn, Action::WalkVia, Latch::Move),
    r(8, 5, Test::WanderRandom, Action::WalkVia, Latch::Move),
];

/// `$ea18`.
const T9: [Row; 18] = [
    r(50, 255, Test::Escape, Action::WalkTo, Latch::Move),
    r(30, 255, Test::Avoid, Action::WalkTo, Latch::Move),
    r(20, 200, Test::Strike, Action::StrikeNow, Latch::Strike),
    r(20, 150, Test::Intercept, Action::WalkStrike, Latch::Strike),
    r(10, 70, Test::Bank, Action::WalkStrike, Latch::Strike),
    r(12, 230, Test::Shadow, Action::WalkWait, Latch::Shadow),
    r(10, 90, Test::TileBonus, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileBonus, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::TileByRow, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileByRow, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::AimByRow, Action::WalkThrow, Latch::Throw),
    r(10, 100, Test::AimByRow, Action::RunThrow, Latch::Throw),
    r(
        10,
        90,
        Test::TileWeakestAlt,
        Action::WalkThrow,
        Latch::Throw,
    ),
    r(10, 90, Test::TileWeakestAlt, Action::RunThrow, Latch::Throw),
    r(9, 60, Test::ThrowBlind, Action::ThrowNow, Latch::Throw),
    r(8, 10, Test::Wander, Action::WalkVia, Latch::Move),
    r(8, 8, Test::WanderWorn, Action::WalkVia, Latch::Move),
    r(8, 5, Test::WanderRandom, Action::WalkVia, Latch::Move),
];

/// `$eb18`.
const T10: [Row; 14] = [
    r(50, 255, Test::Escape, Action::WalkTo, Latch::Move),
    r(30, 255, Test::Avoid, Action::WalkTo, Latch::Move),
    r(20, 200, Test::Strike, Action::StrikeNow, Latch::Strike),
    r(20, 150, Test::Intercept, Action::WalkStrike, Latch::Strike),
    r(10, 70, Test::Bank, Action::WalkStrike, Latch::Strike),
    r(12, 230, Test::Shadow, Action::WalkWait, Latch::Shadow),
    r(10, 90, Test::TileBonus, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileBonus, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::TileCentre, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileCentre, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::AimAny, Action::WalkThrow, Latch::Throw),
    r(10, 100, Test::AimAny, Action::RunThrow, Latch::Throw),
    r(9, 60, Test::ThrowBlind, Action::ThrowNow, Latch::Throw),
    r(8, 30, Test::Wander, Action::WalkVia, Latch::Move),
];

/// `$ebe0`.
const T11: [Row; 14] = [
    r(50, 255, Test::Escape, Action::WalkTo, Latch::Move),
    r(30, 255, Test::Avoid, Action::WalkTo, Latch::Move),
    r(20, 200, Test::Strike, Action::StrikeNow, Latch::Strike),
    r(20, 150, Test::Intercept, Action::WalkStrike, Latch::Strike),
    r(11, 70, Test::Bank, Action::WalkStrike, Latch::Strike),
    r(12, 230, Test::Shadow, Action::WalkWait, Latch::Shadow),
    r(10, 90, Test::TileBonus, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileBonus, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::TileEscape, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileEscape, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::AimByRow, Action::WalkThrow, Latch::Throw),
    r(10, 100, Test::AimByRow, Action::RunThrow, Latch::Throw),
    r(9, 60, Test::ThrowBlind, Action::ThrowNow, Latch::Throw),
    r(8, 30, Test::Wander, Action::WalkVia, Latch::Move),
];

/// `$eca8`.
const T12: [Row; 18] = [
    r(50, 255, Test::Escape, Action::WalkTo, Latch::Move),
    r(30, 255, Test::Avoid, Action::WalkTo, Latch::Move),
    r(20, 200, Test::Strike, Action::StrikeNow, Latch::Strike),
    r(20, 150, Test::Intercept, Action::WalkStrike, Latch::Strike),
    r(10, 100, Test::Bank, Action::WalkStrike, Latch::Strike),
    r(12, 230, Test::Shadow, Action::WalkWait, Latch::Shadow),
    r(10, 90, Test::TileBonus, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileBonus, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::TileCentre, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileCentre, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::AimAny, Action::WalkThrow, Latch::Throw),
    r(10, 100, Test::AimAny, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::TileUnderfoot, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileUnderfoot, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::AimDirect, Action::WalkThrow, Latch::Throw),
    r(10, 100, Test::AimDirect, Action::RunThrow, Latch::Throw),
    r(9, 60, Test::ThrowBlind, Action::ThrowNow, Latch::Throw),
    r(8, 30, Test::Wander, Action::WalkVia, Latch::Move),
];

/// `$eda8`.
const T13: [Row; 18] = [
    r(50, 255, Test::Escape, Action::WalkTo, Latch::Move),
    r(30, 255, Test::Avoid, Action::WalkTo, Latch::Move),
    r(20, 200, Test::Strike, Action::StrikeNow, Latch::Strike),
    r(20, 150, Test::Intercept, Action::WalkStrike, Latch::Strike),
    r(10, 100, Test::Bank, Action::WalkStrike, Latch::Strike),
    r(12, 230, Test::Shadow, Action::WalkWait, Latch::Shadow),
    r(10, 90, Test::TileBonus, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileBonus, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::TileCentre, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileCentre, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::AimAny, Action::WalkThrow, Latch::Throw),
    r(10, 100, Test::AimAny, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::TileByRow, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileByRow, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::AimByRow, Action::WalkThrow, Latch::Throw),
    r(10, 100, Test::AimByRow, Action::RunThrow, Latch::Throw),
    r(9, 60, Test::ThrowBlind, Action::ThrowNow, Latch::Throw),
    r(8, 30, Test::Wander, Action::WalkVia, Latch::Move),
];

/// `$eea8`.
const T14: [Row; 18] = [
    r(50, 255, Test::Escape, Action::WalkTo, Latch::Move),
    r(30, 255, Test::Avoid, Action::WalkTo, Latch::Move),
    r(20, 200, Test::Strike, Action::StrikeNow, Latch::Strike),
    r(20, 150, Test::Intercept, Action::WalkStrike, Latch::Strike),
    r(10, 100, Test::Bank, Action::WalkStrike, Latch::Strike),
    r(12, 230, Test::Shadow, Action::WalkWait, Latch::Shadow),
    r(10, 90, Test::TileBonus, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileBonus, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::TileEscape, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileEscape, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::AimByRow, Action::WalkThrow, Latch::Throw),
    r(10, 100, Test::AimByRow, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::TileByRow, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileByRow, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::AimByRow, Action::WalkThrow, Latch::Throw),
    r(10, 100, Test::AimByRow, Action::RunThrow, Latch::Throw),
    r(9, 60, Test::ThrowBlind, Action::ThrowNow, Latch::Throw),
    r(8, 30, Test::Wander, Action::WalkVia, Latch::Move),
];

/// `$efa8`.
const T15: [Row; 20] = [
    r(50, 255, Test::Escape, Action::WalkTo, Latch::Move),
    r(30, 255, Test::Avoid, Action::WalkTo, Latch::Move),
    r(20, 200, Test::Strike, Action::StrikeNow, Latch::Strike),
    r(20, 150, Test::Intercept, Action::WalkStrike, Latch::Strike),
    r(10, 100, Test::Bank, Action::WalkStrike, Latch::Strike),
    r(12, 230, Test::Shadow, Action::WalkWait, Latch::Shadow),
    r(10, 90, Test::TileBonus, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileBonus, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::TileEscape, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileEscape, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::TileByRow, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileByRow, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::TileCentre, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileCentre, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::TileUnderfoot, Action::WalkThrow, Latch::Throw),
    r(10, 90, Test::TileUnderfoot, Action::RunThrow, Latch::Throw),
    r(10, 90, Test::AimByRow, Action::WalkThrow, Latch::Throw),
    r(10, 100, Test::AimByRow, Action::RunThrow, Latch::Throw),
    r(9, 60, Test::ThrowBlind, Action::ThrowNow, Latch::Throw),
    r(8, 50, Test::Wander, Action::WalkVia, Latch::Move),
];

/// `$f0c0`.
const T16: [Row; 0] = [];

/// `$f0c4`.
const T17: [Row; 1] = [r(8, 10, Test::WanderRandom, Action::PauseWalk, Latch::Move)];

/// `$f0d6`.
const T18: [Row; 3] = [
    r(30, 255, Test::Avoid, Action::WalkTo, Latch::Move),
    r(12, 255, Test::Shadow, Action::WalkWait, Latch::Shadow),
    r(10, 255, Test::ThrowBlind, Action::ThrowNow, Latch::Throw),
];

/// `$e3f2`, indexed by `$6c60 - 1`.
pub static TABLES: [&[Row]; 18] = [
    &T1, &T2, &T3, &T4, &T5, &T6, &T7, &T8, &T9, &T10, &T11, &T12, &T13, &T14, &T15, &T16, &T17,
    &T18,
];
