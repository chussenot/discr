# bonus_code1_st.ndjson -- provenance

bd discr-1e1.1.2.21. What `bonus_code1.ndjson` shows (double damage caught live
on a tile) under ST timing. Not the same recipe: the legacy recording's seed is
gone (`bonus_code1.provenance.md`), so the generator `$6c5d` (0x20) was searched
with the same `--autopilot 11 4 10` on the present seed.

    python3 scripts/st_record.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out tests/fixtures bonus_code1

Seed `seeds/match_challenge.seed` (gitignored), sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`, `$6c5d`
poked. `--timing st`, oracle only. `bonus_code1_st.ai.json` is `rally.ai.json`.
300 rows, sha256
`6c1fc75fa827ea0c313fdc693ffb1c098182bad10c66e0cb07ac8efa2c306c0b`.

Row 155: player 2 claims code 1. Row 179: one disc takes the `grid` cell 7 from
(2, 4) to destroyed, `code_6d9e` 5 to 4; a plain disc (damage 3) would leave 1.
Asserted by `crates/disc-core/tests/st_effects.rs`; gated whole with
`--computed-opponent` (299 ticks, the opponent and generator computed).
