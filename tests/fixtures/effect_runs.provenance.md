# Provenance: `effect_runs.ndjson`, `effects_walk.ndjson`, `effects_flash.ndjson`, `effects_cut.ndjson`

faithful-arena-rendering group 5 (discr-1e1.3.2.5; the `cut` run
discr-1e1.3.2.13): what
`GameState::effects` models, at the end of every main-loop iteration of six
runs.

## Command

```sh
python3 scripts/capture_effect_runs.py \
    --seed seeds/match_challenge.seed --oracle oracle/disc-oracle
```

Seed `match_challenge.seed`, sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
`--check` compares instead of writing. The script runs each trace's own
command again with probes at `$a4ea`, `$a6b2`, `$aae8` and `$9700`, and
refuses if the trace it writes is not the committed one (older traces lack
columns the current oracle adds; the shared columns are compared).

| run | trace | oracle command (besides `--seed`) |
|---|---|---|
| `idle` | `match_idle.ndjson` | `--frames 929` |
| `barrier` | `barrier_match.ndjson` | `--frames 200 --permissive`, `$6c5d` = 31 |
| `rally` | `rally.ndjson` | `--frames 240 --autopilot 11 4 10` |
| `walk` | `effects_walk.ndjson` | `--frames 240 --script` (`WALK_SCRIPT`) |
| `flash` | `effects_flash.ndjson` | `--frames 121`, the seed poked (`FLASH_POKES`: far tiles given hit points, one indestructible, three discs next to them) |
| `cut` | `effects_cut.ndjson` | `--frames 61`, the seed poked (`CUT_POKES`: seven discs by the left wall, player 2's animation hold 3) |

`effects_walk.ndjson` is new: player 1 walks into both side walls and throws.
`effects_walk.ai.json` is the opponent's plan at row 0, a copy of
`match_idle.ai.json` (the same seed).

**Oracle only**, not compared with Hatari.

## What it shows

* The far tiles' flash slots `$769e` (`far`: slot, cell, age) are the
  simulation's on every iteration of the `flash` run, the indestructible tile's
  included.
* The trails, the disc size bands (`disc+$1a`, a serve's first frame with the
  slot's previous size among them), the `$722e` and `$770e` slots and the
  barrier's cursor `$6e18` of the simulation are the original's on every
  iteration (`crates/disc-tools/src/effects_runs.rs`).
* A mark whose picture leaves the screen ends at once (`$12c00`; `$12a0c` does
  the same at `$12ac8`), recorded as age `-1 - picture`: one in the idle run (a
  side wall at depth 2) and one in the `cut` run (depth 1, picture 2). The
  simulation frees the same slot: in the `cut` run six slots are full, and the
  seventh mark (row 19) goes into the one the cut mark left. Without that the
  replay loses it.
* `effects_cut.ai.json` is a copy of `match_idle.ai.json`. The run replays
  every compared value too: at row 27 player 1's hit box once parted, the
  replay having inferred the animation hold one too long after a two-pass frame
  (bd discr-1e1.1.2.12, fixed with the ST-timing recordings in `0dc17c6`).
