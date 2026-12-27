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
| `match_timeup_p1` | score 5-0 | 248 | time-up in row 11, player 1 wins; sequences end at 91 and 243; clock stopped at 244 | `c76e2db53efab134db477b5afccb2b5d69d5c3c7a93d72d9a384ab124e7b108e` |
| `match_timeup_p2` | score 0-5 | 264 | player 2 wins; 75, 259; 260 | `1ca806c250be6b67ae29cba3872d8d3523eda11285480675b9f5cfbce030aa21` |
| `match_timeup_tie` | score 0-0 | 200 | time-up on a tie, play goes on; a body hit at 133 and the verdict at 134. Cut at 200 (the run exits at 400) to keep the file small | `d140cb0c72d19343e55f8ec611701e8602257bb7eceaf756fe957d7a33bd3705` |
| `match_timeup_training` | score 0-5, mode 1 | 96 | player 1 wins although behind; the loop is left on the first sequence (91, 92) | `5e22d43894322864b2314ad7ae9fc00fc33943f0d87650dbd9539b5b2c430e26` |
| `match_keys` | none further | 126 | `P` at frames 20 and 80 (`k <f> 19`), escape at 120 (`k 120 01 1`): the clock stops in row 22 and counts again after row 81; escape stops it in 122 | `0f803908bd5566099a681e7814b283a393aef6c1ad0d09c7360fa0d1e68a0551` |

`tracecheck` replays each file to its last row (all 39 compared fields, nothing
resynced; escape and pause are fed as inputs). The mode byte of the training run
is patched into a challenge snapshot, so the opponent is in play there, which a
real training match does not have.

**Oracle only**, not compared with Hatari.

## Regenerated (bd discr-1e1.2.3.7)

The script no longer wrote the committed bytes because the oracle's trace had
grown since the recording: `grid` has 17 pairs and `banks` 33 (the 17th entry
of a tile bank, `fix(core)` d132b97), and the columns `barrier_6e17`,
`pos_6e36`, `life_6e38` and, in some, `pass_joy2` were added. Every value the
older file held is unchanged, row for row.
