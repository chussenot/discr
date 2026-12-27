# match_idle_st.ndjson -- provenance

bd discr-1e1.1.2.13. `match_idle.ndjson`'s recording under the oracle's ST
timing: one whole match with no input, from the seed to the last frame before
the first floppy access.

    ./oracle/disc-oracle --timing st --seed seeds/match_challenge.seed \
        --frames 929 --trace full.ndjson
    python3 scripts/thin_st_trace.py full.ndjson tests/fixtures/match_idle_st.ndjson

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **Oracle** at commit `10d0834`. Its ST timing agrees with Hatari on every
  iteration of this match (`cycles_hatari.provenance.md`); these rows
  themselves are the oracle's.
* 633 rows. Player 2 scores at rows 133, 230, 268 and 365, player 1's energy
  is gone at 365, `finished` 1 at 437, 2 at 610, the clock stops at 611 and the
  loop is left at 630. The legacy recording's match is another one from about
  row 40 (six goals, 929 rows): the generator's draws follow the schedule.
* `state_sha256` and the discs' `sx`/`sy` are dropped; every row is kept.

`match_idle_st.ai.json` is `match_idle.ai.json`: the same seed, so the same
plan at row 0.

Gates (`mise.toml`): all 632 ticks with `--computed-opponent`, with the
generator computed and with `--resync rng`; 39 with own pacing, where the ST's
loop first takes two frames (`reports/main-loop-pacing.md` §7).
