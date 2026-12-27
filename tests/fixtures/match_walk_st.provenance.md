# match_walk_st -- provenance

bd discr-1e1.1.2.13. `match_walk`'s recipe under `--timing st`:

    python3 scripts/match_whole.py --timing st --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out tests/fixtures \
        --input-seed 10 --rows 230 --name match_walk_st

Seed, set-up entry and oracle as `match_whole_st.provenance.md` (recorded again
2026-12-27, bd discr-1e1.1.2.26). Oracle only.

| file | rows | sha256 |
|---|---|---|
| `match_walk_st.ndjson` | 230 | `f554c3ccd79c72ce49b9d9cbb3594efa8322b59f318573c46e20a8ef68f172f7` |

Every row replays from the simulation's own set-up
(`computed::training_stages::another_match_under_st_timing_replays_from_set_up`).
Own pacing is not tested on it: it is a known limit under this timing.
