## Why

The app reads one keyboard player and treats fire as a key-press edge. The original
reads two joysticks, and its fire signal is a latch that walking consumes and any new
joystick report re-arms. Reading the program and running it shows that the keyboard
moves nobody; the manual's key maps are not in this executable.

## What Changes

- Original joystick semantics: five signals, two ports, latch behaviour, per-pass timing.
- Both players, with the two-player port assignment.
- Keyboard and gamepad mappings (a modern addition) that only produce joystick signals.

## Capabilities

### New Capabilities
- `input`: what a player's controller delivers to the game, and how devices map to it.

### Modified Capabilities

None.

## Impact

- `disc-app` (`Pad`, `main.rs`), `disc-core` (`Input`, fire consumption), `disc-tools`
  (input derivation when replaying traces).
- New dependency for gamepads (the graphics library has none).
- What each state does with a direction stays in `player-movement` and `combat`.

## Amendment (2026-12-27)

Gamepads are dropped by the owner's decision; see the design's last section.
The change delivers the original's signals and latch, two keyboard players,
two-player routing and menu control.
