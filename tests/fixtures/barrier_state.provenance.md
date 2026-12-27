# barrier_state.ndjson -- provenance

Written with `barrier_window.ndjson` by `scripts/bonus_probes.py`, from the same
run. Seed: `seeds/match_challenge.seed` (not committed), sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
Oracle: `oracle/disc-oracle` as built at bd1d002. **Oracle-only.**

One record per gate call (`$9c52`, state at entry) and per turned disc (`$9bba`,
`$9c2c`): `barrier` is `$6e17` (0 absent, 255 out, 2 then 1 while its last
drawings are erased), `x` `$6e36`, `life` `$6e38`.
