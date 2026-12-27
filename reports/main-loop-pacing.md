# main-loop-pacing: the schedule and the stride

openspec `main-loop-pacing` group 1, bd discr-1e1.1.2.1.

## 1. Passes per iteration = the previous iteration's frame span

`crates/disc-tools/tests/pacing.rs` checks it on every fixture with
`vbl_6ab4`, `updates` and `outer` columns. No exception in any.

| fixture | source | iterations of 2+ frames that were followed up |
|---|---|---|
| golden, tile_damage, bonus | oracle | 0 |
| farbank | oracle | 2 |
| handover | oracle | 34 |
| p1_walk | oracle | 36 |
| bonus_code1 | oracle | 69 |
| pacing_hatari | Hatari | 22 |

All seven older traces have `updates`, `outer`, `pass_joy`, `pass_ai` and
`vbl_6ab4`; only `bonus_code1` has `rng_6c5d`. `ai_calls.ndjson` is not a trace
and has none of them. The longest iteration recorded is 2 frames.

A loop that is entered again (`$9690` clears `$6ab8`) starts with one pass,
whatever the gap (code-read; no committed trace holds a re-entry).

## 2. The stride

`scripts/pacing_probe.py` probed all four `add.b $6ab5` sites in the AI
(`$d07e`, `$d2fe`, `$da12`, `$df90`) over 34,516 calls, 1,754 of them in
two-pass frames. Every row's pass and iteration counts matched the probes.

* 135,162 of 135,166 draws read the low byte of the `$6ab4` of the row in which
  the pass is counted: `frame as u8`, for both passes of a two-pass frame. Each
  iteration starts right after a VBL (`$9716`-`$971e`), so its passes normally
  finish before the next one.
* The exception is `$da0e`, which redraws until the low nibble is acceptable.
  With a stride that is a multiple of 16 the low nibble never changes, and the
  loop spins until a VBL moves the stride. Seen twice (table 4 and table 18,
  strides `$d0` and `$20`): 1,800 and 1,743 draws, then 1 and 3 draws with
  stride + 1. The call takes a VBL, so the next iteration runs two passes.

**What this means for groups 2 and 3.** `ai.rs` (`throw_blind`) bumps the
stride after 256 failed draws. The original bumps it when the VBL arrives, after
a number of draws that depends on CPU time, so the generator value afterwards
cannot be reproduced without a cost model, and the simulation's copy of the
stride must not stay bumped into the next call. The original's hang also costs a
frame, which the default one-pass schedule would not show.

## 3. Hatari against the oracle

Run: `scripts/pacing_hatari.py`, fixture `pacing_hatari.ndjson` (see its
provenance), idle CHALLENGE round, both from one Hatari-captured seed.

| 568 frames | Hatari | oracle |
|---|---|---|
| passes | 568 | 568 |
| iterations | 545 | 541 |
| frames with 0 / 1 / 2 passes | 23 / 522 / 23 | 27 / 514 / 27 |
| passes(k) != span(k-1) | 0 of 543 | 0 of 539 |
| AI calls with a VBL inside | 0 | 0 |

* The rule holds on Hatari, and the game averages one pass per frame on both.
* **The schedules differ**: 64 of 568 frames have different counts. Hatari's
  two-pass frames lie in `$6ab4` 7241-7245, 7431-7437 and 7468-7498; the
  oracle's in 7482-7512, 7540-7552, 7621-7625 and 7734.
* After the first difference the two runs draw different strides, so they are
  probably no longer the same game (game state was not compared). The counts
  compare load in general, not frame by frame.
* So the oracle's schedule must not be taken as the ST's. A trace replay has to
  keep the recorded timing of its own source.

Not measured: a match with joystick input on Hatari (host-timed input does not
reproduce), a second TOS, and iterations longer than two frames.

## 4. Replay with a computed opponent (group 4)

`tracecheck <trace> --computed-opponent [--resync rng] [--own-pacing]`.

| trace | computed | `$6c5d` resynced |
|---|---|---|
| `match_idle` | 16, `rng` at row 17 (bonus gate) | 36, `tiles[4].hp` at row 37 (bonus placed) |
| `bonus_code1` | 6, `rng` at row 7 (bonus gate) | 20, `opponent.pass[0]` at row 21 (unexplained) |

`--own-pacing` gives the same numbers on both.

Draw order, from the oracle on `match_idle`'s seed:

    ./oracle/disc-oracle --seed seeds/match_challenge.seed --frames 40 \
        --trace /tmp/t.ndjson --watch 0x6c5d 0x6c5e

Every write is `$d302` (the AI) except `$9d2c` at the end of watch frame 16 and
`$9d2c`, `$9afa` at the end of watch frame 36: the bonus gate draws after the
opponent, every 20 frames. So no computed replay with a live gate passes 20
ticks on the generator until the roll is modelled (OpenSpec `bonus-system`).
