## Why

The simulation has no start or end of a match. The front end invents them: four
hit points on every tile, five energy each, a mid-court spawn, best-of-three
rounds, "winner is whoever did not die last", and a revive in mid-round. Reading
the original (and one full idle match run in the oracle) shows that almost none
of this is right: there are no rounds, a match has a clock and a score, and the
arena, the clock, the disc caps and each fighter's strength come from tables.

## What Changes

- The simulation sets up a match from a mode and an opponent: floors, discs,
  disc caps, fighter strength, clock, score and entrance.
- The simulation owns score, match clock, pause, time-up, sudden death, the end
  sequences and the result.
- Indestructible tiles are honoured.
- **BREAKING** (front end): the app's round and match policy is deleted; the app
  only displays what the simulation reports.
- The oracle trace gains the columns that carry score, clock and end flags, and a
  whole-match fixture is committed.

Not in scope: what follows the result (tournament, championship, two-player
series, strength progression, training stages: `game-modes-and-progression`),
the HUD (`match-hud-and-screens`), bonuses (`bonus-system`), falling
(`falling-and-floor-loss`).

## Capabilities

### New Capabilities
- `match-flow`: match setup, score, clock, end conditions and result.

### Modified Capabilities
- `arena-floor`: adds tiles that cannot be damaged.

## Impact

`crates/disc-core` (`round.rs`, `lib.rs`, `types.rs`, `disc.rs`, `tile.rs`),
`crates/disc-tools` (trace columns), `crates/disc-app` (`round.rs` removed or
reduced to screen timing), `oracle/disc-oracle.c` (columns only),
`tests/fixtures`, `mise.toml`, `docs/state-schema.md`.
