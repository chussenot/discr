## Context

`disc-core` starts from a trace frame or from all zeroes. `disc-app/src/round.rs`
holds the invented policy. `disc-core/src/round.rs` holds only the wall transfer.
`reports/part12-round.md` read the end block but misread parts of it.

Confirmed for this change with `disc-oracle --disasm` and RAM reads of
`seeds/match_challenge.seed`:

| What | Where |
|---|---|
| Setup chain; discs; arena | `$9628`-`$96b6`; `$aa50`; `$9e92` (64 bytes per opponent at `$6296`) |
| Caps and clock | `$11684`, 8 bytes per opponent at `$6716`: two cap words, four clock digits |
| Strength table | `$11542`, 10-byte rows: threshold, energy, reach, speed, damage |
| Start positions | x `$9f`, row 18 / 54, state `$1c` (`$1147e`, `$ccba`) |
| Clock | VBL `$81e2`-`$822e`; digits `$6c7c`-`$6c7f`; run flag `$6c80`; up `$6c82` |
| End block | `$9746`-`$97e2`; exit `$97ea` |
| Score | `$9938` (P1, `$6d12`), `$9956` (P2, `$6d92`): two decimal digits |

Corrections to earlier reports: `$6c83` counts finished end sequences (loser's
defeat at `$10abe`/`$c3b6`, and the winner's victory sequence reaches the same
tail), so "two" is one match, not two deaths. `$6c56` is the last key code, 1 =
escape. `player+$72` is the score.

Measured (oracle, idle input, 929 frames, re-run here): score writes at 157, 247,
280, 345, 529, 645; `$6c83` = 1 at 717 and 2 at 905; `$6c4a` cleared at 925;
floppy access at 928. Player 2 ends in state 26, player 1 in 23.

The manual disagrees with the tables (it gives 2.5 minutes, 2 in championship).
The specs follow the program.

## Findings (task group 1)

Fixtures `tests/fixtures/match_{idle,setup,clock,end,entrance}.*`; script
`scripts/match_probes.py`. Oracle unless Hatari is named.

- **Tables confirmed** for opponents 1..18. Arena hp, both caps and the clock
  differ by opponent (player 1's cap is 0 or 1 for opponents 1..15). Clock:
  2:00 to 5:00 for opponents 1..15, 1:00 for 16..18. Opponents 16 and up get
  fixed values (energy 12, reach 60, speed 1, damage 1); 16 does not enter.
- **Strength thresholds** of `$11542` confirmed at and below each step.
- **Mode 0 with `$6c96` clear** takes opponent 1 (`$1170e`); training forces 16.
  **Retracted** (game-modes-and-progression 1): this is not two players. The
  menus set `$6c96` (`$90a6`), and `$116ac` then draws a random opponent
  (`$11716`, `tests/fixtures/modes.ndjson`).
- **Entrance / time to control**: setup leaves both fighters in state `$1c` at
  x 159. Control comes 76 video frames later, at x 117, for every opponent;
  the clock runs meanwhile. No pending state `$13` is written: retracted.
- **`$9e92` writes** 16 cells from `$759e` and 16 from `$761e`, which is one
  cell past the `$7596`/`$7616` bases of `GameState::tiles_far`/`tiles`.
- **`$6c83`** counts finished end sequences: the loser's first, then the
  winner's. The end test leaves at the next loop pass; `$6c4a` is cleared 20
  VBLs later, after the screen wipe (Hatari: the same 20).
- **Training time-up**: player 1 wins whatever the scores.
- **Discs** are not cleared by the end block. The disc update (`$a55e`)
  collapses a side's discs while that side's lost or won flag is set, including
  one thrown afterwards.
- **Escape** also clears the mode byte `$6ca0` and sets `$6c5a`.
- **Clock**: from a fresh `$6c81` of 49, time is up after `50 * (seconds + 1)`
  VBLs.

## Findings (task group 2)

- **`$6d2b` around the entrance**: setup sets it (`$cd30`, `$ce18`) and nothing
  clears it until an end sequence finishes. The opponent decides and draws
  random numbers during the entrance. Training leaves it clear.
- **Indestructible**: bonus code 3 damages a tile holding 7
  (`match_tiles`, `$a282` / `$9f90`). `bonus-system` has to carry this.
- **Training** sets bonus code 4 on both sides (`$9a88`-`$9a9a`, code-read);
  not modelled, so a training match does not yet protect energy.
- The match record holds what setup writes; paused and result come with task
  group 4. The finished count is `GameState::finished`.
- The front end still builds its own starting state (task group 5).

## Findings (task group 3)

Fixtures `tests/fixtures/match_{hits,score}.*`. Oracle only.

- **Score**: one routine per side (`$9938`, `$9956`), ported as
  `MatchRecord::award_point`; `bonus-system` calls it for a claim (`$a2a8`,
  `$9fb6`). A body hit scores even under a shield.
- **A third source of points** in training: a racket return with `$6c9e` = 2
  scores for player 1 (`$110d6`, code-read). The racket path is not modelled;
  the requirement's "one point per hit and per tile" does not cover it
  (`game-modes-and-progression`).
- **Energy exactly 0** does not mark a fighter down (`$111c4 bpl`, probed).
  Only below 0 does. `disc-core` already did this; its comments did not.
- **A down fighter loses** through the path the fall already had: the idle
  handler enters state 23 (`$f11c`/`$f1a0`), which sets the other's won flag.
- **The idle full match** cannot be replayed past frame 157, where player 2
  claims a bonus tile; 2 of its 6 points are claims.

## Findings (task group 4)

Fixtures `tests/fixtures/match_{timeup_*,keys}.*`. Oracle only.

- **Order in a frame**: the clock runs in the VBL handler; the pause and the
  end test (`$9732`-`$97e2`) close a loop iteration, after a VBL wait, so they
  see that frame's clock and precede the next iteration's passes. The
  simulation runs them at the head of an iteration, and also on the first frame
  after a pass that earned an exit (an exit starts no iteration).
- **The pause** holds the loop at the end of an iteration: the VBL handler of
  the frame the key is seen in still counts, and after release the clock
  counts from the next frame.
- **Time-up frame**: `$81f8` skips `$8230` on the frame time-up is reported, so
  timed powers lose one frame there.
- **Winner**: `$949a` names player 1 if `$6cad` is set, else player 2. With
  both fighters flagged that is player 1.
- **Retired disc slots** (`$012582`) count down once per loop iteration, not
  once per pass. Retracted: the simulation counted per pass; the pause and
  escape recording showed it after a two-frame iteration.
- **The idle full match** (task 4.3) runs computed to 388 ticks here (bead
  discr-1e1.2.3.8, player 1's own-disc catch, fixed by `player-one-offense`
  group 4). A fed replay from row 700 covers its end: both sequences, the exit
  and the stopped state (`tracecheck` test). The end is not reached by a replay
  from row 0 yet.
- **Not modelled**: the 20-VBL wipe before `$6c4a` clears, the time-up cue
  (`$6c9c`), escape's clear of the mode byte.

## Findings (task group 5)

- **The front end has no match rules.** `disc-app/src/round.rs` is gone. A
  match is `GameState::new_match` to `GameState::result`; what follows is
  `disc_core::career`, joined in `disc-app/src/flow.rs`. discr-nz3 (closed) and
  its stand-ins (fresh-state constants, best-of rounds, the mid-round revive,
  the app's round winner) are retired.
- **Unattended matches end** from every start value 0..64 of the frame counter
  within 6,000 ticks, against opponent 15 (app test
  `an_unattended_challenge_match_reaches_game_over`, discr-1e1.2.3.6). This
  compares the simulation with its own strictness requirement, not with the
  original frame by frame.
- The front end's front-end choices: the result is shown for 100 VBLs before
  the next match starts, and a finished game waits for fire. The original's
  result screens are `match-hud-and-screens`'.

## Goals / Non-Goals

**Goals:** a match that starts and ends as the original's, decided in `disc-core`.
**Non-Goals:** series and progression, menus, HUD, sounds, training stages.

## Decisions

- `GameState` gains a match record: mode (`$6ca0`), opponent (`$6c60`), clock,
  scores, paused, time-up, finished-sequence count, result. A constructor
  `new_match(config, seed)` replaces `Default` for play. The reseed itself is
  owned by `main-loop-pacing`.
- Tables (`$6296`, `$6716`, `$11542`) become generated constants, like
  `ai/tables.rs`, produced from RAM by a script. No runtime file reading.
- The end test runs once per loop iteration after the passes, as in the
  original, so it sits after the pass loop in `tick_frame`.
- `round_over`/`down` are cleared only by match setup (`$114ee`, `$cd34`).
- Validation is against the oracle: the full-match fixture for score, energy,
  flags and exit; `--call` on `$9e92`, `$11684`, `$11512`, `$cd7c` for each
  opponent and strength class; `--call` on `$81e2` and `$9746`-`$97cc` with
  synthetic clock and scores for time-up and tie. No Hatari comparison exists for
  this window; the provenance file says so.
- Score increments hang off existing damage sites in `disc.rs` and `player.rs`.
- Every wall transfer is gated off in training (`$a5e2`, `$a624`).

## Risks / Trade-offs

- Replaying the whole match needs player 2's animation to be live
  (`live-opponent-animation`); until then the end sequences cannot finish.
- `--call` results depend on a correct input block; each probe commits its inputs.
- The app loses its guessed round screens before `match-hud-and-screens` lands.
  A plain result banner is enough meanwhile.

## Open Questions

- Match length: the program's 5:00 is confirmed on Hatari for opponent 15 (a
  savestate at 4:58). The manual's figure stays unexplained; other opponents
  are oracle-only.
- Entrance on hardware: the oracle runs one loop pass per VBL. Whether the 76
  frames stretch when the ST drops a pass is not measured.
- What the result screen waits for after `$97ea` (floppy; owned by
  `match-hud-and-screens`). The Hatari run passed the exit but what it showed
  was not analysed.
