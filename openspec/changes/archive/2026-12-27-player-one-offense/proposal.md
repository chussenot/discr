## Why

The human player can only walk sideways. Player 1 cannot throw, catch, move in
depth or defend, so there is no game to play: only the opponent attacks. The
original gives player 1 all of these, and its routines are in RAM.

## What Changes

- Depth movement with up and down, and the missing walk-right animation.
- Standing and running throws, straight or lobbed, with sideways angle.
- Catching one's own returning disc.
- The shield stance and deflection, for both players.
- Each piece is measured with scripted joystick recordings first.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `player-movement`: depth movement; running into a throw.
- `combat`: throwing, catching, shield, being hit by one's own disc.
- `disc-flight`: discs launched by player 1; deflected discs.

## Impact

- `crates/disc-core/src/player.rs` (`idle`, `walk`, `vertical`, `smash_choice`,
  `smashing`, `throwing`, `catch19`, `hit_test`, tables), `disc.rs` (`serve`,
  `reflect`, `THROW_STATES`), `lib.rs` (release loop for both players),
  `types.rs` if the racket box needs fields.
- `tests/fixtures/` gains player-1 recordings; `mise.toml` gains gates.
- `crates/disc-app` needs no rule change: it already passes player 1's input.
