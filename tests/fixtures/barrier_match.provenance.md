# barrier_match.ndjson -- provenance

bonus-system task 6.1. 200 frames (0-199) of an idle match in which the game
rolls a barrier and the barrier turns a disc back.

    ./oracle/disc-oracle --timing legacy --seed barrier.seed --frames 200 --permissive \
        --trace tests/fixtures/barrier_match.ndjson

sha256 `9017b834dbeac3f0d6395260fc36f7ad6e45bb61fd48c888cbe53b9056465fc6`.

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`, with
  **one byte patched**: `$6c5d` (the random byte) set to 31. The patched seed
  has sha256
  `d0a711678c12c47b807a2340734f93ab868603c0cef30d2145ba3e223073448d`
  (the copy's `.seed.json` carries it). Unpatched, the same match also rolls a
  barrier, on frame 394.
* **Input**: none.
* **Oracle only**, not compared with Hatari. The oracle has the barrier columns
  (`barrier_6e17`, `pos_6e36`, `life_6e38`).

| frame | what |
|---|---|
| 117 | the roll gives the barrier, x 16, life 250 |
| 180 | a disc crossing depth 40 is turned back; life 0 |
| 186-188 | the barrier leaves (`$6e17` 255, 1, 0) |

`barrier_match.ai.json` is the opponent's plan at row 0, a copy of
`match_idle.ai.json`: the patch does not touch it.

Gated with `--computed-opponent`: all 199 ticks. Without `Bonus::deflect` it
stops at frame 180 on `discs[0].world_z`. A replay with player 2 fed places no
barrier and cannot follow it.

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
