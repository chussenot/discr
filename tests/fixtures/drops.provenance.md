# `drop_*.ndjson` — provenance

Recorded on the oracle; **confirmed on Hatari** (bd discr-1e1.2.2.11): all 23
recordings agree pass by pass with nothing fed, the ST bugs included
(`drops_hatari.provenance.md`). OpenSpec change
`falling-and-floor-loss`, group 5 (bead `discr-1e1.2.2.5`): movement in depth,
what stops it (states 24, 25, 13, 14) and the diagonal jumps (29, 30).

    python3 -I scripts/depth_probes.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --work DIR --out tests/fixtures

* **Seed**: `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **Pokes**, in a local copy per run (the script prints its sha256): computer
  opponent off (`$6da0`/`$6da1`), the disc in play retired, player 2 standing,
  both players' X, row and cell set, and floor words zeroed. Holes made this way
  are not natural play.
* Columns `tracecheck` does not read are dropped.

Player 1's row runs 2..25 (up = +1, far row above 14). Player 2's runs 50..69
(up = +1, far row at 58 and below). Where a run moves both, each has its own
floor.

| fixture | rows | what it shows |
|---|---|---|
| `drop_limit_released` | 70 | row 25 (p1) and 50 (p2): states 24 and 25, released, idle |
| `drop_limit_safe` | 140 | rows 2 (p1) and 69 (p2) held: 25 / 24 end in idle and repeat, never a fall |
| `drop_back_p1` | 90 | row 25 held: falls, to row 26 |
| `drop_front_p2` | 90 | row 50 held: falls, to row 49 |
| `drop_hole_released` | 70 | hole straight ahead: the row step undone, state 24 (p1), 25 (p2) |
| `drop_hole_back_released` | 70 | the same the other way |
| `drop_hole_up_p1`, `_down_p1`, `_down_p2`, `_up_p2` | 90 | the stick held: the fall out of 24 / 25, one row over the edge |
| `drop_jump_up_right`, `_up_left` | 60 | p1 state 29 one way, p2 state 30; released at once, both land |
| `drop_jump_down_right`, `_down_left` | 60 | p1 state 30, p2 state 29 (in `_down_left` p1 lands off the floor and falls) |
| `drop_bug_up_left_p2` | 100 | **ST bug**: p2 jumps although its landing cell is missing, because `$b78e` reads player 1's hp record 2; it falls on landing |
| `drop_bug_up_left_blocked` | 40 | the same with that record zero and the landing cell sound: no jump |
| `drop_bug_down_right_p2`, `drop_bug_down_left_p2` | 100 | **ST bug**: p2 moving down reads its hp record, not the walk copy it lands on |
| `drop_block_side`, `_side_left` | 60 | diagonal, nothing to land on: the X step undone, 14 / 13 |
| `drop_block_row` | 60 | the same where only the row changed: 24 / 25 |
| `drop_column_four` | 60 | p1 up-right from cell 12 stumbles sideways with the row kept, and falls at once; p2 down-right from there gets state 25 |
| `drop_side_limit` | 70 | X past 8 / 152 while moving in depth: 13 / 14 |

Every fixture replays in `disc-core` to its last row (`mise run core-check`).
