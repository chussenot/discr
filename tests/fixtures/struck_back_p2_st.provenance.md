# struck_back_p2_st.ndjson -- provenance

bd discr-1e1.1.2.21. `struck_back_p2.provenance.md` under ST timing
(`timing.provenance.md`), the same pokes; the rows fall where the legacy ones do.

    python3 scripts/st_record.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out tests/fixtures struck_back_p2

Seed `seeds/match_challenge.seed` (gitignored), sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`, poked. Oracle
only, not natural play. 268 rows, sha256
`676d05ca502af26bbecf430e16c10c9b192edaf88d6bf7711806dfcb55e536c0`.

| row | event |
| --- | --- |
| 31 | the disc strikes player 2: state 31, sequence `$49ce`, energy 15 to 12 |
| 33 | player 1 wins |
| 56, 265 | `finished` 1 and 2 |
| 266 | the clock stops |

Gated whole in `mise.toml`, with and without `--skip-waived`; asserted by
`crates/disc-core/tests/st_effects.rs`.
