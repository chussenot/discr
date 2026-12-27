# struck_back_p2.ndjson -- provenance

bd discr-1e1.1.1.8: player 2 struck upward on the back row goes off the back of
the floor (`$be90`-`$bea0`, state 31 with sequence `$49ce`).

**Oracle only**, not compared with Hatari, and from a **poked seed**: not
natural play.

* Base seed `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`; poked copy
  sha256 `2c53459b7c09a3b3f7d94296e7a46927e6de984b5a3638641816fb5fbe9a0324`.
* The pokes are `farhit.provenance.md`'s disc without the weak tile
  (`$6e3e`=0082, `$6e42`=004e, `$6e4f`=ff, `$6d8a`=0000, `$6d8c`=0003,
  `$6d0c`=0001, `$6d0a`=0001, `$6e3c`=7fff), the two-player dispatch
  (`$6da0`=00, `$6da1`=00, so player 2 stands still), and player 2 on the back
  row (`$6d26`=0032). The `.json` sidecar's `sha256` recomputed to match.

        oracle/disc-oracle --timing legacy --seed back.seed --frames 400 --permissive --trace back.ndjson

* The first 268 rows, without `state_sha256`, `rng_6c5d`, `latch_id`,
  `latch_prio` and the discs' `sx`/`sy`, which a fed replay does not read.
* sha256 `3e90df14386d82e9bcec8ed9359fe65a8af2195022fce2d541c14d9e25871c22`.

| row | event |
| --- | --- |
| 31 | the disc strikes player 2 at y 50: y 49, state 31, sequence `$49ce`, energy 15 to 12 |
| 33 | player 1 wins (state 26) |
| 56, 265 | `finished` 1 and 2 |
| 266 | the clock stops |

Replayed by `disc-tools` (`the_fall_fixtures_reproduce_to_the_last_row`).

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
