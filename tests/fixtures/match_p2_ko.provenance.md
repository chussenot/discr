# `match_p2_ko.ndjson` — provenance

1152 frames, oracle-only. The same recipe as `match_p2.provenance.md` with
`match_p2_ko.script` (run 1347 of the random search); the run stops on the
oracle's first floppy access.

    ./oracle/disc-oracle --seed seeds/match_challenge.seed \
        --script tests/fixtures/match_p2_ko.script --frames 3000 --trace full.ndjson
    scripts/thin_p2_trace.py full.ndjson tests/fixtures/match_p2_ko.ndjson

Seed sha256 `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
Trace sha256 `385770f6a19cd95d9e7ce353686b009c5271099985e01b2c04406314d03a6db1`.

## What it shows: player 2

States 0-3, 5-8, 12, 15-20, 23, 27: in particular the upward shield (8) at
frames 247-269, and at frame 878 player 2 running out of energy (23, sequence
`$4784`, which it never leaves).
