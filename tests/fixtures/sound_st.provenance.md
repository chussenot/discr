# sound_events_st, sound_<run>_st, sound_starts_st, sound_rebounds_st -- provenance

bd discr-1e1.1.2.21. `sound_events.provenance.md`, `sound_starts.provenance.md`
and `sound_rebounds.provenance.md` under ST timing (`timing.provenance.md`).

    python3 scripts/sound_log.py --seed seeds/match_challenge.seed --timing st \
        --out tests/fixtures/sound_starts_st.ndjson \
        --rebounds-out tests/fixtures/sound_rebounds_st.ndjson
    python3 scripts/sound_log.py --seed seeds/match_challenge.seed --timing st \
        --runs idle,rand6,hold_up,patch_p1_dies,patch_clock,patch_two_down,patch_two10,patch_two15 \
        --full --traces DIR --out DIR/log

then, as for the legacy files, `head -n ROWS DIR/<run>.ndjson` of every run but
`idle` through `scripts/thin_st_trace.py` into `sound_<run>_st.ndjson` (ROWS as
in the legacy table: 80, 70, 30, 30, 70, 100, 200), and `sound_events_st.ndjson`
is the lines of `DIR/log` with `frame` below the run's rows (`idle`:
`match_idle_st.ndjson`, 633). The `.ai.json` files are copies of
`match_idle_st.ai.json`.

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **Oracle** at commit `bb74c75`'s source, `--timing st`. Oracle only, not
  compared with Hatari, nothing listened to.

Every run replays to its last row with every start on its frame, with its sample
and priority, and nothing else (`crates/disc-tools/src/sounds.rs`, which also
asserts that each run still reaches the sites it is kept for).

Under ST timing the legacy programmes no longer reach player 1's throw (`$a8ae`)
or the falls `$10664` and `$10722`: the ST log adds `holds392`, `rand141` and
`rand292` (`st_programmes`). With them it reaches the same 25 of 29 sites as the
legacy log.

| file | sha256 |
|---|---|
| `sound_events_st.ndjson` | `c1af23e751aba8e5424fbb24f79ad4cb9ebe2166d5bc7e578ff5a1fcd2a3c62b` |
| `sound_starts_st.ndjson` | `d2c78f257ddb8d09548f1cdf2403c6b8fd5448426052c44777895b6a459e8996` |
| `sound_rebounds_st.ndjson` | `fe7785b8d652c10b6b0108669392837ccecc19622563b0916862a96810230537` |
| `sound_rand6_st.ndjson` | `d34ca03ab235934bfb7e9389083b528de822c0de68dafed7e686299bf62af0d6` |
| `sound_hold_up_st.ndjson` | `bd61943bef90a74e231231bef4d56517ff81b9cd7b3915b66ac145ca4381d350` |
| `sound_patch_p1_dies_st.ndjson` | `5486774aaf219f61ab46f6f686fb95c60773f932248b7d9b1cb3656d79f383c3` |
| `sound_patch_clock_st.ndjson` | `be8d1cad708729beb40db251a093fe3e820be66858555f31ae4a42018dfc9792` |
| `sound_patch_two_down_st.ndjson` | `039bdba8777a4db8c2c0ff3c039e16ed42a9183ac46c1692a8bf9b8cb283757e` |
| `sound_patch_two10_st.ndjson` | `dd9caef7aa1cad16d6e12c776cdfa8632eb326d1e39a3f1070c48515b55fbaa3` |
| `sound_patch_two15_st.ndjson` | `e0af325f3319c24a85d0b4f204aa527c4878d98447c6f49e019f0abe89b5be01` |
