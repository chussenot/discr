# match_score.ndjson -- provenance

round-rules 3.1 (bd discr-1e1.2.3.3). Command: see `match_setup.provenance.md`
(`score_trace` in the same script writes this file).
sha256 `50571c693438b549ecf7cc27f6a439b1cd22fff1c57456f53f5306431727e0ab`. Seed: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.

**Not the original as shipped.** Three bytes of state differ from the seed:

* `$9b2c` and `$9b36`, the two `ori.w #$80` that flag a tile as a bonus, are
  NOPs. Bonuses are not modelled, and `match_idle.ndjson` claims one at frame
  157, past which a replay cannot go.
* `$6c5d`, the random byte, is 60.

233 rows, no input. Player 2 scores by a body hit (row 133) and by two
destroyed tiles (rows 177 and 221). Player 1 scores nothing here: its two
sites are covered by `match_hits.ndjson` and `match_tiles.ndjson`.
`tracecheck` replays all 232 ticks, with `--skip-waived` and with nothing
waived (`MATCH_SCORE_MIN_AGREE`, `MATCH_SCORE_FULL_MIN_AGREE`). With nothing
waived it stopped after 25 ticks until player 2's animation was computed, and
after 104 until the walk entries wrote `$6d28`.

**Oracle only**, not compared with Hatari.
