## Why

Destroying floor has no consequence: a player stands on a hole. The notes also
disagree on state 31 (round reset or fall). Reading the code settles it on
paper: it is the fall, and a fall ends the player's round, which looks like a
reset. Two model errors block it: a bank has 17 entries, not 16, and a far-wall
hit collapses a near-bank cell.

## What Changes

- Measure the fall to confirm the code reading.
- Model 17-entry banks, so the eighth tile's floor can disappear.
- A collapse removes floor in the bank that was hit.
- A player whose floor disappears falls and loses the round.
- Sideways walking jumps one-tile gaps, stumbles at wider ones, and can fall.
- Depth and diagonal movement do the same.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `arena-floor`: bank layout; per-bank collapse.
- `player-movement`: falling, gap jumps, edge stumbles.

## Impact

- `crates/disc-core/src/types.rs` (`TILE_CELLS`), `tile.rs` (`Collapse`,
  `collapse_step`), `disc.rs` (`impact`), `lib.rs` (post-pass floor check),
  `player.rs` (states 13, 14, 21, 22, 24, 25, 29, 30, 31; `walk`).
- `crates/disc-tools/src/main.rs` (trace banks), `oracle/disc-oracle.c` (emit the
  17th entry), `crates/disc-app` (bank size assumptions).
- Round handling consumes "fell" (change round-rules).
