# barrier_window.ndjson -- provenance

201 frames (390-590) of an idle match, written by

    python3 scripts/bonus_probes.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out tests/fixtures

Seed: `seeds/match_challenge.seed` (not committed), sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
Oracle: `oracle/disc-oracle` as built at bd1d002.

**Oracle-only.** No patch and no input: the game's own roll spawns a barrier at
x 32 (gate call of frame 393), a disc of player 2 crossing depth 40 at frame 577
is turned back (`vz` -1 -> 1), and the barrier is gone by frame 586. Hatari
showed the same mechanism in another match (`bonus_hatari.ndjson`), not this
window. The trace columns do not hold the barrier's state: see
`barrier_state.ndjson`.
