# farhit_st.ndjson -- provenance

bd discr-1e1.1.2.13.

    python3 scripts/st_record.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out DIR farhit

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **Oracle** at commit `10d0834`, `--timing st` (`timing.provenance.md`).
  Not compared with Hatari.

| file | rows | sha256 |
|---|---|---|
| `farhit_st.ndjson` | 130 | `4b0b85af232903011d6bc97beef40a1a66fe996663dab6f9c90da514954247de` |

`farhit.ndjson`'s poked seed and frames (`farhit.provenance.md`), unchanged.
`FARHIT_ST_MIN_AGREE` is 129, the whole recording, both modes.

Row 119 holds a count the simulation has already taken down: the iteration it
opens spans two frames and the row is sampled before `$012582`, in the draw,
counts the retired slot. `tracecheck` accepts that when the next row of the
same iteration shows the simulation's value (`sampled_before_draw`).
