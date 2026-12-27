# bonus_hatari.ndjson -- provenance

    python3 scripts/bonus_hatari.py --state <copy of match_challenge.sav> \
        --workdir <scratch dir> --out tests/fixtures/bonus_hatari.ndjson

**Hatari**, ST, EmuTOS 1.4. Savestate: `tmp/match_challenge.sav` as cached by
`scripts/collect.py` (not committed), sha256
`c7d7ebad779642dbc0af457a31552036c76d36eafa90381cd0c9342bcb31a634`. No input.
One patch per run: D0 at `$9d30`, the roll (0 for the barrier, 8 for a
double-damage tile). Breakpoint positions within a frame are not comparable with
the oracle's; `counter` is `$6ab4`.

* `barrier`: x 64; a disc coming toward player 1 is turned at 7462, **another
  disc, moving away from him, at 7463 while the barrier is already retracting**,
  and the retraction ends at 7469.
* `unclaimed`: tile rolled at 7235, withdrawn at 7494 (259 counts), two removal
  draws, next object at 7756. Nothing releases it early.

Screenshots of the barrier were taken and looked at, not committed (the game's
art): a green figure holding a white ball on a pink disc on the floor at mid
depth, dissolving in a dither as it goes.
