# window_holds37_st, window_p1_wins_st -- provenance

bd discr-1e1.1.2.13. The `holds37` and `patch_p1_wins` programmes of
`scripts/sound_log.py` under `--timing st`: from the seed, not cut to the legacy
windows (whose row numbers mean nothing under this schedule).

    python3 -c 'import sys; sys.path.insert(0, "scripts"); import oracle_timing
    oracle_timing.LEGACY = oracle_timing.flags("st"); import sound_log
    sound_log.main()' --seed seeds/match_challenge.seed \
        --runs holds37,patch_p1_wins --full --traces DIR --out DIR/log

`window_holds37_st` is the first 450 rows of `holds37.ndjson` (all 2999 ticks of
the run replayed when recorded); `window_p1_wins_st` the whole of
`patch_p1_wins.ndjson`. `state_sha256` and the discs' screen position are
dropped. The `.ai.json` files are `match_idle.ai.json` (the same seed).

* **Seed**: `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
  `window_p1_wins_st` is **PATCHED RAM** (`$6cad` = `$ff`: player 1 has won).
* **Oracle** at commit `10d0834`; not compared with Hatari.

| file | rows | sha256 |
|---|---|---|
| `window_holds37_st.ndjson` | 450 | `7578c0fa2f64606615ccfad595658152dc54d655fed97b9d11b6346cb6fbf01e` |
| `window_p1_wins_st.ndjson` | 600 | `e7887b971d39f62f313bebde4d447beee757414a39fa821ec92d28b5ba4a92f0` |

## A rule the legacy recordings did not show

Row 385 of `window_p1_wins_st`: player 1, the winner, has finished the victory
sequence, then stumbled off the floor and is struck there. Its energy is spent
and `$6cac` is set, but the fall handler does not run for a finished player
(`$10eb2`), so `$6d2d` is **not** written. disc-core inferred that the handler
had run from the state staying 31, and gave player 2 the won flag
(`crates/disc-core/src/lib.rs`, fixed).
