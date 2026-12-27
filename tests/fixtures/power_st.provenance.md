# power_*_st, power_p1_*_st -- provenance

bd discr-1e1.1.2.13.

    python3 scripts/st_record.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out DIR power power_p1

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **Oracle** at commit `10d0834`, `--timing st` (`timing.provenance.md`).
  Not compared with Hatari.

The seeds and inputs of `powers.provenance.md` and `powers_p1.provenance.md`,
unchanged; the `.ai.json` files are `rally.ai.json`. Every row replays with
`--computed-opponent`.

**They do not all show what their names say.** The generator is drawn a
different number of times before the roll, so the same poke of `$6c5d` gives
another power: `power_breaker_st` and `power_reach_st` give player 2 the
legacy codes, `power_shield_st` gives code 2 and no shield, and player 1's
three were not shown to reach their claims. The legacy recordings remain the
evidence for those effects (bd discr-1e1.1.2.13; follow-up in the report).

| file | rows | sha256 |
|---|---|---|
| `power_breaker_st.ndjson` | 201 | `26f5f750178ba582360f8168fbb7600ee589b48a25d520738b5cb6c051b82b25` |
| `power_p1_breaker_st.ndjson` | 560 | `b79f29f78a76d8ef7d3835c924ad5d8b2f2f1bc487223667c83bcf1ecc225672` |
| `power_p1_reach_st.ndjson` | 450 | `96915663f63b6f041c6af3210822d9aebe8fed9877b63572e7e07cff02298d1c` |
| `power_p1_shield_st.ndjson` | 430 | `f2f3c3ec5e296c8f7b5d0e1fa7cde9651d49701a8d5350ad27e04ce4e4cb3251` |
| `power_reach_st.ndjson` | 201 | `5679d6091eed69bec8f7ee4203e54f318a422f7489fd82dfc4465e9ac59ebeae` |
| `power_shield_st.ndjson` | 401 | `c80dafb3888538d64c89635a649033f03e3533e3fa192dc225c6d4de0464bc85` |
