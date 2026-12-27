## 1. Record latch and port behaviour

Implements: input / "Fire is used up by walking"; input / "Fire re-arms on any change"; input / "Input timing"
Depends on: none
Validation: `mise run oracle`; fixture regenerates byte-identical

- [x] 1.1 Oracle scripts for both players (two-player state: `$6da0`=0): walk plus fire, direction change with fire held, depth movement; commit fixtures and provenance

## 2. Fire latch in the simulation

Implements: input / "Fire is used up by walking"; input / "Fire re-arms on any change"; input / "Input timing"; input / "Joystick signals"
Depends on: 1
Validation: `mise run core-check`; `mise run app-check`

- [x] 2.1 Report consumption from the handlers; add the latch; compare the 1.1 fixtures with fire not pre-cleared in the input
- [x] 2.2 Use it in `disc-app`; drop `fire_edge`; all floors unchanged

## 3. Two keyboard players

Implements: input / "Keyboard play"; input / "Joystick signals"
Depends on: 2
Validation: `mise run app-check`

- [x] 3.1 Two key maps, opposite keys cancel, tap delivery; table-driven tests
- [x] 3.2 Document the controls in the README

## 4. Gamepads (dropped)

Dropped by the owner's decision of 2026-12-27: no gamepads, so no `gilrs`
dependency. The "Gamepad play" requirement is removed from this change's
delta spec. Nothing was implemented.

## 5. Two-player routing

Implements: input / "Joystick assignment"
Depends on: 3; live-opponent-animation
Validation: `mise run app-check`

- [x] 5.1 Each player's device reaches its side, with a swap switch used by the series; player two human instead of AI

## 6. Menu control

Implements: input / "Menu control"
Depends on: 3; game-modes-and-progression#4
Validation: `mise run app-check`

- [x] 6.1 One step per report on every menu; port 0 device for the second selection; tests
