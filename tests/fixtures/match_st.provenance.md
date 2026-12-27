# match_score_st, match_timeup_*_st, match_keys_st, match_entrance_st -- provenance

bd discr-1e1.1.2.13.

    python3 scripts/st_record.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out DIR match

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **Oracle** at commit `10d0834`, `--timing st` (`timing.provenance.md`). Oracle
  only. `match_entrance_st` was recorded again 2026-12-27, entered as the game
  enters a set-up (bd discr-1e1.1.2.26, `--palette-black`). The patches and scripts are `scripts/match_probes.py`'s (`match_score`'s
  random byte apart); its
  call probes are not run again, since a routine's result does not depend on the
  timing.

| file | rows | sha256 |
|---|---|---|
| `match_score_st.ndjson` | 233 | `16fe815e7873231cbf6f246f4f66134b0a53ecc7d0c256092ea5ec77dfe9903b` |
| `match_timeup_p1_st.ndjson` | 248 | `c76e2db53efab134db477b5afccb2b5d69d5c3c7a93d72d9a384ab124e7b108e` |
| `match_timeup_p2_st.ndjson` | 264 | `1ca806c250be6b67ae29cba3872d8d3523eda11285480675b9f5cfbce030aa21` |
| `match_timeup_tie_st.ndjson` | 200 | `080b1246803288e1bcbf1a664c1f8df93b39ce425b5c2fb24234e415accd2b07` |
| `match_timeup_training_st.ndjson` | 96 | `5e22d43894322864b2314ad7ae9fc00fc33943f0d87650dbd9539b5b2c430e26` |
| `match_keys_st.ndjson` | 126 | `06f050450e1e55c2a5a96d6b3b956d5001e2996ee0b59c7b7a80a9ab10c32ef7` |
| `match_entrance_st.ndjson` | 131 | `06c75659b67faefb0280716d03228c8b88e77fbff83b1f5fe3ae47af1de0f8ee` |

`match_score_st` uses `$6c5d` = 44 (`SCORE_RNG_ST`; the legacy 60 ends 0 to 1
under this timing, bd discr-1e1.1.2.19): player 2 scores by a body hit (row
133) and two destroyed tiles (177, 221), 0 to 3, the legacy rows.
`match_timeup_tie_st` is the recipe unchanged and does show the tie: time is up
on 0-0 from row 11, play goes on, player 2's point is on row 139 and the verdict
(`end_flags`) on row 141. An earlier note here misread its final 0 to 1 as no
tie. `crates/disc-core/tests/st_effects.rs` asserts both. `match_entrance_st`'s
set-up is at row 38 (39 in the legacy file). Every row replays.
