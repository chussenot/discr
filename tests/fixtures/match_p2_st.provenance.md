# match_p2_st, match_p2_ko_st, match_p2_exits_st -- provenance

bd discr-1e1.1.2.13.

    python3 scripts/st_record.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out DIR match_p2 match_p2_ko match_p2_exits

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **Oracle** at commit `10d0834`, `--timing st` (`timing.provenance.md`).
  Not compared with Hatari.

| file | rows | sha256 |
|---|---|---|
| `match_p2_st.ndjson` | 1119 | `91e3e4647a202ee0078efb7e929894b612c22033503cb92110c42c76ee7df68c` |
| `match_p2_ko_st.ndjson` | 1394 | `9de766e34397211f24069ead74fcbdb0fc025958a03e4de17b4fa25e3d65e0d4` |
| `match_p2_exits_st.ndjson` | 1890 | `d60f7f84b491a5592ce215ffb06f07c8dfdd546b47f2b724e95211f318bba58a` |

The scripts of `match_p2*.provenance.md`, unchanged, thinned the same way, with
one more column: `e`, both players' `+$0b`..`+$0d`, on rows where a `+$0c` or
`+$0d` is set. Discs are still out when these matches end, and `$a55e` retires
them on those bytes.

Under the real schedule the random scripts play other matches, so the states and
throws seen differ from the legacy files'; the tests assert what these
recordings hold. Every row of all three replays
(`player::replay::player_two_matches_the_st_timing_recordings`, and player 1's
shields in `tests/shield.rs`).
