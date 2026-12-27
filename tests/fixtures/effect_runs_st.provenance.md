# effect_runs_st, effects_{walk,flash,cut}_st -- provenance

bd discr-1e1.1.2.21. `effect_runs.provenance.md` under ST timing
(`timing.provenance.md`): the same frames, pokes and programmes.

    python3 scripts/capture_effect_runs.py --timing st

Seed `seeds/match_challenge.seed` (gitignored), sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`. Oracle only.
`idle`, `barrier` and `rally` are probes over `match_idle_st`,
`barrier_match_st` and `rally_st`, which the script checks it rewrites; the
other three traces are written by it, with `.ai.json` copies of
`match_idle_st.ai.json`. The idle match ends at row 632 here and has no
barrier (the `barrier` run has it). `crates/disc-tools/src/effects_runs.rs`
compares every iteration.

| file | sha256 |
|---|---|
| `effect_runs_st.ndjson` | `2248bcbf2bd6368f5c8f3bc9004744d21373ae665a233aa29aa42f2750d66bed` |
| `effects_walk_st.ndjson` | `7c02b5d8c0e767b7fbed1ea5a14503acc4094fa6a71cf1e1bffb3a72c8491828` |
| `effects_flash_st.ndjson` | `4498d3ea1aeb58e80ce253659083ebe50e6fb513def269488217843667892274` |
| `effects_cut_st.ndjson` | `011b8a924e1623b97fca1ebc33fbbb76f891c5d8b017b2cdcc522f036705850a` |
