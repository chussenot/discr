# Part 15: player 2's AI, whole (discr-rxx.3)

`$d2cc`, the opponent's decision routine, is implemented in full in
`crates/disc-core/src/ai.rs` and reproduces the original call for call: every
table, every test, every action. This replaces Part 12's two rows.

## Result

| Set | How it was made | Calls | Reproduced |
| --- | --- | --- | --- |
| play, `--rng 12` | probed out of 900-frame matches, 18 tables | 84,353 | 84,353 |
| fuzz, `--rng 11` | 10,000 direct calls per table on synthetic states | 179,897 | 179,897 |
| committed fixture | a thinned sample of a third run, `--rng 21` | 2,168 | 2,168 |

A call counts as reproduced when the joystick byte, the PRNG, the latch, the
priority, the rest of the plan and the watched disc all match. The expected
values come from the Musashi oracle running the original code
(`scripts/ai_calls.py`); nothing is compared with Hatari. These are the runs made
on the final code. Earlier runs (83,445 play calls, 108,000 fuzzed) found the
mask rule and the out-of-table lookups described below.

Part 12's measure (18/99, 61/214, 22/200 frames) is retired rather than
re-measured. It compared one byte per VBL, but the routine runs once per
main-loop pass (0, 1 or 2 per VBL) and rolls a PRNG those traces do not record,
so it could not tell a wrong rule from a pass boundary. The per-call records
carry everything the routine reads.

## What the routine is

Once per pass, `$d2cc` walks a rule table and leaves a joystick byte in `$6da1`.
A rule is `(priority, threshold, test, action, identity)`:

1. a rule that outranks the one in progress rolls the PRNG (`$6c5d += $6ab5`)
   and drops out if the roll exceeds its threshold;
2. its **test** decides whether it applies and where to go;
3. its **action** compiles that into a plan of up to three steps;
4. its **identity** is latched and runs the plan one step per pass until it
   ends or the latch's own condition fails.

There are **18 tables**, not one. The pointer list is at `$e3f2`; `$ce7e`, at
round start, clears the latch and sets `$6da2 = ($e3f2)[$6c60 - 1]`.

| `$6c60` | Rows | What it is |
| --- | --- | --- |
| 1..=15 | 6, 9, 9, 11, 16, 18, 18, 18, 18, 14, 14, 18, 18, 18, 20 | the fifteen roster opponents |
| 16 | 0 | no AI at all; training mode sets `$6c60 = $10` |
| 17 | 1 | one row, `$f0c4` |
| 18 | 3 | three rows, `$f0d6` |

`$efa8`, the table Part 12 studied, is only opponent 15. The tables share 23
tests, 9 actions, 4 identities and 5 step kinds; `ai.rs` names each with its
address, and `ai/tables.rs` is generated from RAM rather than typed. A unit
test compares it with Part 12's hand transcription of `$efa8`, which had one
wrong threshold (row 17: 100, not 90).

What 17 and 18 are for is not established: nothing in the captured play selects
them.

## What it reads that `GameState` does not carry

`Surroundings { rng, stride, bonus_code, bonus_cell }`: the PRNG byte `$6c5d`,
its stride `$6ab5` (the VBL counter's low byte), and the bonus on the floor.
The caller owns them. `disc-app` passes the frame counter as the stride and no
bonus, because bonus placement is not simulated yet.

## The ST's own bugs, kept

The opponent plays by these, so the model does too. Each is marked **ST bug**
in the code.

* `$d7fa`/`$d846` retry the second row with the direct throw.
* `$ddac` compares the high byte of the word `$6d9a`, so "strongest tile first"
  never happens.
* `$dfa8` can never succeed, and it is `$dff6`'s fallback.
* `$de8e` keeps its mask in d1, which a failed `$dbfc` overwrites with -1, and
  uses player 2's masks for player 1's tiles.
* `$d424` swaps x and depth.
* `$d48e` tests d5 (speed) where it means d4 (route), so cell -1 can enter a
  plan.
* `$d336` looks up column `x - 12` without a bound. A disc arriving within 12
  of the left wall reads the renderer's line table that sits before `$7bfe`,
  and the "cells" that come out index past the tile, mask and centre tables.
  All of those bytes are constants and are transcribed (`PAST_THE_TABLES`).

## Corrections to earlier reports

* The arrival window in y is `[ty-2, ty]`, not `[ty-2, ty+2]`.
* Ending a maneuver takes a pass of its own, with no output.
* The avoid test's fall-through goes to `$e112`, skipping the state and hp
  checks, not to the whole escape test.
* Side-steps are bounded to 0..=`$9f`.
* Floor hp is at bank index `1 + cell` (`$759e` is `$7596 + 8`). Part 12's
  `tiles_far[cell]` was off by one.
* The reachability masks at `$1556` are not constants. `$a07a`-`$a088` clears a
  destroyed far-floor cell's bit in all eight, and `$9eca`-`$9ed8` restores
  them at round setup from a copy at `$9ee2`. The rule "base mask AND cells
  still standing" held on every probed call.
* "Ghidra never disassembled it" was not a wall:
  `./oracle/disc-oracle --seed <seed> --disasm ADDR N` disassembles anything.

## Limits

* **One renderer byte.** A disc arriving at exactly x = 9 makes the routine
  read `$7718`, a sprite-erase pointer, as a tile's hp. The model treats it as
  destroyed, which is what it reads while that sprite is off the screen; the
  fuzz set pins it to 0. In play it was seen non-zero, so that single case can
  differ.
* **Calls that never return.** With interrupts masked, a PRNG stride that never
  satisfies `$da0e`'s loop hangs the routine. 53 of 108,000 fuzzed calls did
  this in one run and were dropped. The model's `ThrowBlind` terminates by
  construction; what the original does there in play depends on the VBL
  changing the stride.
* **Oracle only.** No Hatari comparison.

## In the game

`disc-app` now drives player 2 with this policy and nothing else:
`ai_fallback.rs` is gone. Two things had to change for a match to play out.

* The wall transfer never flipped the disc's owner (`$a5ea st ($11,a5)`,
  `$a62c clr.b ($11,a5)`); only the trace feed did. In live play the counters
  ran away (-22/-22 after one round). `disc::step` now flips it.
* The release of a throw is still gated on player 2's animation cursor, which
  only a trace advances (discr-rxx.2). `serve_workaround` remains, but it is
  now triggered by the AI's own fire press in a standing-throw state instead of
  by a heuristic.

Headless, an unattended challenge match reaches game over in 2,576 ticks.

## Tools

* `disc-oracle --probe` / `--call` (`oracle/README.md`).
* `scripts/ai_calls.py`: scenarios, fuzzing, thinning. It stops if the mask
  rule above is ever broken by a probed call.
