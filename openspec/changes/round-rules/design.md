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
| Start positions | x `$9f`, row 18 / 54, pending state `$13` (`$1147e`, `$ccba`) |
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

- Manual versus program on match length: the program is assumed right. Confirm on
  Hatari for one opponent.
- Two-player matches: which `$6c60` value indexes the arena, cap and clock tables?
- Entrance: how long, where it ends, and whether the clock already runs (setup
  order says it does).
- What the result screen waits for after `$97ea` (floppy; owned by
  `match-hud-and-screens`).
