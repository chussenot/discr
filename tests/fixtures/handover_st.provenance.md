# handover_st, farbank_st -- provenance

bd discr-1e1.1.2.13.

    python3 scripts/st_record.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out DIR handover farbank

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **Oracle** at commit `10d0834`, `--timing st` (`timing.provenance.md`).
  Not compared with Hatari.

| file | rows | sha256 |
|---|---|---|
| `handover_st.ndjson` | 450 | `18a06a3a44b0dc51342d5783724ccc7338b54d35f486129839fd4dc97fe345b8` |
| `farbank_st.ndjson` | 295 | `fe564edc1ac438f4692a79498cb188a2c4a383010b6a72ce8cd4f245c58c01d3` |

The recipes of `handover.provenance.md` (player 1 walks left, frames 5 to 30)
and `farbank.provenance.md` (no input), from today's seed: the legacy files are
from earlier seeds that are gone (bd discr-1e1.1.2.16). This seed places a bonus
at row 37, which a replay with player 2 fed cannot roll, so both are gated with
`--computed-opponent` (449 and 294 ticks, every row). The `.ai.json` files are
`match_idle.ai.json`: the same seed, the same plan at row 0.

`state_sha256` and the discs' `sx`/`sy` are dropped.
