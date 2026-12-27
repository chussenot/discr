# window_holds37.ndjson

bd discr-1e1.1.1.13. Rows 1335-1559 of the `holds37` programme of
`scripts/sound_log.py` (player one holds directions; the computed opponent),
with `window_holds37.ai.json`. **Oracle only** -- not compared with Hatari.

* Seed `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* sha256 of the fixture:
  `2ec9108933d6b1a3da4d9158fcf2220974022e6dd863af054cd16ab3b7545faf`.

```sh
python3 scripts/sound_log.py --seed seeds/match_challenge.seed \
    --runs holds37 --full --traces DIR --out DIR/log
sed -n '1336,1560p' DIR/holds37.ndjson > tests/fixtures/window_holds37.ndjson
```

The window starts where the opponent has no latched manoeuvre, so the
`.ai.json` holds no plan. Gate: all 224 ticks, computed opponent.

What it shows, both in player two:

* Row 1375: a throw from a standstill probes the floor 13 units to the side
  with the row rule `$6d26 <= 58` (`$ade4 bgt` skips the `+4`). The other
  direction of the test stops the replay on this row.
* Row 1548 (two passes in one iteration): the walk does not store a cell.
  `$6d30` is written by the floor check alone (`$c788`), after the passes, so
  the opponent's second pass still reads the cell of the last iteration. A
  cell stored by the walk, with player one's row rule, made the opponent
  think it stood on a hole.
