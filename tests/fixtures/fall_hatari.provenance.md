# fall_hatari.ndjson -- provenance

bd discr-1e1.2.2.8. One fall of player 1 on Hatari 2.6.1 (EmuTOS 1.4, 512k US),
against the order `fall_p1.ndjson` and `fall_p2.ndjson` show on the oracle.

    cp tmp/match_challenge.sav "$W"/
    python3 scripts/fall_hatari.py --state "$W"/match_challenge.sav --workdir "$W" \
        --disk "Disc (1990)(Loriciel)[cr Exo-7].st" \
        --tos emutos-512k-1.4/etos512us.img --out tests/fixtures/fall_hatari.ndjson

Savestate sha256 `c7d7ebad779642dbc0af457a31552036c76d36eafa90381cd0c9342bcb31a634`
(gitignored, written by `scripts/collect.py`). The one patch: the walk copy
under player 1 (`$768e`, cell 15) zeroed during play. The computer opponent
stays on. Rows are sampled at each update pass (`$a4ea`); `counter` is `$6ab4`,
and two passes can share one. `end_of` rows are the two increments of `$6c83`.
Not replayed by `tracecheck`, and not deterministic to the frame: the frame the
poke lands on varies between runs.

## What it shows

State 31 first, then player 1's lost and player 2's won flags, with player 2
entering state 26; the faller's sequence ends 23 counts after the fall and the
winner's 231 after it, which ends the match. The order is the oracle's. The
oracle's figures for the two ends are 25 and 246 frames: here the counter is
sampled per pass, and the match has its own load.
