## Why

The app offers "training" and "challenge", which differ only in how many deaths end a
round. The original has a player-count choice, four one-player game types, a ranking
that persists between matches, per-opponent match settings and a two-player series.
The menu and progression code (`$8c10`-`$9690`, `$11542`-`$11a40`) has now been read,
so this can be specified from the program instead of guessed.

## What Changes

- One or two players; one of eight characters each; a character's rating decides its
  energy, reach, throw speed and damage.
- Training in three stages, Challenge, Tournament (4-match knockout), Championship
  (15 matches), and the two-player series.
- Per-opponent discs, match time, back wall strength, arena and computer behaviour.
- Rating gains and losses, kept for the session.
- The app's invented mode list and best-of-3 flow are replaced.

The manual disagrees with the executable on Tournament (8 matches), Championship
(8 matches, 2 minutes) and match length (2.5 minutes). The executable is followed.

## Capabilities

### New Capabilities
- `game-modes`: which modes exist, selection, difficulty, progression.

### Modified Capabilities

None.

## Impact

- `crates/disc-core`: new module for tables, match setup and progression.
- `crates/disc-app` (`round.rs` `Mode`/`Match`, `main.rs` `Screen`): flow replaced.
- Depends on `round-rules` (inside one match). `match-hud-and-screens` draws the screens.
