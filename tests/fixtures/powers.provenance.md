# `power_breaker`, `power_shield`, `power_reach` -- provenance

bd discr-1e1.2.4.11. The tile breaker, shield and long reach, claimed and used
in a running CHALLENGE match. **Oracle**, then confirmed on Hatari
(`powers_hatari.provenance.md`). Player 2, the computer, holds all three; in
about 1,400 searched runs player 1's autopilot never claimed one.

    python3 scripts/power_runs.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --timing legacy --seeds seeds/powers --out tests/fixtures

Seed: `seeds/match_challenge.seed`, sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.

**Patched.** Each run changes the generator `$6c5d` in a copy of the seed, so
that a roll gives the wanted power (values found by search). Player 1 is the
oracle's autopilot. `state_sha256` and the discs' screen position are dropped.

| run | `$6c5d` | also patched | autopilot | rows | sha256 |
|---|---|---|---|---|---|
| `power_breaker` | 3 | `$7648` = 7 | `11 4 10` | 201 | `24621c8dbe74179f25d9c8c8a711a5ba14f5195bdd25a1e1fdbdf1b65b6091f2` |
| `power_shield` | 34 | -- | `13 4 10` | 401 | `67af2886162f6ed12a3eee7f2b9fc4db270ab7eddea2aeadb7ec76e6e4c84380` |
| `power_reach` | 2 | -- | `11 4 10` | 201 | `149abdb0ffb7c7c6a6542ee1bb4585802bd83c3cbc7a110bdc16ba4d0e9decaf` |

`$7648` gives one near-bank cell (bank entry 22) 7 hit points, the
indestructible value: this opponent's floor has no such tile, and the breaker's
own effect is on one.

## What they show (row numbers)

* **Breaker**: 139 player 2 claims it (3 uses, a point); 163 its disc strikes
  the 7-hit-point cell, which goes to 4, uses 2.
* **Shield**: 279 claim (code 4); 394 player 1's disc strikes player 2, which is
  knocked down (state 12) with its energy unchanged at 15; player 1 has the point.
* **Long reach**: 37 claim (code 5); from 153 player 2 moves to meet discs less
  than 28 deep, which its own reach of 26 does not (`bonus_probes.ndjson`,
  `reach`).

## `*.ai.json`

Copies of `rally.ai.json`: the opponent's plan at row 0, read from the seed,
which neither patch touches.

Gated in `mise.toml` with `--computed-opponent` (player 2 and `$6c5d`
computed): 200, 400 and 200 ticks, every row.

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
