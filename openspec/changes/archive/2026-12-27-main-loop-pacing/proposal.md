## Why

The original runs 0, 1 or 2 game passes in a video frame. The simulation cannot
choose: the trace replay tells it, and also hands it the opponent's joystick
byte. The AI is implemented but is called by the front end, with the random
generator and its stride owned outside the simulation, so the simulation alone
cannot play a match.

## What Changes

- The simulation paces itself in play: one pass and one loop iteration per frame.
- The simulation reproduces the original's catch-up rule when told how many
  frames an iteration took.
- The simulation owns the random generator, its match-start seed and the call to
  the opponent AI. **BREAKING** (callers): no AI input for the computer side.
- Trace replay computes the AI byte and can run without recorded pass counts.
  Existing recorded-timing gates stay.

## Capabilities

### New Capabilities

None.

### Modified Capabilities
- `simulation-tick`: self-pacing, catch-up rule, seeded randomness.
- `opponent-ai`: the simulation runs the AI itself.
- `reference-validation`: replay with computed opponent and own pacing.

## Impact

`crates/disc-core` (`lib.rs`, `ai.rs`), `crates/disc-tools` (replay modes),
`crates/disc-app` (`main.rs` loses AI state and stride), `tests/fixtures`,
`mise.toml`, `oracle` (only if a column is missing).
