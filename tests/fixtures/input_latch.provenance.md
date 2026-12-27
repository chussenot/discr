# `input_latch_*` — provenance

OpenSpec change `input-devices`, task 1.1 (bead discr-1e1.4.2.1). The fire
latch and which joystick port drives which player.

    make -C oracle
    python3 scripts/input_latch.py --seed seeds/match_challenge.seed

The command rewrites the six `.ndjson` files from the five `.script` files
here, byte for byte on a second run, and asserts every statement below.

* **Seed**: `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`
  (`$6ab4` = 7198). Gitignored.
* **Poked seeds**: the seed is a one-player match. The script writes a
  temporary copy with these bytes changed (and the sidecar hash with it). They
  are states set by hand, not captured from a real two-player match.

| name | bytes | meaning |
| --- | --- | --- |
| `two` | `$6da0`=0 | two players; player two has `discs_out` 2 of `disc_cap` 4 |
| `two-nodisc` | `$6da0`=0, `$6d8d`=2 | player two's `disc_cap` = `discs_out`: no disc to throw |
| `two-swapped` | `$6da0`=0, `$6c97`=`$ff` | ports exchanged |

Player one has `disc_cap` 0 and `discs_out` 0 in the seed, so it never has a
disc to throw.

* **Re-generated** (polish1, bd discr-1e1.4.2.14): the oracle's rows had gained
  `barrier_6e17`, `life_6e38` and `pos_6e36`. Compared row by row with the
  files before, every value they held is unchanged; only those three columns
  were added. The script runs the oracle with `--timing legacy`
  (`scripts/oracle_timing.py`).
* **Re-recorded** for task group 2 with the oracle that emits `pass_joy2`
  (`$6c59` per pass), from the same seed. The first recording lacked the column,
  so a replay drove player two from `$6da1` and left the recording on frame 30
  (bead discr-1e1.4.2.9). The frame-19 `discs[1].vel_x` divergence of bead
  discr-1e1.4.2.7 no longer showed with either recording when group 2 started.
* **Columns**: the oracle's trace row plus `pass_in` and `pass_out`, one
  `[$6c58, $6c59]` pair per pass, taken with `--probe` before (`$96c2`) and
  after (`$96c6`) the player dispatcher `$10eac`. The trace's `pass_joy` is
  `$6c58` after the dispatcher, so it already has fire cleared.
* **Authority**: oracle only. NOT compared with Hatari.

| file | script | seed | rows | shows |
| --- | --- | --- | --- | --- |
| `input_latch_walk` | `walk` | `two-nodisc` | 84 | both players: press while walking is used once; a change with the button held restores it; turn state does not use it; idle with fire never walks |
| `input_latch_depth` | `depth` | `two-nodisc` | 60 | moving up uses fire; with down held it is never used |
| `input_latch_disc` | `disc` | `two` | 50 | same press: used on player one (no disc), kept on player two (has a disc, throws) |
| `input_latch_ports` | `ports` | `two` | 42 | port 1 moves player one, port 0 player two |
| `input_latch_swapped` | `ports` | `two-swapped` | 42 | the same script, sides exchanged |
| `input_latch_busy` | `busy` | `two` | 190 | frames with two passes: fire used by the first is absent in the second |

A report scripted for frame `f` reaches the game half a frame into the next
run, after that frame's pass, so the first row whose passes see it is `f + 2`
(oracle IKBD delay, see `oracle/README.md`). Only `input_latch_busy` has rows with two
passes. A report can also land during a dispatch; the busy script (random
reports, one of many tried) was chosen so that none does.

`swap_6c97` is `$6c97` at the last pass, for replay. `tracecheck --latch`
feeds these recordings' `pass_in` reports into a latch and leaves the clearing
of fire to disc-core (`crates/disc-tools/tests/two_player.rs`).

## Checks that leave no fixture

The same script compares all 1 MB of RAM, frame by frame, with an idle run,
ignoring the supervisor stack `$7d00-$7e25`:

* 22 keys (both of the manual's maps except P, arrows, space), one-player and
  two-player: only `$6c56` differs. Each key is held two frames.
* Port 0 in a one-player match (right, then fire): only `$6c59` differs.
* Scancode `$19` (the P key, in the manual's second map): no more game passes.
  It is the pause key (`$8380`).
