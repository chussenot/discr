# `power_p1_breaker`, `power_p1_shield`, `power_p1_reach` -- provenance

bd discr-1e1.2.4.13. **Player 1** holding and using the tile breaker, shield and
long reach in a running CHALLENGE match; `powers.provenance.md` has the same
three held by the computer. **Oracle only**, not compared with Hatari.

    python3 scripts/player_power_runs.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --timing legacy --seeds seeds/powers --out tests/fixtures

Seed: `seeds/match_challenge.seed` (gitignored), sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.

**Patched.** Each run changes the generator `$6c5d` in a copy of the seed, so
that a roll gives the wanted power. The breaker's run also writes 7 hit points,
the indestructible value, to every cell of the far wall (`$759e`, `$75a6`, ...
`$75d6`). Player 1's joystick is a fixed programme in the script, found by
running random ones. `state_sha256` and the discs' screen position are dropped.

| run | `$6c5d` | rows | patched seed sha256 | fixture sha256 |
|---|---|---|---|---|
| `power_p1_breaker` | 177 | 560 | `cf1c4913d5b1db64dfe2d35e7a823efce3e60153ffc537eb27a68d96040249c2` | `b9483cbe23095adae974e2593c714c83880fb9eadf16bbe73dfd0a7bc96e7257` |
| `power_p1_shield` | 90 | 430 | `fe6f6732ebfce8e22bcba0e9cceb3ac6c1b8cb9a3eb3f4e5103894a6a2764c83` | `29c717122732c86f2a954a94e8086ca0c2d8c5c337d0cdd5629c4df099980aac` |
| `power_p1_reach` | 125 | 450 | `801cf1d861ff077150c3ded9b2622aaff72737f7533e72e2375a7283cd8f9bca` | `2fcbaa573c565675fb59382075a461bf076e4ff0dedcade869d669380d2e496b` |

## What they show (frames)

Player 1's claim is `$9fc6` writing `$6d1c`; the uses were probed.

* **Breaker**: claim at 383 (code 3, 3 uses); at 528 player 1's disc takes a
  7-hit-point cell to 6 and a use is spent (`$a04c`).
* **Shield**: claim at 285 (code 4); at 379 player 2's disc strikes player 1,
  whose energy stays as it was (`$1117c`).
* **Long reach**: claim at 380 (code 5); from 391 player 1 meets a disc deeper
  than its own reach allows (`$11334`).

Each recording stops agreeing with disc-core if its own power's effect is taken
out of `powers.rs` (checked by hand: breaker at 528, shield at 375, reach at
391), and only that one does.

## `*.ai.json`

Copies of `rally.ai.json`: the opponent's plan at row 0, which no patch touches.

Gated in `mise.toml` with `--computed-opponent`: 559, 429 and 449 ticks, every
row.

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
