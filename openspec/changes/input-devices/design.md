## Context

IKBD reports: header `$FF` then byte to `$6c58` (ST joystick port 1), `$FE` then byte to
`$6c59` (port 0). This settles the notes' disagreement. Init `$80ec` disables the
mouse and selects joystick event reports. `$10eac` runs once per pass: player one
(`$f104`) then player two (`$abb2`, fed by `$6c58`/`$6c59` or the AI byte `$6da1`),
each only if its `+$0b` bit 7 is set. Walk and depth handlers test `btst #7` and
`bclr #7` on the byte itself (`$f606`, `$f81a`, `$fb90`, `$fe54`; `$afe6`, `$b1fc`,
`$b572`, `$b818`). Intercept and catch read the same bit (`$c1b4`, `$c20a`, `$108bc`,
`$10912`). Raw keys only reach `$6c56`, used for ESC (`$01`), pause (`$19`) and "any
key"; those belong to `match-hud-and-screens` / "Pause and abandon".

Confirmed for this change: the disassembly above and two oracle runs on
`seeds/match_challenge.seed` (fire latch with `--watch $6c58`; nine key codes with no
effect outside `$6c56`).

In the app today `Pad::take` gives `fire_held` while the key is down, even after the
original would have cleared the bit, and `fire_edge` is never read by the core.
`disc-core` walk dispatch requires `dir == LEFT` exactly, so diagonals do nothing
there; fixing that belongs to `player-movement`.

## Goals / Non-Goals

**Goals:** the original's signals and latch; two players; keyboard and gamepad.

**Non-Goals:** rebinding UI, analogue movement, key assignments beyond the manual's,
options screens.

## Decisions

- A small latch per controller between devices and simulation: written when the device
  state changes, fire cleared when the simulation reports it used up. The simulation
  owns the consumption rule (it depends on state and disc count); the front end only
  feeds reports. `Input.fire_held` means "the bit is present"; `fire_edge` is removed.
- Trace replay keeps feeding the sampled byte per pass; it already includes clearing.
  A passes-within-frame case is checked against a fixture.
- A press and release between two passes is delivered to one pass rather than lost.
  The original would drop it, but only for taps under 20 ms; record it as a deviation.
- Gamepads: `gilrs` in `disc-app` only. D-pad or left stick, any face button is fire.
- Keyboard map by physical key position (Q W E / A D / Z X C + S; I O P / K ; / , . / +
  Enter; arrows).

## Risks / Trade-offs

- The latch changes behaviour of existing states in the app; fixtures must still pass.
- The keyboard is not original; the manual appears to document another version.
- On AZERTY, position-based keys show different letters.

## Open Questions

- Can the original floppy release move players by keyboard? Only this dump was read.
- Player two side: does `$abb2` consume fire under the same conditions? Addresses match,
  conditions not traced (first task).
- Owner: accept the sub-pass tap deviation; accept the `gilrs` dependency.
