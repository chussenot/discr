## Context

`GameState::tick_frame(passes, outer)` takes both counts and both joystick bytes
from the caller (beads discr-ovl.7). `disc-app/src/main.rs` holds `Ai` and
`Surroundings` and passes the frame counter as the stride.

Confirmed with `disc-oracle --disasm`: the VBL handler decrements `$6ab6`
(`$819c`); each iteration zeroes it (`$9698`), waits after rendering for at least
one VBL and until it is negative (`$9716`-`$9724`), and sets
`$6ab8 = -$6ab6 - 1` (`$9726`). The next iteration runs `$6ab8 + 1` passes
(`$96ba`-`$96cc`), collapse (`$96b6`) once. So passes in one iteration equal the
frames the previous one took: the game logic averages one pass per frame and only
rendering is dropped. `$10eac` calls `$d2cc` between `$f104` and `$abb2`.

Measured (oracle, idle full match, 929 frames): passes per frame 1 x 852, 0 x 50,
2 x 27; iterations 1 x 879, 0 x 50. p1_walk: 200 / 37 / 37.

The only unmodelled input is how long an iteration takes, which depends on the
68000's cycle cost of drawing. Musashi counts instructions' cycles without ST bus
timing, so the oracle's schedule is itself approximate; Hatari is the reference.

## Goals / Non-Goals

**Goals:** the simulation plays alone and is deterministic.
**Non-Goals:** cycle-accurate CPU or blitter cost modelling.

## Decisions

- Default schedule 1 pass / 1 iteration. Rejected for now: a load model that
  guesses frame cost from game state; nothing shows it can be made exact.
  Effect: a collapse takes 50 frames where a loaded original took up to 85.
- `tick([p1, p2])` uses the default; an explicit-schedule entry stays for replay
  and takes iteration spans, so pass counts follow from the rule above.
  A trace's zero-pass frames are expressed as they are today.
- The generator byte and `Ai` state move into `GameState`; stride is
  `frame as u8`. `ai::Surroundings` is built internally; its bonus fields are
  filled by `bonus-system`. `update` is split so player 1 steps, then the AI,
  then player 2.
- `new_match` (round-rules) seeds the generator from a caller-given frame value.
- Replay flags: computed opponent, own pacing; each gets its own `--min-agree`
  in `mise.toml` next to the existing ones.
- Validation: the idle full-match trace minted by `round-rules#1` (or here if
  earlier) and `bonus_code1.ndjson` carry `rng_6c5d`; older fixtures do not and
  their seeds are not in the tree, so they keep fed AI bytes.

## Risks / Trade-offs

- A stride read by a pass that crosses a VBL differs from the sampled frame
  (measured, see Findings).
- Other users of the generator (bonus rolls) make computed replay diverge until
  `bonus-system` lands. That is expected and reported.
- Own-paced play differs from a loaded ST in collapse timing and random sequence.

## Open Questions

- **Owner decision:** is one pass per frame the faithful target, or should the
  original's slowdown of per-iteration work (collapse, falling check) be
  reproduced under load?
- "Replay no longer feeds pass counts" cannot hold for traces where the original
  fell behind without a cost model. This change keeps timing as declared data
  for those. Accept?
- How should the generator behave when `$da0e` spins until a VBL? The number
  of draws before it depends on CPU time. Group 3 kept the approximation and
  lists it as a known deviation; a cost model would be needed to close it.

## Findings (group 1)

Detail and method: `reports/main-loop-pacing.md`.

- Passes(k) = span(k-1) with no exception on all seven oracle traces that have
  the columns and on a Hatari recording (`tests/fixtures/pacing_hatari.ndjson`).
- The AI's stride is `frame as u8` of the row the pass is counted in, for 135,162
  of 135,166 draws. The rest follow a VBL landing inside `$da0e`'s loop, which
  spins for as long as the stride is a multiple of 16 and the nibble is bad.
  `ai.rs` `throw_blind` only approximates this (bump every 256 draws).
- Hatari's schedule differs from the oracle's (64 of 568 idle frames; 23 against
  27 two-pass frames, at different times). This answers the question of what
  Hatari looks like for one seed: same rule, different slow frames.

## Findings (group 2)

- `GameState::loop_frames` (ST `$6ab6` negated) carries the catch-up rule.
  `tick_timed(iteration_starts, inputs)` is the declared-timing entry: the
  caller says which frames start an iteration and the pass count follows. It
  gives the recorded `updates` on all seven replayable traces; `tracecheck`
  stops with an error if it does not.
- A trace seeded in a loop already behind needs the debt: `tracecheck` takes it
  from the first recorded iteration (only `pacing_hatari` needs it, and that
  one has no player columns, so nothing replays it).
- `tracecheck --own-pacing` agrees for all of golden (99) and tile_damage (214),
  nothing waived; a `disc-tools` test gates it. p1_walk stops at 191 ticks,
  handover at 21, bonus_code1 at 17; those keep recorded timing.
- Leaving and re-entering the loop (`$9690` clears `$6ab8`) is
  `loop_frames = 0`; nothing models a re-entry yet (round-rules).

## Findings (group 3)

- **Who supplies player 2.** `GameState::opponent: Option<Opponent>` is the
  ST's `$6da0`. `None` (the default, and what `tracecheck` seeds) keeps the
  caller's `inputs[1]`. `Some` makes the simulation call `$d2cc` in every pass,
  between `$f104` and `$abb2`, and ignore `inputs[1]`. `GameState::rng` is
  `$6c5d`; `seed_rng` is `$968a`. The stride is `frame as u8` after the frame
  counter has advanced, the row the pass is counted in. `new_match`
  (round-rules) will call `seed_rng`; the front end does meanwhile, from frame
  0, and carries `frame` and `rng` from one round to the next.
- **"In play"** is `$6d2b` bit 7 (`$10ec0 tst.b; bpl`), which skips `$d2cc` and
  `$abb2` alike: `Opponent::in_play`. Writers seen in the image: `st` at round
  set-up (`$cd30`, `$ce18`), `clr.b` at `$cdb0` (the entrance, going by the
  sequence it loads), `addq.b #3` at `$c3b2` (end of the death handler) and
  `subq.b #1` in the drawing code (`$14078` and others). The simulation sets
  none of them; that is round-rules'. Player 1's gate at `$10eb2` is not
  modelled.
- **`$da0e`'s spin: known deviation.** Measured 2 of 34,516 calls (1,800 and
  1,743 draws). `throw_blind` still bumps the stride after 256 failed draws, but
  `p2_policy` restores it, so the bump lives only as long as the call. The
  original also loses a frame there (the next iteration runs two passes); that
  is not reproduced.
- **Front-end matches that never end.** With no round clock, most unattended
  matches settle with four discs that cannot reach player 1: over start values
  0..256, 21 reach game over (25 before this group, with the app's own
  generator). The old test passed because start value 0 happened to be one of
  them; it now asks for one of the first 64. Not a measurement of the original.

## Findings (group 4)

- `tracecheck --computed-opponent` compares `$6da1` per pass and `$6c5d` per
  frame (the traces sample the generator once per frame, not per pass).
- The latched plan (`$6dac`, `$6dfc`, `$6e00`) has no trace column, and both
  gated traces start in a manoeuvre. It comes from `<trace>.ai.json`:
  measured from the seed for `match_idle`; **fitted** for `bonus_code1`, whose
  seed no longer exists (its `Hold($84)` count is read off rows 1..16, so those
  rows do not test the computation).
- First divergence, both traces: the random value, at the bonus gate's first
  fire (`match_idle` row 17, `bonus_code1` row 7). The oracle's `--watch` on
  `match_idle`'s seed shows `$9d2c` writing `$6c5d` after the AI's draws of
  that frame, and `$9afa` too at the second fire. Matched: 16 and 6 ticks.
  `match_idle`'s bonus placement (row 37) is the second fire, not the first.
- With `$6c5d` resynced from the trace (`--resync rng`), `match_idle` matches
  36 ticks and stops at the placement (`tiles[4].hp`, bonus not modelled).
- **Unexplained:** `bonus_code1` resynced matches 20 ticks. At row 21 the ST
  presses `$84` and the simulation `$81`: the plan compiled at row 18 throws
  straight where the ST's throws left. The draws of rows 17 and 18 agree and
  every compared row before 21 agrees. See the rally finding below.
- **A rally with a measured plan** (bd discr-1e1.1.2.8, `rally.ndjson`, kept
  seed): computed 16 ticks, 36 resynced, the boundaries of `match_idle`. With
  the two tile-flag writes NOPed it reaches 41; at row 42 the ST's opponent
  aims at the bonus cell (`$6e36` while `$6e16` is set) and the simulation,
  which passes `$d2cc` no bonus cell, does not. `$d2cc` itself reproduces all
  45 probed calls of that run.
- **bonus_code1 row 21** (bd discr-1e1.1.2.7): no divergence of that kind in the
  rally with no bonus involved. **Guess, unverified:** its lost seed had
  `$6e16` set with cell 5 (the cell flagged at row 47). Forcing a bonus cell of
  5 into the simulation moves the first divergence from row 21 to row 47; the
  other seven cells do not get past row 21. `$6e16` is not a trace column.

## Findings (bd discr-1e1.1.2.9, idle-match slowdown)

- `match_idle`'s own-pacing stop at frame 283 is not a simulation logic error:
  the original's iteration starting in row 282 does 172,832 cycles of work
  against a 160,256-cycle frame. Over 878 iterations, two frames are taken
  exactly when the work exceeds the frame (`reports/main-loop-pacing.md` §5).
- The work that varies is drawing (sprites, collapse steps, effects, wall
  marks, background restores) **and the sample player's Timer A interrupts**,
  about 15% of a frame; 20 of the 27 long iterations would fit without sound.
- `MATCH_IDLE_OWN_MIN_AGREE` stays 282. No rule is implemented.
- **Owner decision (open):** (a) recommended: play at one pass per frame and
  keep recorded timing as declared data for replay, as now; (b) a cycle-budget
  model: every draw/restore routine's cost as a function of its shape, plus
  the sound interrupts, and a long iteration when the sum passes the frame. It
  needs the sprite sizes and sample durations in the simulation and reproduces
  at best the oracle's schedule, which is not Hatari's.


## Findings (core3: the first iteration after set-up, bd discr-1e1.1.2.10)

- Every recorded set-up opens `(outer, updates)` = (1, 1), (0, 0), (1, 2): the
  first iteration lasts two video frames. It is a fact of set-up, not of the
  load the cycle budget would decide, and is modelled as one
  (`GameState::in_first_iteration`): `tick` starts no iteration on the second
  frame, so the third runs two passes. Declared timing (`tick_timed`,
  `tick_frame`) says for itself, as before.
- Under `tick` alone, both whole-match fixtures now agree from set-up, `$6c5d`
  included, up to the next iteration the original takes two frames over
  (`computed::training_stages::own_pacing_from_set_up_...`).
- `MATCH_IDLE_OWN_MIN_AGREE` is unmoved (282): that trace starts mid-match.

## Findings (bd discr-1e1.1.2.6, the oracle's CPU time)

- The oracle's schedule parted from Hatari's because its CPU time was wrong
  (interrupt entry cost, ST bus rounding, wait states, Timer B, a late Timer
  A). Corrected: every iteration of the idle match now has Hatari's frame and
  span, and work within about one sound interrupt
  (`reports/main-loop-pacing.md` §7).
- "At best the oracle's schedule, which is not Hatari's" above was true of the
  earlier oracle. A cost model would still need the drawing's cycles to within
  a few hundred to place a VBL inside an iteration.

## Findings (st1: recordings under ST timing, bd discr-1e1.1.2.13)

Recipes recorded again under `--timing st` are `*_st` fixtures beside the
legacy ones, each with its provenance file; `scripts/st_record.py` runs them.

The causes of the early failures:

- **Two rules disc-core had wrong** and the legacy schedule never showed: a new
  match keeps the grid cell of the match before (set-up does not write `$6cb0`,
  `$6d30`, and the opponent's first decision reads it), and a player whose end
  sequence has finished runs no fall handler, so writes no won flag.
- **Replay seeding**: a cursor that moved in a two-pass frame seeded the
  animation hold one too long.
- **Columns the slimmed traces dropped**: `gate_6e3c` (the fall probes), the
  players' end flags (the player-2 recordings).
- **The sample falls inside an iteration.** A two-frame iteration can be
  sampled part way: set-up's first, a retired disc's count before the draw
  takes it down (`$012582`), a player's box, the generator.
- **A VBL between two draws of one pass** changes `$6ab5` under it. No replay
  from recorded columns can express that. It happens in natural play: the
  first pass of two training stages, and a blind throw spinning on a stride of
  `$20` (`$da0e`, KNOWN_ISSUES.md, discr-1e1.1.2.5), which under this schedule
  is no longer 2 calls in 34,516 of a probe but something a player can meet.
- **Recipes timed in frames drift.** Poked generator values give other powers,
  scripts claim nothing; those `_st` files replay but do not all show what the
  legacy file shows.
- The screen wipe after a match takes 26 or 27 VBLs under this timing
  (`match_whole_st*`); `disc-app`'s `WIPE_VBLS` is 20, measured under legacy.

Own pacing under this schedule stays the owner decision above
(`MATCH_IDLE_ST_OWN_MIN_AGREE` is 39).

## Findings (st3: ST recordings that show their effect, bd discr-1e1.1.2.19)

- Of the recordings st1 reported as not showing their effect, three did:
  `power_breaker_st`, `power_reach_st` (same codes, same rows as legacy) and
  `match_timeup_tie_st` (a tie at time-up, broken at row 139).
- Re-timed: `power_shield_st`, the three `power_p1_*_st`, `double_damage_st`,
  `match_score_st`. No simulation change was needed: each replays to its last
  row. `crates/disc-core/tests/st_effects.rs` reads every effect off the trace,
  legacy and `_st`.
- Recipes are still seed pokes plus frame-timed input: the oracle has no way to
  poke or press on a condition on game state (there is no `--poke-at`), so the
  next timing correction can move them again. The test then fails.

- Player 1's throws, catches and running throws are recorded under ST timing
  again (`scripts/p1_st.py`, `p1_*_st.ndjson`, bd discr-1e1.1.2.20). The full
  runs replay with everything computed to their last row; no simulation change.
  The shared test replay (`tests/p1_common`) now takes `pass_read`.
- The remaining traces are recorded under ST timing (bd discr-1e1.1.2.21):
  `struck_back_p2_st` (rows as legacy), `bonus_code1_st` (searched: the legacy
  seed is gone), the sound logs and runs, the effect and body runs. All replay
  with no simulation change. The legacy sound programmes no longer reach
  player 1's throw and falls `$10664`, `$10722`; three programmes were added.
  Not done: the front end's frame captures (`body_frames`, `effect_frames`,
  `tile_frames` and the pictures).
- Whole matches (bd discr-1e1.1.2.23): input seeds 6 and 21 stopped only
  because the set-up replay lacked `tracecheck`'s before-the-draw allowance for
  `discs[n].active`. With it all twelve seeds replay to the last row; prefixes
  of 6 and 21 are gated. No simulation change.

## Findings (tools5, bd discr-1e1.1.2.25): the replay's clock on an old trace

A trace with no `clock` columns was seeded with 0:00, running, so the replay
ran out of time on every 50th frame and `$8230` did not count the timed powers
there. The columns are now replaced by the longest clock the record holds
(`CLOCK_NOT_RECORDED`): not a measurement, only "it has not run out", which the
recording shows itself (`bonus_code1.ndjson`, `code_6d9c` counts on all 708
rows that hold a timed power). `bonus_code1` computed: 100 -> 1,024 ticks, gate
raised. No other gated run changes. Its `_st` twin has the clock columns;
nothing was re-recorded.

## Findings (tools5, bd discr-1e1.1.2.26): the oracle's wipe is not over-charged

* The CPU time of the wipe's step is right. From one seed, entered at `$97ea`,
  `$120ac` to `$12100` takes 319,972 cycles on the oracle and 319,996 on Hatari,
  with the same histogram of per-line times (1,592 and 1,600 cycles; only the
  lines an interrupt lands in differ, by 4). No instruction timing was changed.
* The 320,450-320,740 and 26-27 VBLs come from the run, not the CPU. In
  `match_whole_st*` the palette fade never ends and takes about 5,000 cycles of
  a VBL every third frame, for two reasons: (a) without `--palette-out` a palette
  read is unstubbed and returns 0 (`oracle/README.md`, Colours); (b)
  `match_probes.from_setup` resumes a mid-round seed at `$963e` with `$6c4a`
  still `$ff`, which the game's own exit clears (`$97f4`), so the VBL rewrites
  colours 12-15 above the fade's target. Each alone keeps the fade running; with
  both removed the same run has one finished fade and a 20-VBL wipe.
* Not changed (the orchestrator decides): answering palette reads under `st`
  timing alone moves only `state_sha256` in the run tried (every decoded column
  equal); clearing `$6c4a` in the recipe changes the recordings made from
  set-up (`in_match` from row 0, and their pacing), so they would not
  regenerate identically.

## Findings (tools5, bd discr-1e1.1.2.16): the recording drift

* `fall_p1`, `fall_p2`, the 13 `gap_*` and 4 `hit_*` files differed from their
  recipes only by columns added to the oracle since (`pass_joy2`, `359a60e`;
  the barrier's three, `26fe20c`). Every other value was equal. The recipes now
  drop them and write the committed bytes (`fall.provenance.md`,
  `scripts/edge_probes.py`).
* `handover`, `farbank`: the seed they were recorded from is gone (`$6ab4` 6331
  and 6312 against 7198 today). Written in their provenance.
* `anim_measure` is not a recording: it is `disc-core`'s test over ten of them.
  It fails on a regenerated `handover` (row 37, `tiles[4].hp`), which is the
  seed difference above.
* No legacy fixture was regenerated, replaced or deleted.

## Findings (st4, bd discr-1e1.1.2.26): what a match set-up is entered with

Measured on Hatari (`scripts/setup_state_hatari.py`,
`tests/fixtures/setup_state_hatari.ndjson`; the exit also on the oracle from the
match seed, which agrees) against the state `match_probes.from_setup` makes
from the mid-match seed. Of `$6a00-$77ff`, and the registers that matter:

| what | real set-up | `from_setup` | written by |
| --- | --- | --- | --- |
| `$6c4a` match loop runs | 0 | `$ff` | set `$9658`, cleared by the exit `$97f4` |
| `$6c80` clock runs | 0 | `$ff` | cleared by the exit `$97ea` |
| colour registers | all 0 | the table at `($6c4e)` | cleared by the exit `$9802` |
| Timer A (`TACR`) | 0 | 1, a sample playing | started `$a6f0`, stopped by its handler `$83fe` |
| `$6c5b`, `$6c5c` sample flags | 0, 0 | `$ff`, 1 | `$a6e4`/`$9780`; cleared `$8402`, `$8406` |
| `$6d96` player two's record | the opponent's | opponent 15's, whatever `$6c60` says | `$116ea`, in the menus |
| `$6c4b` drives deselected | 0 | `$ff` | set by the VBL `$8318` once the motor stops, cleared by the loader `$15540` |

`$6c4b` stays as it is: the oracle has no floppy controller (`$ff8604`), and a
run with it 0 under `--permissive` traced the same, every column, over 900 rows.

The other differences are what the match before left and set-up does not
reset, so no one value is "the real one": fighter and disc scratch, the screen
buffer pointers (which of the two is shown), the frame counter `$6ab4`,
`$6c5a`/`$6c5d` (both rewritten by set-up), and two the game plays by:
**player two's cell `$6d30`** (0 at the first match after a boot; 10 to 16
after others; 15 in the seed) and the computer's byte `$6da1` (0, 4, `$88`).
Patching the values of a real exit into the seed changes the match from about
row 120 on through `$6d31` alone (bisected). `from_setup` keeps the seed's.

### What entering set-up that way changed (st4)

* The oracle reaches `$969e` 6,079,964 cycles after set-up's VBL with opponent
  15 (before: 6,567,032; Hatari: 5.98 to 6.14 million).
* Wipe: 20 VBLs, stepping 0, 3, 5, .., 17, 20, with the stick still from the
  exit. A report arriving during the wipe can make it 21 or 22.
* Every re-recorded fixture replays to its last row. Of whole matches under
  input seeds 1 to 60 and 376 (not committed), three do not: seed 15 at row
  340 (`bonus.barrier`), seeds 32 and 54 at rows 381 and 386
  (`players[0].state_index`: the original leaves state 6 with fire held, the
  replay does not). Not analysed; whether they predate this change is unknown.
* `window_holds37_st` and `window_p1_wins_st` do not regenerate as committed
  with the oracle before this change either. Left alone.

## Findings (rules7: whole matches from set-up, searched wider)

The three matches st4 left (input seeds 15, 32, 54), and a wider search:
input seeds 1 to 200 against opponent 15, and input seeds 201 to 208 against
each of opponents 1 to 18 (`scripts/match_whole.py --timing st`, oracle only,
not committed). What left the original, and why:

| first field | cause | where | what changed |
| --- | --- | --- | --- |
| `players[0].state_index` (seeds 32, 54) | rule: fire alone with a disc in hand in a depth state only runs the tail (`$f30a`), whose end writes state 0 | `match_whole_st_32` | `player.rs` |
| `players[0].world_y` (seeds 154, 165; opponent 14 seed 204) | rule: a knock-down restarted on the cell `$6ce4` still holds does not sink (`$10562`) | `match_whole_st_14_204` | `enter_anim` |
| `bonus.barrier` (seed 15) | sampling: the draw takes `$6e17` down (`$01243e`) after the VBL | `match_whole_st_15` | the replay |
| `rng` after a spin (opponents 5, 18) | the replay's: a second VBL was added after a declared one | `match_whole_st_18_206` | `ai.rs` |
| `rng` at row 1 (opponents 5 to 9) | CPU time: a VBL inside the first pass | `<trace>.vbl.json` | nothing |

Still leaving: opponent 18, input seed 205, row 876 (`rng`). The VBL falls
between the spin's `add.b $6ab5` (`$da12`) and its store (`$da16`): 1,869
probes of `$da12` and 1,868 of `$da16` before it. A sidecar counts whole
draws, so it cannot say so.

Opponent 16 against a CHALLENGE set-up (8 seeds) differs at row 0 in
`players[1].state_index`: it is training's first stage, where set-up leaves
player two's record (`$cdb0`) and the recreation stands the figure idle. The
game never makes that pairing.

A program's first match (`match_whole.py --first-match`): `$6cb0` and `$6d30`
are 0 (Hatari). The recreation gave the start position's cell; with 0 a first
match replays from set-up to exit (input seed 1, 1,065 rows, not committed;
`match_whole_st_first`, 300 rows). After a match both sides keep the last cell
stored (`Carried::cells`), as the original's exits do (`$000d`, `$000f`).

`window_holds37_st` and `window_p1_wins_st` were never wrong: their recipe had
gone stale (`window_st.provenance.md`).

## Findings (misc8, bd discr-1e1.1.1.19): a VBL inside a draw

The last case rules7 left (opponent 18, input seed 205, row 876) is declared
now. The probes read `$da12` with the old counter (D1 = `$6c5d` loaded, 110)
and `$da16` with the new one (D1 = 30 = 110 + `$b0`, the old stride), so the
add ran before the handler and the store after it. A sidecar entry says
`"mid": true` (`scripts/vbl_draws.py`, from a probe at `$da16`); the draw
keeps the old stride and the sample is the value before it
(`Surroundings::vbl_inside`). `match_whole_st_18_205`, test
`a_vbl_inside_a_spin_s_draw_keeps_the_old_stride`; with `mid` off it fails.
Only the spin is probed for this: no recording has shown another draw site cut.


## Findings (check9, bd discr-1e1.1.2.15, .24, .11): the Hatari check

`oracle-check` now follows the owner's decision of 2026-12-27
(`reports/main-loop-pacing.md` §9): a listed set of renderer scratch bytes may
differ in two-frame iterations, and joystick reports are replayed at their
measured cycles.

* A change of `$6c58` is not a report: the game clears the fire bit it uses.
  The differ now records each report's byte as well as its cycle.
* The five listed ranges are not all the scratch there is. `$6e64-5` stops the
  `leftright` run in about one recording in twenty; open, the owner's to add.
* Oracle and Hatari can still disagree on whether an iteration is long (two
  captures of thirteen with other seeds): the schedule's ±400 cycles.
