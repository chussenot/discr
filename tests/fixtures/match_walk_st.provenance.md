# match_walk_st -- provenance

bd discr-1e1.1.2.13. `match_walk`'s recipe under `--timing st`:

    python3 scripts/match_whole.py --timing st --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out tests/fixtures \
        --input-seed 10 --rows 230 --name match_walk_st

Seed and oracle as `match_whole_st.provenance.md`. Oracle only.

| file | rows | sha256 |
|---|---|---|
| `match_walk_st.ndjson` | 230 | `0d9f11faae582a399c0e50124c4e33d2516153de3902a08d3a8a20766735c467` |

Every row replays from the simulation's own set-up
(`computed::training_stages::another_match_under_st_timing_replays_from_set_up`).
Own pacing is not tested on it: it is a known limit under this timing.
