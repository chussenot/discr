# match_idle.ndjson -- provenance

round-rules 1.2 (bd discr-1e1.2.3.1). One whole match with no input, from the
seed to the last frame before the first floppy access.

    ./oracle/disc-oracle --timing legacy --seed seeds/match_challenge.seed \
        --frames 929 --trace tests/fixtures/match_idle.ndjson

sha256 `ec0d69a35801e1136010b7528d0e0cb0c1af6497dbbab6537b7a8cf401676eb9`.

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
  Challenge mode, opponent 15, clock 4:58, both scores 0.
* **Not compared with Hatari frame by frame.** The oracle is the only source of
  these rows. `scenarios/match_exit.yaml` reaches the same end writers on
  Hatari (see `match_end.provenance.md`).

What it shows (frame = the trace row; a write on frame N shows in row N+1):

| row | event |
| --- | --- |
| 158, 248, 281, 346, 530, 646 | player 2's score goes 1..6 |
| 530, 646 | player 1's energy goes 5 -> 2 -> 0; row 646 also sets `$6cac` (lost) |
| 654 | `$6d2d` (player 2 won) |
| 718 | `finished` 1: player 1's defeat sequence ended (`$10abe`) |
| 906 | `finished` 2: player 2's victory sequence ended (`$c3b6`) |
| 907 | clock run flag cleared (`$97ea`) |
| 926 | `in_match` (`$6c4a`) cleared (`$97f4`) |

The file is 1.9 MB: every row is needed to replay it, so it is not thinned.

## match_idle.ai.json

The opponent's plan at row 0, which has no column, for `tracecheck
--computed-opponent`. Read from this trace's own seed: at `$6dac` the steps
`$e30a (60,54)` (walk) and `$e2b2` (wait), the cursor `$6dfc` = `$6dac`, the
watched disc `$6e00` = `$6e3e` (slot 0). The latch (`$e244`, priority 12) is in
the trace.

Gated in computed mode (`MATCH_IDLE_*` in `mise.toml`): all 928 ticks, with
the generator computed and with `--resync rng`; 282 with own pacing. History:
the computed replay stopped at row 389 until player 1 caught their own disc (bd
discr-1e1.2.3.8), and at row 578 (`577` ticks) until the barrier turned discs
back (bonus-system group 6). Own pacing stops at row 283 because the original's
iteration runs out of CPU time there (`pacing_cost.provenance.md`). A fed
replay (no `--computed-opponent`) agrees for 36 ticks and stops at the first
bonus placed (row 37), which it cannot roll. The `tracecheck` test
`the_end_of_the_idle_match_reproduces_to_the_last_row` replays rows 700..928,
fed, to the exit and past it.

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
