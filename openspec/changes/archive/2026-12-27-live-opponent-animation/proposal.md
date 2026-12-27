## Why

Player 2's animation cursor, hit box and horizontal offset are computed and then
thrown away after every step; only a replayed trace sets them. In live play the
opponent shows one frame, cannot be hit correctly, never releases a throw and
stays in the intercept pose when it does not commit. The front end hides only
the throw, with a stand-in serve.

The recorded blocker (beads discr-rxx.2, discr-tun; reports/part12-p2anim.md)
is a walk that drifts one tick from the original near the edge of the platform.
Disassembly shows why: the walk holds its current animation cell when the spot
ahead is off the platform or missing.

## What Changes

- Add the walk-cell hold rule, for both players.
- Give every state the opponent AI can put player 2 in its sequence and exit.
- Stop restoring player 2's animation fields after a step, and stop feeding them
  in trace replay.
- Release the opponent's throws in the simulation during live play.
- Delete the front end's stand-in serve.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `player-movement`: walk animation hold; opponent animation runs live.
- `combat`: opponent throw release and intercept exit in live play.
- `reference-validation`: opponent animation fields are computed and compared.

## Impact

- `crates/disc-core/src/player.rs` (`step`, `walk`, `intercept`, `catch19`,
  animation tables), `crates/disc-core/src/lib.rs` (release gate).
- `crates/disc-tools/src/main.rs` (`feed_disc_inputs`),
  `crates/disc-core/tests/anim_measure.rs`, `docs/state-schema.md`, `mise.toml`.
- `crates/disc-app/src/main.rs` (`serve_workaround`, `p2_serve_cooldown`,
  `p2_wants_to_throw`).
