# match_timeup_{p1,p2,tie,training}.ndjson, match_keys.ndjson -- provenance

round-rules 4 (bd discr-1e1.2.3.4). Command: see `match_setup.provenance.md`
(`end_traces` in the same script writes these files). Seed:
`seeds/match_challenge.seed` (gitignored), sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.

**Not the original as shipped.** As in `match_score`, the two writes that flag a
tile as a bonus (`$9b2c`, `$9b36`) are NOPs and `$6c5d` is 60: with player 2's
byte fed, a replay cannot roll bonuses. Each trace also patches the score words
and the mode byte as listed; the four time-up runs set the clock to 0:00 with 10
frames left, so time is up in row 11. Rows lose `sx`, `sy`, `latch_id`,
`latch_prio`, `opp_6c60`, `points_6d14` and `state_sha256`, which a fed replay
does not read.

| file | patch | rows | what it shows | sha256 |
| --- | --- | --- | --- | --- |
| `match_timeup_p1` | score 5-0 | 248 | time-up in row 11, player 1 wins; sequences end at 91 and 243; clock stopped at 244 | `9259cef912ca3658be62d2722d37abc0a3eb8361996f67d131535f060ad050cf` |
| `match_timeup_p2` | score 0-5 | 264 | player 2 wins; 75, 259; 260 | `62e7c2c849578587d958787a6587846fb57b479e648913239549593372237e4f` |
| `match_timeup_tie` | score 0-0 | 200 | time-up on a tie, play goes on; a body hit at 133 and the verdict at 134. Cut at 200 (the run exits at 400) to keep the file small | `ed7dabaa90bd5e791ed62b67b529814a791cfc0ab1d1353a6cd229ac89003970` |
| `match_timeup_training` | score 0-5, mode 1 | 96 | player 1 wins although behind; the loop is left on the first sequence (91, 92) | `4e352b013e856de60046983ee3b63780e4141ebc008aef63ca90f66e2ac64c26` |
| `match_keys` | none further | 126 | `P` at frames 20 and 80 (`k <f> 19`), escape at 120 (`k 120 01 1`): the clock stops in row 22 and counts again after row 81; escape stops it in 122 | `9d7a02518428502800fa70c2b3def1b7ef35537ae4f312393b812057e2353067` |

`tracecheck` replays each file to its last row (all 39 compared fields, nothing
resynced; escape and pause are fed as inputs). The mode byte of the training run
is patched into a challenge snapshot, so the opponent is in play there, which a
real training match does not have.

**Oracle only**, not compared with Hatari.
