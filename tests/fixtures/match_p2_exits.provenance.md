# `match_p2_exits.ndjson` — provenance

1890 frames, oracle-only: five short recordings one after the other (each starts
again at `"f":0`), made for the exits the two long matches miss. Seed as in
`match_p2.provenance.md`. `match_p2_exits.script` holds the five scripts, each
under a `# run N: --frames M` line; for each part, save its script and run

    ./oracle/disc-oracle --timing legacy --seed seeds/match_challenge.seed \
        --script part.script --frames M --trace full.ndjson
    scripts/thin_p2_trace.py full.ndjson part.ndjson

then concatenate the parts in order. sha256 of the result:
`ad6e022b9be693dc2a1697204bc8b3037ac2ad2d276a5f728fb55aca23d7eda1`.

## What it shows: player 2

* letting go of the upward shield: state 8 -> 17 with `$499c`;
* letting go of the right shield: 10 -> 17 with `$4988`;
* a missed intercept: 18 -> 17 with `$462e`;
* a missed state 19 catch: 19 -> 17 with `$465a`.

Never recorded in any of the three: a turn from one stance to another, and
letting go of the left shield.

Re-recorded with the `h` column (`$6d9a`, the opponent's held power; bd
discr-1e1.1.1.11): every other column is byte for byte as before.

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
