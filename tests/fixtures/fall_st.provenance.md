# fall_p1_st, fall_p2_st -- provenance

bd discr-1e1.1.2.13.

    python3 scripts/st_record.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out DIR fall_p1 fall_p2

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **Oracle** at commit `10d0834`, `--timing st` (`timing.provenance.md`).
  Not compared with Hatari.

| file | rows | sha256 |
|---|---|---|
| `fall_p1_st.ndjson` | 322 | `398977fa03fcc6f08f176a25b5a95c9e105ec677c23323ef397b2734c0f57eff` |
| `fall_p2_st.ndjson` | 311 | `618f74719aa689a09ee9382fa6ca1c137a9e40476fd54cdc078c1b8a1f07ccbd` |

The poked seeds of `fall.provenance.md`, unchanged, run to the floppy access.
`sx`, `sy` and the columns listed there are dropped, **except `gate_6e3c`**:
without it a replay counts the bonus gate from a fresh match's value instead of
the poked `$7fff` and rolls a barrier at row 140 (the drift of
bd discr-1e1.1.2.16, which the legacy files do not have because the column did
not exist when they were recorded).

Gates: 321 and 310, every row, with `--skip-waived` and with nothing waived.
With nothing waived, `fall_p1_st` also exercises the replay's seeding: the
opponent's animation cursor moves in a two-pass frame, and the row's frame
block says in which pass (`tracecheck`'s `seed_from`).
