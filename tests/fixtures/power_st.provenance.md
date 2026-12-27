# power_*_st, power_p1_*_st -- provenance

bd discr-1e1.1.2.13.

    python3 scripts/st_record.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out DIR power power_p1

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **Oracle** at commit `10d0834`, `--timing st` (`timing.provenance.md`).
  Not compared with Hatari.

Made for bd discr-1e1.1.2.13 and re-timed for discr-1e1.1.2.19, so that each
shows the effect it is named for. `power_breaker_st` and `power_reach_st` are
the recipes of `powers.provenance.md` unchanged: their effects happen at the
legacy rows. The other four were searched again (the generator is drawn a
different number of times before the roll, and player 1's legacy programmes
claim nothing under this timing); the values are `ST_RUNS` in
`scripts/power_runs.py` and `scripts/player_power_runs.py`. Player 1's
programmes are random ones (values and hold times drawn at random until the
effect happened); each claim (`$9fc6` writing `$6d1c`) was confirmed with
`--watch 0x6d1c 0x6d1e`. The `.ai.json` files are `rally.ai.json`. Every row
replays with `--computed-opponent`, and `crates/disc-core/tests/st_effects.rs`
reads each effect off the trace.

| file | `$6c5d` | player 1 | rows | what shows it (row) | sha256 |
|---|---|---|---|---|---|
| `power_breaker_st` | 3, `$7648` = 7 | autopilot `11 4 10` | 201 | 163: a 7-hit-point cell of `grid` loses hit points, `bonus_6d9a` 3 | `26f5f750178ba582360f8168fbb7600ee589b48a25d520738b5cb6c051b82b25` |
| `power_shield_st` | 176 | autopilot `11 4 10` | 401 | 351: player 2 knocked down, `energy` unchanged, player 1's `score` +1, `bonus_6d9a` 4 | `f9585e2d1dc7635f71f89a5214ce1c635c5f9a263ac0c18523e7fe95faa2228a` |
| `power_reach_st` | 2 | autopilot `11 4 10` | 201 | 153: player 2's disc `hook` `$a7d8` at a `wz` less than `y - reach`, `bonus_6d9a` 5 | `5679d6091eed69bec8f7ee4203e54f318a422f7489fd82dfc4465e9ac59ebeae` |
| `power_p1_breaker_st` | 157, far wall = 7 | programme | 560 | claim at frame 393 (code 3); 526: a 7-hit-point cell of `banks` loses hit points | `28d45dca7d49c0ed28cb29aa30bf5cb746b65fe3f1dd5597807dbae9c899cba1` |
| `power_p1_shield_st` | 4 | programme | 450 | claim at 148 (code 4); 424: player 1 knocked down, `energy` unchanged, player 2's `score` +1 | `7eba3cb30e263b3c7e7da7343180d296cbe176160b7b734e293fe5d47ba92358` |
| `power_p1_reach_st` | 96 | programme | 450 | claim at 173 (code 5); 201: player 1's disc `hook` `$a78e` at `wz` 52, past `y + reach` = 30 | `e8203e23296daf4d542be2d282fb194ba7f255735269ef4bcf28378144aa7f95` |
