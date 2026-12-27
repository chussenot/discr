# double_damage.ndjson -- provenance

bd discr-1e1.2.4.4. `rally.ndjson` five rows longer: the opponent claims double
damage and kills player 1 with it.

    ./oracle/disc-oracle --timing legacy --seed seeds/match_challenge.seed --frames 245 \
        --autopilot 11 4 10 --trace tests/fixtures/double_damage.ndjson

sha256 `0f6e742861ca9cc279dada0ba9852476989989ff57869d7e00616b577a7fee81`. Its first 240 rows are
`rally.ndjson`'s bytes.

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **Unpatched. Oracle only**, not compared with Hatari.
* `double_damage.ai.json` is `rally.ai.json`: the plan at row 0, read from the
  seed.

## What it shows

| row | event |
| --- | --- |
| 158 | player 2's disc takes the mark: code 1, 5 uses, one point |
| 242 | that disc (damage 3) strikes player 1 at energy 5: 0 left, knocked out (6 taken); uses 4 |

With `--computed-opponent` (player 2 and `$6c5d` computed) all 244 ticks agree;
with the doubled damage removed, the replay stops at row 242 on
`players[0].energy`. Longer runs of the same command (to the oracle's stop
after the match, row 510) also agreed to their last row; not committed, for size.

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
