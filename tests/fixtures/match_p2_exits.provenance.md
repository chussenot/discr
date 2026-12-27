# `match_p2_exits.ndjson` — provenance

1890 frames, oracle-only: five short recordings one after the other (each starts
again at `"f":0`), made for the exits the two long matches miss. Seed as in
`match_p2.provenance.md`. `match_p2_exits.script` holds the five scripts, each
under a `# run N: --frames M` line; for each part, save its script and run

    ./oracle/disc-oracle --seed seeds/match_challenge.seed \
        --script part.script --frames M --trace full.ndjson
    scripts/thin_p2_trace.py full.ndjson part.ndjson

then concatenate the parts in order. sha256 of the result:
`9b08902a63768df62939ac24fa22b20f95612bc85410163f96bd8fb55121010b`.

## What it shows: player 2

* letting go of the upward shield: state 8 -> 17 with `$499c`;
* letting go of the right shield: 10 -> 17 with `$4988`;
* a missed intercept: 18 -> 17 with `$462e`;
* a missed state 19 catch: 19 -> 17 with `$465a`.

Never recorded in any of the three: a turn from one stance to another, and
letting go of the left shield.
