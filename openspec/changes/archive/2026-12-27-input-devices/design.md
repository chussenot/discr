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
- Pause is `Tab`, the manual's pause key: the original's `P` (`$19`, `$8380`) is
  up-right in the second map, so the app cannot have both.

## Findings (task 1.1)

Measured on the oracle only, with poked two-player states; see
`tests/fixtures/input_latch.provenance.md`. Not compared with Hatari.

- Consumption is the same on both sides. It happens in the four walk handlers only
  (`$f606`, `$f81a`, `$fb90`, `$fe54`; `$afe6`, `$b1fc`, `$b572`, `$b818`: the only
  `bclr #7,(A0)` in `$8000-$14000`), when fire is present, down is not held and
  `discs_out` equals `disc_cap` (`cmp`/`bne`, so `discs_out > disc_cap` does not consume:
  code-read).
- It applies to fire alone (`$80`) too, and on the pass that also changes direction: the
  byte is cleared first, then the player turns.
- The turn state `$14` does not consume. A press made there is consumed by the walk
  handler only if it is still there.
- With down held, walking with fire goes to `$f306`/`$ad82` and the byte is kept.
- From idle, fire with no disc to throw does nothing (`$f31e`, `bge`): the byte is kept
  and no direction starts a walk while fire is present. A walk already under way goes on
  because it has cleared the bit.
- A one-player match ignores port 0 (only `$6c59` changes). Two players: `$6c97`=0 gives
  player one `$6c58` and player two `$6c59`; `$6c97`≠0 exchanges them (`$10ed4`).
- Keys: 22 key codes change only `$6c56`; `$19` pauses.
- A report that arrives after a frame's pass is first used by the next pass. No frame of
  the new fixtures has two passes; that case is still for group 2 to check.

## Findings (group 2)

* `player::step_on` clears fire and pushes `Event::FireUsed`; `FireLatch` keeps the
  byte between controller and simulation. `tracecheck --latch` replays the latch
  recordings from the reports, and all six match, the latch byte included.
* Two passes in one frame (`input_latch_busy`): fire used up by the first pass is
  absent in the second.
* A report can land while the dispatcher runs, mostly on a second pass. The bytes
  before and after a dispatch then do not say which one a player read, so
  `input_latch_busy` was chosen to have none. The other traces feed the byte as
  it stood after the dispatch and can be wrong on such a pass.
* A two-player replay has to roll bonuses itself (no AI draws from `$6c5d`):
  `input_latch_walk` frame 57 places one.
* The swapped recordings carry `swap_6c97`; the oracle's own trace has no such
  column.
* `FireLatch::report` writes the byte even if the controller's state is what it
  was, which is how a release and a new press between two ticks re-arm fire in
  `disc-app`.
* Not measured: a frame with two passes in which a report arrives between them,
  `discs_out > disc_cap` (code-read: no clearing).

## Findings (group 3)

* miniquad 0.4.11 reports a key by position on Windows (scancode) and the web
  (`code`), but by the layout's unshifted keysym on X11 and Wayland. "Physical
  position" above holds on the first two only; `disc-app` cannot do better
  without another dependency.
* The space bar, which the app already had as fire, still fires for a lone
  player. It is the one key outside the manual's maps.
* A tap of any of the five signals reaches one tick, not only fire. A tap of the
  direction opposite to a held one therefore cancels both for that tick.

## Findings (group 5)

* Ports keep their keys: port 1 is the player who started on the first side
  (map one of two, or the lone player), port 0 the other (map two).
  `controls::Controllers` exchanges the sides from `career::Game::swapped`
  (`$6c97`). Tested against literal joystick bytes; no new measurement, the
  routing rests on the code-read of `$10ed4`-`$10f10`.
* Choosing TWO PLAYERS needs the second selection to be workable, so
  `menu_view` reads map two on the second player's pages. The rest of "Menu
  control" (one step per report, fire on result screens) is group 6.

## Findings (group 6)

* Measured on Hatari, port 1 (`menu_reports.ndjson`): a menu loop takes one bit
  of `$6c58` per VBL and clears it, so a held direction is one step. **Any**
  report brings all held directions back: adding or releasing another key steps
  again. A report with two bits is two steps (up, down, left, right, fire), so
  "at most one step per report" holds only per direction; the spec now says so.
  A row of buttons leaves up and down in the byte.
* The second selection reads `$6c59` with the same loops (`$8fde`, `$9016`).
  Measured on Hatari with a second emulated joystick
  (`menu_reports_port0.ndjson`): the grid and the rating question step as
  port 1's pages do, and port 1 does nothing there.
* A result screen only tests fire on either port (`btst #7`, `$9514`,
  code-read) and clears nothing.
* In `disc-app` the menus read the two ports through `controls::Controllers`
  once per 50 Hz tick (`Menu::vbl`), so any device that feeds a port works
  them. Before a match is chosen, port 1 takes either key map (nobody has a map
  yet); port 0 has map two, as in the match. A key tapped and released between
  two ticks gives one step even if it is a corner key.

## Risks / Trade-offs

- The latch changes behaviour of existing states in the app; fixtures must still pass.
- The keyboard is not original; the manual appears to document another version.
- On AZERTY, position-based keys show different letters.

## Open Questions

- Can the original floppy release move players by keyboard? Only this dump was read.
- Owner: accept the sub-pass tap deviation; accept the `gilrs` dependency.

## Decision of 2026-12-27 (owner): no gamepads

Asked whether to accept the `gilrs` dependency for gamepads, the owner answered
"Pas de manettes". Task group 4 is dropped, the "Gamepad play" requirement is
removed from the delta spec, and no dependency is added. The game is played
from the keyboard, one or two players. The lines above that plan gamepads are
kept as the record of what was proposed.
