# rally_st, double_damage_st, barrier_match_st -- provenance

bd discr-1e1.1.2.13.

    python3 scripts/st_record.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out DIR rally double_damage barrier_match

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **Oracle** at commit `10d0834`, `--timing st` (`timing.provenance.md`).
  Not compared with Hatari.

The recipes of `rally.provenance.md` and `barrier_match.provenance.md`,
unchanged; the `.ai.json` files are the legacy ones (the same seeds, the same
plan at row 0). Every row replays with `--computed-opponent`.

`double_damage_st` (re-timed for bd discr-1e1.1.2.19) is player 1 on
`--autopilot 16 2 10`: with the legacy `11 4 10` player 2 does not collect the
power under this timing. Row 179: player 1, at `energy` 5, is knocked out by a
disc of `dmg` 3 (0 left), `bonus_6d9a` 1. Asserted by
`crates/disc-core/tests/st_effects.rs`.

| file | rows | sha256 |
|---|---|---|
| `barrier_match_st.ndjson` | 200 | `837f8a95324a80720bf1430dc479f808b8a50265cfa259edf6970e52b6a078a1` |
| `double_damage_st.ndjson` | 245 | `24657867426b512b6653aa661697f6774805edd31bfd1ec3a2f20a7f22039cdb` |
| `rally_st.ndjson` | 240 | `0d716b81cd06c81bff50103305e368c98601cefbd4b7c1642d1c688ce143e5a1` |
