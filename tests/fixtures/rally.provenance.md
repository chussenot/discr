# rally.ndjson -- provenance

bd discr-1e1.1.2.8. A rally from a **kept** seed, so that the opponent's plan at
row 0 is measured. It stands beside `bonus_code1.ndjson`, whose seed is gone
and whose plan is fitted.

    ./oracle/disc-oracle --timing legacy --seed seeds/match_challenge.seed --frames 240 \
        --autopilot 11 4 10 --trace tests/fixtures/rally.ndjson

sha256 `3bc9ccd3e36ff57ac9dcaf8caffe957a99cf985a560ddfff32ccdc8e9486d25c`.

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`, the
  seed of `match_idle.ndjson`. Challenge mode, opponent 15.
* **Input**: the autopilot recipe of `bonus_code1` (player 1 steers to cell 11
  and fires every 4 frames from frame 10). The oracle is deterministic; the same
  run driven by the `--emit-script` output gives the same bytes.
* **Unpatched.** **Oracle only**, not compared with Hatari.

## rally.ai.json

The opponent's plan at row 0, read from the seed: at `$6dac` the steps
`$e30a (60,54)` and `$e2b2`, the cursor `$6dfc` = `$6dac`, the watched disc
`$6e00` = `$6e3e` (slot 0). The latch (`$e244`, priority 12) is in the trace.

## What is gated (history first)

| run | ticks | stops at |
| --- | --- | --- |
| `--computed-opponent` | 16 | `$6c5d`, the bonus gate's first draw (row 17) |
| `--computed-opponent --resync rng` | 36 | the bonus placed (row 37) |

Bonuses are not modelled, so no replay gets past row 37 for now; the other rows
are there for when they are.

**Superseded.** Bonuses are simulated since bonus-system 2 and 3:
`RALLY_COMPUTED_MIN_AGREE` and `RALLY_DRAWS_MIN_AGREE` are 239, the whole
recording, generator compared. The table above is history.

## The same run without the tile flags (not committed)

With `$9b2c` and `$9b36` NOPed in a copy of the seed (as for
`match_score.ndjson`, but `$6c5d` left alone; seed sha256
`f72927312bff15263f4a489e663b3c3363931c046ffe5e07f7d8008b9216eadc`), 260 frames:
the fed replay agrees to the last row, and the computed one with `--resync rng`
for 41 rows. At row 42 the opponent walks right (`$08`) and disc-core left.
The icon is still armed by `$9aee` (`$6e16` set, `$6e36` = 3), `$d2cc` aims its
new plan at that cell, and disc-core passes it no bonus cell. All 45 calls of
`$d2cc` up to row 45, probed with `--probe` and replayed by
`tests/ai_calls.rs`, are reproduced from the ST's own inputs.

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
