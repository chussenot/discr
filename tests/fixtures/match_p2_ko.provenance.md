# `match_p2_ko.ndjson` — provenance

1152 frames, oracle-only. The same recipe as `match_p2.provenance.md` with
`match_p2_ko.script` (run 1347 of the random search); the run stops on the
oracle's first floppy access.

    ./oracle/disc-oracle --timing legacy --seed seeds/match_challenge.seed \
        --script tests/fixtures/match_p2_ko.script --frames 3000 --trace full.ndjson
    scripts/thin_p2_trace.py full.ndjson tests/fixtures/match_p2_ko.ndjson

Seed sha256 `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
Trace sha256 `fff46af8868f3ea55da0ef613fa044a6974ab9cec261a37780e11a3b3372152f`.

## What it shows: player 2

States 0-3, 5-8, 12, 15-20, 23, 27: in particular the upward shield (8) at
frames 247-269, and at frame 878 player 2 running out of energy (23, sequence
`$4784`, which it never leaves).

Re-recorded with the `h` column (`$6d9a`, the opponent's held power; bd
discr-1e1.1.1.11): every other column is byte for byte as before.

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
