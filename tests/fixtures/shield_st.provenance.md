# shield_stance_st, shield_deflect_st -- provenance

bd discr-1e1.1.2.13.

    python3 scripts/st_record.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out DIR shield

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **Oracle** at commit `10d0834`, `--timing st` (`timing.provenance.md`).
  Not compared with Hatari.

| file | rows | sha256 |
|---|---|---|
| `shield_stance_st.ndjson` | 1698 | `9398986423e8bcbd9fb470eb8f1d71abda2dad3a411f047b887dd2b38df764f2` |
| `shield_deflect_st.ndjson` | 2218 | `0f8ac4fbec13c913dfe8e3e8c95e7d46448ce1ba3df493c296cd4ba2b8e6991e` |

`scripts/shield_probes.py`'s 28 and 55 poked runs, unchanged (see
`shield_stance.provenance.md`). Every run replays
(`tests/shield.rs`, `the_st_timing_recordings_replay`).
