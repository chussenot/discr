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

## 5. What makes an iteration long (bd discr-1e1.1.2.9)

`match_idle` computed with own pacing stops at trace frame 283. From row 282
the recording alternates (2 passes, 1 iteration) and (0, 0): 27 iterations in
four spans (rows 282-312, 340-352, 421-425, 534) take two frames.
`scripts/pacing_cost.py` (fixture `pacing_cost.ndjson`, oracle only) measures
every iteration of that run. **An iteration takes two frames exactly when its
work, sound interrupts included, exceeds 160,256 cycles**: no exception in 878
(`crates/disc-tools/tests/pacing.rs`). The nearest one is 728 cycles from the
limit.

No single event does it. The first long iteration, against the two before:

| cycles | row 280 | row 281 | row 282 |
|---|---|---|---|
| total | 135,712 | 156,662 | **172,832** |
| Timer A (sample playback) | 21,504 (84 irqs) | 24,832 (97) | 27,392 (107) |
| collapse `$14ba4` | 1 x 15,986 | 1 x 15,986 | **2: 15,986 + 13,482** |
| effect `$14d74` (`$770e` slot) | none | **16,030** | 16,030 |

* The effect starts in row 281 and that iteration still fits (3,594 to spare);
  the second collapse in row 282 overruns it by 12,576.
* **Sound decides 20 of the 27**: without the Timer A cycles they would fit.
  Each interrupt costs 236 cycles, about 100 a frame (15% of it).
* The rest is drawing, and it depends on shapes: player 1's sprite (`$12d30`)
  100 to 42,712 cycles, median 30,188; a collapse step (`$14ba4`) 13,482 to
  33,630; player 2 (`$14072`), discs (`$aa98`), bonus icon (`$12438`), the
  marks at `$722e` (`$129cc`, `$12b2a`, `$12a0c`) and the background restores
  of `$9e7a` make up the remainder.
* Once long, it stays long: the next iteration runs two passes, the second
  costs about 18,000 more outside the draws, and it takes two frames again
  until the scene gets cheaper.

Cheaper rules do not hold, even on the trace they are read from:

| rule | iterations wrong of 878 | first |
|---|---|---|
| long when 2+ tiles are collapsing | 11 | row 340 |
| sum of each call's median cost over this run, real interrupt counts | 5 | row 340 |

One wrong iteration is enough to desynchronise a replay. And the counts above
are Musashi's: the ST rounds bus accesses up to four cycles, and Hatari's
schedule already differs from the oracle's (section 3). A rule exact for the
oracle would not be exact for the machine.


## 6. A long iteration can show a retired disc's count one high for a row (bd discr-1e1.2.1.13, discr-1e1.4.2.10)

The render pass counts a retired slot down as it draws it (`$9d9c` sorts the
objects by depth; `$aa98` calls `$12582`). In an iteration of two frames the
VBL falls inside that drawing, so the slots drawn before it read one lower on
that row and the slots drawn after it do not until the next. disc-core counts
every slot on the iteration's first row, so the later ones read 2 where the
recording reads 3. It is one row: the next count agrees.

`oracle --watch` on `disc+$10`, frames of the retiring write and of `$012588`'s
first write after it (oracle only):

| run | retired in frame | counted before the VBL | counted after it |
|---|---|---|---|
| `rand9` (row 468) | 467 | 1 of 4 slots | 3 |
| `hold_right` (row 442) | 441 | 3 of 4 | 1 |
| `leftright` (row 443) | 442 | 3 of 4 | 1 |
| `input_latch` `busy` script, seed `two` (row 141) | 140 | 0 of 1 | 1 |

All four are inside runs of two-frame iterations (2 passes, then `0, 0`). Over
the first three, 22 first counts: 17 before the VBL, 5 after. With the eight
`discs[n].active` resynced from the trace, all four runs agree to their last
row (2999, 599, 599 and 189 ticks), every other column compared. So it is this
pacing limit and no rule of the simulation: where the VBL cuts the drawing is
a matter of cycles (section 5). Nothing was changed or waived; a gate cannot
cross such a row.

```sh
python3 scripts/sound_log.py --seed seeds/match_challenge.seed \
    --runs rand9,hold_right,leftright --full --traces DIR --out DIR/log
cp tests/fixtures/match_idle.ai.json DIR/rand9.ai.json   # likewise the others
tracecheck DIR/rand9.ndjson --computed-opponent \
    --resync 'discs[0].active' --resync 'discs[1].active' \
    --resync 'discs[2].active' --resync 'discs[3].active'
```

## 7. Why the oracle's schedule parted from Hatari's (bd discr-1e1.1.2.6)

The oracle's CPU time was wrong. It is corrected in `oracle/disc-oracle.c`:
`--timing st`, the default.

**Every recording committed before this change was made under the legacy
timing.** Its game rules are the original's; its schedule of long iterations is
not a real ST's. They are kept as they are, and `--timing legacy` reproduces
the earlier oracle cycle for cycle; the scripts that make or check them pass it.
Recordings under ST timing are to be added beside them. Sections that rest on
the legacy timing: the oracle column of §3, all of §5 (and `pacing_cost.ndjson`)
and §6, and the draw order and `tracecheck` figures of §4; §2 was probed on it
as well. §1's rule was checked on Hatari too.

This supersedes two statements above: "the schedules differ" (§3) and "counts
are Musashi's" (§5). Both were true of the earlier oracle, and §1-§6 and their
fixtures were measured with it.

Method: `scripts/cycles_hatari.py` runs both from one seed with no input and
compares, per main-loop iteration, the video frame and span at the wait
(`$9716`), the CPU cycles of work and the Timer A interrupts. Fixture:
`tests/fixtures/cycles_hatari.ndjson` (see its provenance).

| idle match, `match_challenge.seed` | earlier oracle | now |
|---|---|---|
| iterations compared | 585 | 585 |
| frame or span differs | 547, first at iteration 38 | 0 |
| iterations of 2+ frames (Hatari 24) | 27 | 24 |
| work, oracle − Hatari, mean | +28,561 over the run | +3 |
| work, oracle − Hatari, range | | −280 .. +352 |

The range left is about one Timer A interrupt either way (236 cycles): the seed
records the timer's period and not its phase.

Causes, each ablated alone; the figure is the change in mean work per iteration
over the first 38 iterations. The earlier oracle was 8,936 cycles short there.
The figures overlap and do not add up to it.

| cause | cycles per iteration |
|---|---|
| Musashi charges 4 cycles to enter an MFP (user-vectored) interrupt; the ST takes about 56 | −4,546 |
| the ST's bus takes accesses in slots of 4 cycles (`dbf`, shifts and the like were not rounded) | −3,569 |
| no wait states on MFP, PSG and ACIA registers | −773 |
| Timer B (two interrupts a frame) was not emulated | −620 |

Two more faults, not in that mean:

* A Timer A started in the middle of a timeslice was not served until the next
  slice. An iteration that started a sound lost up to 60 sample interrupts,
  about 15,000 cycles (36 served against 85).
* The VBL was raised relative to the previous sample point, so a frame was
  160,302-160,326 cycles long instead of 160,256.

The wait-state figures are calibrated from Hatari's profiler. The ACIA's is
not exercised by an idle run. The bus model covers the instructions this game
runs; on a profiled stretch the total differs from Hatari's by 0.07%.

**Game state.** With Hatari started from the seed and no dropped frame fed, the
decoded fields and every byte of `$6a00-$77ff` equal the oracle's: idle
CHALLENGE 610 passes, idle training 1,499 passes, no drift of `$6ab4`. The 41
input runs of the harness (catch, run, drop, hit and power runs) also have no
differing field and no drift; the differing bytes are `$6c58/$6c59`, which the
harness writes itself. The idle match ends at about frame 632 on both.

**`legacy` is the earlier oracle.** Compared with the binary built from
096439f, byte for byte, with trace, window, palette, probes and messages: idle
`match_challenge.seed` 929 frames (the whole match, which ends there),
`match_p2.script` 1,389 and idle `match_training.seed` 1,500. All 77 files the
capture scripts write, and the fixtures they rewrite in place, are identical
with either binary.

### 7.1 `mise run oracle-check` (bd discr-1e1.1.2.11)

The gate still **fails**: it counts frames up to the first differing byte, and
`--min-agree` was not changed. On freshly minted seeds, 400 frames (260 for
`leftright`), comparing every frame after the start:

| programme | frames differing, earlier oracle | now |
|---|---|---|
| idle | every one, from the first | 3: `$733a` (twice), `$70b8-9` (once) |
| leftright | every one | 0 |
| sweep | every one | only those scratch bytes |
| rightfire | every one | all from the first input, at the default `--ikbd-delay`; 1 state frame at 40,000 cycles |

So the seed recipe is sound (a fresh seed starts identical) and the failure was
the oracle's timing. What is left are two things:

* `$733a` is the "drawn" mark of an entry in the depth-sorted render list
  (`$9dc4` clears it, `$9e6a` sets it), and `$70b8` is a draw address written
  by `$12948`. Both are renderer scratch, rewritten every frame. When the VBL
  lands inside that drawing, the ±400 cycles left decide which value the sample
  sees. Which frames the gate should ignore is a decision about the gate, not
  taken here.
* A joystick report arrives in Hatari at a host-timed point of the frame. The
  oracle uses one fixed delay, so a press close to the game's read can be taken
  an iteration apart. The default (80,128) was chosen on the earlier timing.

### 7.2 What the correction does to recordings

No committed fixture was regenerated, and with `--timing legacy` pinned none
needs to be. What follows is what `st` would change. The capture scripts and the recipes in the
provenance files were run into two scratch trees, one with the earlier oracle
and one with the corrected one.

**Recipes that no longer complete.** The idle match now ends at about frame 632,
as on Hatari, instead of after 929, and input runs end sooner too. These need new
frame numbers or scripts: `capture_body_runs`, `capture_effect_runs`,
`capture_frames`, `capture_players`, `capture_effect_frames` (all stop at the
first floppy access), `match_probes` (`score_trace` asserts 0:3, gets 0:1),
`input_latch` (`check_keys`), `pacing_cost.py --frames 929`, the `match_idle`
recipe (633 rows), `p1_catch`, `p1_run`.

**Recordings that change** (among those that complete): 43 files, usually from
about row 40, where the earlier oracle first took two frames and the ST does
not: `ai_stride`, `barrier_*`, `double_damage`, `exchanged_frames`, `fall_p1`,
`farbank`, `farhit`, `handover`, `hud_frames`, `input_latch_{busy,depth,disc,ports}`,
`match_{end,idle,p2,p2_ko,score,setup,walk,whole}`, `modes_training`,
`p1_depth`, `p1_edges`, `palette_sequence`, `power_{breaker,reach,shield}`,
`rally`, `sound_{rebounds,starts}`, `training_{chain1,chain2,chain3,stage1,stage2,stage3}`,
and a few rows of `body_frames`, `tile_frames`, `bonus_probes`, `hit_stumble_left`.

**Rust gates on the regenerated files** (`core-check`'s commands one by one; the
committed tree passes all):

| gate | earlier oracle, regenerated | corrected oracle, regenerated |
|---|---|---|
| `handover`, `farbank` (row 37, `tiles[4].hp`) | fail | fail, same |
| `fall_p1`, `fall_p2`, `gap_wall` (row 140, `bonus.barrier`) | fail | fail, same |
| `farhit` (129) | pass | fails at 118, `discs[0].active` |
| `fall_p1` with player 2 compared (321) | fails at 139 | fails at 2, `players[1].hit_box` |
| `match_idle` own pacing (282) | pass | **39** |
| `cargo test` | `anim_measure`, the fall and gap tests | also the two player 2 replays, `shield`, and about 15 in `tracecheck` (effects, sounds, bodies, training stages, end of the idle match) |

The first two rows fail with the earlier oracle too: regenerating them today
already differs from the committed file, whatever the timing.

The own-pacing figure is the one that matters. The simulation's own pacing is
one pass per frame; the ST, and now the oracle, take two frames at iteration 38
of the idle match. The earlier 282 rested on the oracle's schedule. Adopting new
recordings lowers that gate until a cycle budget is modelled, so it is the
owner's decision.
