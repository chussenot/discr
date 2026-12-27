# Provenance: `effect_runs.ndjson`, `effects_walk.ndjson`, `effects_flash.ndjson`

faithful-arena-rendering group 5 (discr-1e1.3.2.5): what
`GameState::effects` models, at the end of every main-loop iteration of five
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
* One mark (idle run, a side wall at depth 2) ends at its age 9: its fourth
  picture is off the screen, and `$12b2a` adds 2 to the slot's state byte
  (`$12c00`; `$12a0c` does the same at `$12ac8`). The simulation has no screen,
  so it keeps that slot for the list's length.
