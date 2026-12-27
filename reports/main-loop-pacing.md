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

## 8. Under ST timing (bd discr-1e1.1.2.18, .17, .15, .14)

Sections 3, 5 and 6 above were measured on the legacy timing and are kept as
they were. This section restates them under `disc-oracle --timing st` (§7).
**One correction to §5**: `$12438` (with `$123ee`) draws and restores the
*barrier* (`$6e17`), not the bonus icon; the bonus icon is `$1490c` / `$148c2`
(`$6e16`).

### 8.1 Against Hatari (§3)

§7 replaces §3's table: with the ST's costs the oracle's schedule follows
Hatari's on the runs compared, to about a sound interrupt. The passes(k) =
span(k-1) rule is unchanged. What §3 says about not taking the oracle's
schedule as the ST's now applies to legacy recordings only, and to iterations
that end within a few hundred cycles of the frame.

### 8.2 What makes an iteration long (§5)

`scripts/pacing_cost_st.py`, fixture `pacing_cost_st.ndjson`, 3,818 iterations
of seven runs; the first of each run is left out below (3,811).

**Replaced, 2026-12-27 (bd discr-1e1.1.2.26).** The `whole10` and `whole376`
runs resume at a match set-up, and were first recorded with `$6c4a` still set,
which the game never does: their palette fade never ended and their long
iterations were not a real match's. The fixture is ST-only and was replaced,
not added to; the five other runs came out the same. The figures of §8.2 and
§8.3 are of the new fixture. In the old one `whole10` had 38 long iterations of
630 (first at 210) and `whole376` 56 of 800 (first at 293).

An iteration is
long when the time from the VBL to `$9716` exceeds 160,256 cycles. The one
apparent exception (`hold_right` 277, 8 cycles over, one frame) is within one
instruction. *Work* is that time less the second VBL handler of a long
iteration, so that long and short ones compare.

| run | iterations | long | first long | within 500 / 1,000 / 2,000 / 5,000 of the frame | long ones that would fit without sample interrupts |
|---|---|---|---|---|---|
| idle | 584 | 24 | 38 | 0 / 1 / 1 / 5 | 16 |
| training | 697 | 0 | - | 0 / 0 / 0 / 0 | - |
| whole10 | 465 | 80 | 129 | 1 / 3 / 4 / 8 | 51 |
| whole376 | 466 | 75 | 129 | 3 / 6 / 9 / 13 | 57 |
| leftright | 508 | 89 | 38 | 3 / 4 / 5 / 16 | 46 |
| hold_right | 541 | 56 | 38 | 3 / 3 / 7 / 11 | 24 |
| rand9 | 550 | 26 | 38 | 0 / 1 / 4 / 9 | 12 |
| all | 3,811 | 350 | | 10 / 18 / 30 / 62 | 206 |

No iteration took more than two frames. Long ones come in spans: idle has
three (38-41, 226-229, 259-274), `whole10` four (129-134, 141-142, 161-166,
174-239), `whole376` six, the others four to eight.

Work, in bins of 5,000 cycles (lower edge: iterations; every bin from 165,000
up is long, none below 160,000 is):

| | | | |
|---|---|---|---|
| 35k: 123 | 40k: 256 | 45k: 119 | 50k: 179 |
| 55k: 27 | 60k: 765 | 65k: 20 | 70k: 63 |
| 75k: 99 | 80k: 108 | 85k: 173 | 90k: 131 |
| 95k: 149 | 100k: 115 | 105k: 135 | 110k: 169 |
| 115k: 145 | 120k: 90 | 125k: 152 | 130k: 125 |
| 135k: 96 | 140k: 97 | 145k: 54 | 150k: 39 |
| 155k: 29 | 160k: 33 (30 long) | 165k: 27 | 170k: 26 |
| 175k: 38 | 180k: 35 | 185k: 38 | 190k: 27 |
| 195k: 38 | 200k: 15 | 205k: 27 | 210k: 15 |
| 215k: 10 | 220k: 9 | 225k: 5 | 230k: 4 |
| 235k: 1 | 245k: 2 | 250k: 1 | 255k: 1 |
| 260k: 1 |  |  |  |

Mean cycles by part:

| part | 1 frame (3,461) | 2 frames (350) |
|---|---|---|
| all | 86,753 | 190,119 |
| players and AI (`$10eac`, sprites) | 41,228 | 55,375 |
| sample playback (Timer A) | 7,618 (28 irqs) | 32,143 (116) |
| tiles and collapses | 2,653 | 20,982 |
| update passes | 6,849 | 20,105 |
| marks | 2,427 | 13,845 |
| status panel | 13,408 | 14,166 |
| discs | 2,476 | 11,549 |
| barrier | 3,147 | 13,599 |
| other | 2,283 | 4,851 |
| bonus icon | 3,850 | 2,038 |
| VBL handler | 493 | 966 |
| Timer B, ACIA | 322 | 502 |

A sample interrupt costs 276 cycles under ST timing (236 in §5), one every
1,619. The conclusion of §5 stands: no single part decides, sound tips more
than half of the long ones, and drawing depends on shapes.

### 8.3 Would a cycle-budget model work (bd discr-1e1.1.2.14)

Measured with `scripts/pacing_model.py`: a least-squares fit, outside the
crates, of each routine's cycles on the counts that drive it (rows, width,
shift, collapsing tiles, discs, ...), of the game logic on the state, and of
the sample interrupt count on the samples' remaining length. Every feature is
*read from the oracle* at the call, not predicted by the simulation, so this is
an upper bound on what the simulation could do with the same model. Each run is
predicted from a fit on the other six.

| run | wrong (first) | cycles of error: mean / p50 / p95 / p99 / max |
|---|---|---|
| idle | 1 (40) | 647 / 465 / 1,612 / 7,315 / 11,305 |
| training | 0 | 703 / 709 / 721 / 721 / 801 |
| whole10 | 1 (161) | 822 / 504 / 2,422 / 8,571 / 11,280 |
| whole376 | 4 (134) | 898 / 581 / 2,622 / 8,559 / 12,158 |
| leftright | 3 (136) | 878 / 573 / 3,087 / 8,851 / 12,291 |
| hold_right | 1 (400) | 771 / 468 / 2,648 / 8,947 / 11,407 |
| rand9 | 2 (40) | 1,196 / 536 / 9,014 / 13,491 / 14,915 |
| all | **12 of 3,811** (10 long missed, 2 false) | 837 / 579 / 2,219 / 10,612 / 14,915 |

Fitting on all seven gives 12 wrong. With the real sample interrupt count: 10.
With the game logic's real cycles: 3 (none missed). With both: 2, error p95
407. The sample count is predicted exactly for 2,773 iterations and off by more
than one for 232.

* **Close to exact from state**: the drawing routines are linear in their loop
  counts to within 16 cycles (one player-sprite path, `$141f6`, within 244),
  given each sprite's rows, width, mirroring, `x & 15`, the shadow and disc
  rows, mark rows and shift, collapse rows and columns. Those come from the
  picture assets and projection tables, not from rule state alone.
* **Not exact**: the update passes and AI (residuals up to 12,781 cycles),
  which need a cost per branch taken; the VBL handler's fade and clock branches
  (up to 2,875); the number of sample interrupts, which depends on the Timer A
  phase (not in the seed) and on restarts.

**What an exact model would take (an estimate, not measured work; counted on
the runs before the `whole10` and `whole376` runs were replaced).** Over these
runs the update passes (`$96be`-`$96d8`) executed about 3,450 distinct
instructions with about 700 conditional branches, the rest of the frame about
3,000 with 240. An exact model is on the order of 1,000 basic blocks of the
simulation annotated with ST cycle costs, some 30 drawing-path formulas, the
asset-dependent row and clipping data, and the sample lengths and phase. Even
then it is exact against the oracle, which is within −280..+352 cycles of
Hatari: 10 of 3,811 iterations end within 500 cycles of the limit, so a replay
of a real ST could still part at about one iteration in 400. One wrong
iteration desynchronises an own-paced replay.

### 8.4 The keyboard delay (bd discr-1e1.1.2.17)

`scripts/oracle_captures.py`, fixture `oracle_captures.ndjson`: 25
differentials, and the frame cycle of every joystick write of `$6c58` (`$83b2`)
in them.

* **Arrivals are uniform over the frame**: 410 changes, 204 to 159,872,
  quartiles 46,712 / 83,072 / 121,472, mean 82,305 (another 360 in a separate
  session agree). The game reads the joystick (`$96c2`) at cycle 26,367 on
  average, median 20,700, p99 89,508 (4,594 iterations on the oracle).
* So no constant reproduces a session. For uniform arrivals the chance that a
  change is consumed an iteration apart is, by delay: 10,000: 0.76; 30,000:
  0.26; 40,000: 0.22; 60,000: 0.17; **80,128: 0.16**; 100,000: 0.16; 120,000:
  0.17. Half a frame, the default, is already the optimum, and it **is not
  changed**. §7.1's 40,000 suited one session.
* What closes the gap is the arrival itself: an input script's `j`/`k` line
  takes an optional fifth column, the frame cycle for that frame (new; without
  it nothing changes, and `legacy` and `st` traces are byte-identical to the
  previous build's on the idle match and `match_p2.script`).

Runs with no differing frame:

| programme | runs | 40,000 | 80,128 (default, before and after) | 100,000 | measured arrivals |
|---|---|---|---|---|---|
| sweep | 5 | 1 | 3 | 3 | 5 |
| leftright | 5 | 4 | 4 | 4 | 5 |
| rightfire | 7 | 2 | 4 (1 more differs in 1 frame) | 4 (+1) | 6 (+1) |
| idle | 8 | 8 | 8 | 8 | 8 |

The gate's own Hatari input is timed by the host, so its joystick differentials
land on other frames each time it records them. Making the gate record and pass
the arrivals would remove that; it changes a gate, so it is left to the owner.

### 8.5 Every byte that differs (bd discr-1e1.1.2.15)

The gate's four differentials as recorded on 2026-12-27 (400 frames; 260 for
`leftright`, past which the game reads the floppy and the oracle stops), every
frame compared: idle 0 of 395 frames differ, sweep 0 of 395, leftright 0 of 255,
rightfire **1 of 396** (frame 247). The 25 captures with measured arrivals add
one frame of one rightfire run.

| address | written by | read by | game rule reads it | frames differing |
|---|---|---|---|---|
| `$70d6-7` | `$12894` (shadow record: draw address) | `$12856` (its restore) | no | 1 (gate rightfire) |
| `$70f4-5` | `$12948` (same) | `$12856` | no | 1 (`rightfire_4`) |
| `$70fa-b` | `$12942` (same) | `$1285c` | no | 1 (`rightfire_4`) |
| `$70b8-9`, seen earlier (§7.1) | `$12948` | `$12856` | no | 0 today |
| `$733a`, seen earlier (§7.1) | `$9dc4`, `$9df0`, `$9e14`, `$9e6a` (render list "drawn" mark) | `$9e4e` (the sorter) | no | 0 today |

"Read by" is every instruction that read the byte in a read-watch (a patched
scratch copy of the oracle) over 4,933 frames of the seven runs of §8.2 as
first recorded (the two whole matches with the endless fade), whole matches
among them.

**Can it be closed?** These are frames where the VBL cuts the drawing, so the
sample shows one side of a write. In the gate's case the oracle's write comes
about 700 cycles after the sample and Hatari's before it.

* The seed does not record the Timer A phase, and could: a breakpoint at `$83d2`
  after the capture gives the first handler's frame cycle (1,564 for the gate's
  seed). `disc-oracle` has no option to read it.
* It would not settle this. Trying it in a scratch build, the gate's two bytes
  came and went with phase steps of 14 to 30 cycles, and the recorded phase did
  not remove them; 12 captures with a phase set agreed exactly as without.
  Instruction timing is only good to a few hundred cycles.

**Recommendation** (the owner's decision, nothing changed here): let the differ
ignore the shadow records' draw addresses (`$70b8`-`$70fb`, those words only)
and the render list's "drawn" mark, in frames whose iteration was long, and
report how many it ignored; and have `oracle_diff.py` record and replay the
joystick arrivals. Recording the Timer A phase is not worth it on this
evidence.

## 9. The check as it now stands (bd discr-1e1.1.2.15, .24, .11)

The owner's decision of 2026-12-27 on §8.5: `oracle-check` may ignore the
renderer's scratch words, only in frames of a long iteration, and says how
many; it replays the joystick arrivals. Everything else must agree.

* **Ignore list**: `scripts/oracle_diff_ignore.json`, the five ranges of §8.5's
  table and the five words of the table below, each with writer, reader and measurement. A frame is long by the
  oracle's `outer` column (iterations started since the previous sample): 0 is
  an iteration's second frame, the frame before it its first. A listed byte
  differing in any other frame fails the run, whatever `--min-agree`. The
  whole run is compared, not only up to the first difference. `--strict` turns
  the list off; `--video` compares the screen pointers.
* **Arrivals**: the reference holds, for every report, the frame cycle at
  `$83b2` and the byte at `$83b8`; the script gets one line per report.
  Deriving lines from changes of `$6c58`, as before, also injected the game's
  own clearing of the fire bit (`bclr #7`), and parted a `right+fire` run at
  frame 97.
* **Seeds**: each differential mints its own with its reference; the kept
  `seeds/diff.seed` is for the determinism double-run (`seeds/MANIFEST.md`).
* **Floors**: idle 385 (was 275); sweep 360, right+fire 112, `leftright` 250
  and the relayed seed 30 unchanged.
* **Tests of the differ**: `mise run tools-check`, no emulator.

Three runs of `mise run oracle-check -- --refresh` on the final code (frames
compared, all agreeing, 0 bytes ignored in 0 frames, no difference):

| run | idle | sweep | right+fire | leftright | rally_f100 |
|---|---|---|---|---|---|
| 1 | 393 | 393 | 393 | 254 | 135 |
| 2 | 394 | 393 | 394 | 253 | 135 |
| 3 | 394 | 393 | 394 | 253 | 135 |

**Added after those runs.** Other scratch words of the same kind differ now and
then, and stopped or could stop a run while they were not on the list. All are draw addresses or screen offsets, written by a draw and read only
by its restore (read-watch, the same day), in a long iteration, for one frame:

| address | what | written by | read by | seen |
|---|---|---|---|---|
| `$6e64-5` | disc 0, screen offset | `$125ba` | `$1257a` | `leftright`, frame 173: 3 of 54 runs, **fails** |
| `$6f2a-b` | disc 3, the same | `$125ba` | `$1257a` | `right+fire`, frame 346: 3 of 54 runs, passes |
| `$6e6e-f` | disc 0, second sprite's draw address | `$12790` | `$1270a` | `sweep`, another seed, frame 307: fails |
| `$707c-d`, `$7082-3` | shadow record `$706c` | `$12948`, `$12942` | `$12856`, `$1285c` | `right+fire`, another seed, frame 305: passes |

A second read-watch, made apart from the first (a scratch build of the oracle
counting the reading instruction of every access, 8,910 frames of 17 runs under
ST timing: both seeds idle, the nine committed input scripts, six short
autopilot runs), found the same single reader for each: `$1257a` for `$6e64`
and `$6f2a`, `$1270a` for `$6e6e`, `$12856` for `$707c`, `$1285c` for `$7082`.

The owner agreed to them the same day (four entries of the table, five words:
the shadow record has two). "Fails" and "passes" above are as before that. The
list still grows only by the owner's word. When a listed byte was ignored on real data:
`right+fire` captures of other seeds, 4 bytes and 2 bytes, one frame each.

Two further `right+fire` captures of other seeds parted in state (frames 175 and
208): an iteration long on Hatari was not in the oracle, which is the ±400
cycles of §7. Neither A1 nor A2 touches that. The floor of 112 is met; the run
still fails, on the listed bytes that then differ in one-frame iterations.
