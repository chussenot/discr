## Context

Player 1's dispatch is `$f104` with the table at `$10e2c`. In disc-core, `idle`
ignores fire, up and down for player 1, `vertical` covers player 2 only,
states 7-10 have no handler, `hit_test` has no catch or shield windows, the
release loop in `GameState::update` reads player 2 only, and `disc::reflect` is
never called.

Confirmed for this change by disassembling `seeds/match_challenge.seed`
(code read, not traced):

- Idle: bit 7 set goes to `$f306`. Fire alone returns; with down, `$f4d4`
  (shield: states 8, 9, 10); otherwise, if `$6d0a < $6d0c`, running throw
  (`$f414`/`$f474`, when the walk stamp is 1 or 2) or standing throw
  (`$f34e`/`$f3b2`, states 15/16, x +4/-4, side from direction, else from the
  last side `$6ca8`).
- Releases: state 15 at cursor `$2bee` (x-9), 16 at `$2bc6` (x+3), 3 at `$2d40`
  (x-11), 4 at `$2d06` (x+4). y 81, z row+1, speed `$6d0e` (5 when `$6d1c` is
  2), damage `$6d10`, vy -5 with up, vx 1 (2 if speed is not 1), doubled for
  running throws. `$a894` takes a free slot, owner `$ff`, `$6d0a`+1.
- Hit test `$10fd8`: catch states 18, 19, 27 apply only to player 1's own disc,
  windows [x-26,x], [x,x+26], [x-16,x+16]. Shield states 7-10 use a wider box
  and apply to any approaching disc. State 26 only bounces.
- Shield hold: `$1010a` scans approaching discs within the row window and picks
  the high or low swing by disc height; fire+down held keeps the stance.

Trace material: p1_walk f220 shows player 1 gaining a disc by wall transfer.
bonus_code1 (oracle, scripted) holds discs with fire down but never enters 15
or 16.

## Goals / Non-Goals

Goals: the original's player-1 move set, each piece measured.
Non-goals: falling, gap jumps and edge stumbles (falling-and-floor-loss);
bonus effects other than the already-read speed case (bonus-system); roster
values (game-modes-and-progression); key bindings (input-devices); two-human
play.

## Decisions

- Record before implementing: joystick scripts through `disc-oracle --script`
  from the CHALLENGE seed, checked against Hatari with `scripts/collect.py`
  where the fixture is to gate. A disc is obtained by letting one of the
  opponent's cross the near wall.
- One release routine for both players: extend `disc::THROW_STATES` with a
  player column instead of a second path.
- Shield box offsets are per state; derive them from the state rather than add
  fields, unless a recording shows them persisting outside it.
- Remove `disc::reflect` if the measured deflection does not use it; its
  `DiscReflected` event moves to the new code so the existing cue fires.
- Fixtures gate with `tracecheck --min-agree`; expected values come from the
  oracle only.

## Risks / Trade-offs

- Player 1's sequences for states 3, 4, 7-10, 13+ are untranscribed; size is
  known only after reading RAM.
- Scripting a catch or deflect needs timing; iterate on the oracle, which is
  deterministic.
- The oracle has been checked against Hatari for limited input programmes only.

## Findings (group 1, discr-1e1.2.1.1)

- Player 1's states 5 and 6 (`$fb6e`, `$fe32`) are not player 2's: they move
  one row a frame and one unit of X with left or right. Measured in
  `tests/fixtures/p1_depth.ndjson`.
- Rows 25 and 2 are not stops. The original enters state 24 or 25 there; if
  the direction is still held when that state's sequence ends it goes on to
  state 31 (code read, `$10ac4`, `$10b7a`). disc-core holds the player on the
  limit in state 5 or 6. Same at X 8 and 152 (states 13 and 14), and no hole
  is tested. All of it belongs to `falling-and-floor-loss`. While held there the sequence runs
  out and the tail drops to idle for a frame before state 5 or 6 starts again.
- With fire held, `$f306` takes player 1 from idle and no depth move starts.
  Inside 5 or 6, with DOWN clear and the two disc counters equal, the press is
  cleared from the joystick byte (`$fb90 bclr`) and movement goes on. The
  latch is `input-devices`' to model.
- The right walk (`$2936`) and right turn (`$2f74`) of task 1.2 were already
  transcribed by `live-opponent-animation` group 1.
- A disc with steering hook `$a88a` appears in the recording; `disc-tools` and
  the test harness reject that value.

## Findings (group 2, discr-1e1.2.1.2)

Measured in `tests/fixtures/p1_throw.ndjson` (oracle only):

- A standing throw steps 4 units, releases on the fifth cell (16 frames after
  entry) and reads the stick at the release, not at the press. The disc starts
  one row beyond the thrower (player 2's starts one row nearer), kind +1,
  damage 1, `vel_x` 1 with the stick sideways, `vel_y` -5 with up.
- The single sideways step belongs to kind +1 for player 1 and -1 for player 2.
- With no direction it is the last throw's side that picks the probe.

Code read, not measured:

- `$f306` is also reached from states 5 and 6 and from the walks when
  `$6d0a != $6d0c`. From a walk with no room 38 units ahead it falls back to a
  standing throw (left walk: probe right; right walk: probe left). The running
  throw it starts with room is group 3's.
- The `$6d1c == 2` speed (kind 5) is not implemented: the state has no bonus
  code to read (bonus-system).
- The front end's `serve_workaround` only ever served player 2, not player 1.
  It stays until `live-opponent-animation` removes it.
- *Retracted by group 4:* this note said a returning disc takes player 1's
  energy in disc-core. It did not: `hit_test` already docked only player 2's
  discs. What was missing was the catch.
- `tracecheck` cannot replay `p1_throw.ndjson` past frame 840 (a collapse under
  way at the first row), so the fixture is gated by
  `crates/disc-core/tests/p1_throw.rs`.

## Findings (group 4, discr-1e1.2.1.4)

Measured in `tests/fixtures/p1_catch.ndjson` (oracle only):

- Player 1's own disc is caught in state 18 (`[x-26, x]`), 19 (`[x, x+26]`) and
  27 (`[x-16, x+16]`); the slot retires and the count drops on the same row. A
  miss in 18 or 19 loads `$2c1a` or `$2c46` and state 17.
- A disc on the right selects state 19 (hook `$a7cc`, `$2c2a`, `$1145c`), which
  answers the earlier open question.
- State 18's commit loads `$2bdc` for player 1, not player 2's `$45f0`, which
  disc-core used for both.
- An own disc that hits player 1 knocks it down and takes no energy.
- **Not fixed here:** the original counts a retired slot down in the render
  pass, once per iteration (`$012582`, sometimes landing a row late);
  `GameState::update` does it once per pass, so a slot can be free a row early.
  The test does not compare the countdown byte.

## Findings (group 3, discr-1e1.2.1.3)

Measured in `tests/fixtures/p1_run.ndjson` (oracle only):

- With room 38 units ahead, fire in a walk enters state 3 or 4 (`$2d16`,
  `$2cdc`): one unit of slide a pass, a lunge of 10 on the fifth cell that also
  ends the slide, and the release on the eighth cell with the stick as it then
  is. `vel_x` is 2 each way, `vel_y` -5 with up.
- With no room it is a standing throw: 15 after a left walk, 16 after a right
  one.
- The code read of group 2 held: the release constants for states 3 and 4 were
  right.

## Findings (group 5, discr-1e1.2.1.5)

Measured in `tests/fixtures/shield_stance.ndjson` (oracle only, poked seeds)
and checked on player 1's shields in `match_p2*.ndjson`:

- Both players' stances are the same machine with the same frame blocks. Player
  1's side stances and turns to them need floor 13 units to that side and `X`
  inside (28, 132); player 2's need nothing.
- **ST bug**, kept: the box words are written by the stance's handler, which
  runs after the disc loop, so the first pass in a stance tests the previous
  box (or zeroes). This contradicts the decision above to derive the box from
  the state: `Player::shield_box` carries it.
- A held stance compares the whole byte; any other value, fire alone included,
  drops it through state 17.

## Findings (group 6, discr-1e1.2.1.6)

Measured in `tests/fixtures/shield_deflect.ndjson` (oracle only, poked seeds),
both players:

- The box is `[X + low - 8, X + high + 4]` with no height test; up, left and
  right add 0, -2, +2 to `vel_x`. A disc outside it strikes the body as usual.
- Own discs are turned too; only the other player's changes owner and moves
  the four ledgers.
- The defender goes back 2 rows, stopping at row 2 (player 1) or `$45`.
- Training keeps player 1 from taking the disc (`$110b0`). Player 2's copy has
  no such test; training has no player 2.
- Code read, not implemented: in training with `$6c9e` = 2 a return also
  scores player 1 a point (`$110ce`-`$110d6`). The simulation has no stage.
- `disc::reflect` was not the mechanism and is gone; `DiscReflected` is now the
  block event and names the shield's player.
- The fixtures are gated by `crates/disc-core/tests/shield.rs`, not by
  `tracecheck`: they are many short runs in thinned columns.

## Open Questions

- How does player 1 start a match: `$6d0c` is 0 in the seed, player 2's is 4.
  Is that the mode, the round or the roster? (round-rules)
- State 28 (`$10c94`) and what enters state 26 are unread.
- What catch assistance does fire give? The manual says it helps; the disc
  steering hooks are the candidate, unconfirmed.

## Findings (core3: the floor collapses before the passes, bd discr-1e1.2.1.14)

- The "left-walk animation" that held longer than simulated was the floor, not
  the walk. `$a4bc` (near) and `$a1d4` (far) run where an outer iteration opens
  (`$96ae`/`$96b6`), before the passes; disc-core ran the collapse step after
  them, so the passes of the clearing iteration still saw the tile. Here the
  walk probe (`$f60a`) of that iteration finds the hole and holds the cell.
- disc-core also counted one step too many (48 entries, then the terminator,
  then the clear: 50), which its end-of-tick order made up for. It is 49, the
  first in the iteration after the hit: the step that draws the last entry finds
  the terminator (`$14c72`). Rows are unchanged; only what the passes of the
  clearing iteration see differs.
- Retracted: the reading that running the step first destroys a cell a player
  walks onto in the same iteration (`p1_walk` frame 143). All trace gates pass
  with the original's order.
- `tests/fixtures/match_walk.ndjson` (oracle only). Input seeds 0..24 of
  `scripts/match_whole.py` now replay to the exit except 6, 11, 21 (`pass_joy`)
  and 22 (retired disc), as reported before.
