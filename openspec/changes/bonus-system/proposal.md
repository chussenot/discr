## Why

The original puts bonus tiles on the back walls; hitting one gives the thrower a
temporary power. The simulation has none of it, so the `bonus`, `farbank` and
`bonus_code1` fixtures diverge at the first pickup, the opponent AI is always
told there is no bonus, and a player never sees one.

## What Changes

- Bonus tiles appear, expire and are picked up in the simulation.
- The five powers take effect: double damage, fast throw, breaking
  indestructible tiles, shield, long reach.
- The floating mid-court barrier that the same roll can produce (read as "no
  bonus" by earlier reports) is measured, then implemented.
- The opponent AI is given the real bonus state.
- The front end draws bonus tiles, the barrier and the held power with
  placeholder shapes.

Not in scope: training's target tiles (`game-modes-and-progression`), bonus art
and HUD (`faithful-arena-rendering`, `match-hud-and-screens`), sounds.

## Capabilities

### New Capabilities
- `bonuses`: bonus tiles, their powers, and the mid-court barrier.

### Modified Capabilities

None. Damage, throwing and AI behaviour under a bonus are stated in `bonuses`.

## Impact

`crates/disc-core` (new `bonus.rs`; `disc.rs`, `tile.rs`, `player.rs`, `ai.rs`
inputs, `types.rs`), `crates/disc-tools` (compared columns), `crates/disc-app`
(drawing), `tests/fixtures`, `mise.toml`.
