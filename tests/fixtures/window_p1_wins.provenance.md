# window_p1_wins.ndjson

bd discr-1e1.1.1.13. Rows 534-599 of the `patch_p1_wins` programme of
`scripts/sound_log.py`, with `window_p1_wins.ai.json`. **PATCHED RAM** -- not
ordinary play -- and **oracle only**.

* Seed `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`, with
  `$6cad` = `$ff` (player one's won flag) before the first frame.
* sha256 of the fixture:
  `a1fd651372fdb91f7f9aed75abab2e8e2483e83c0206422e9e51f22c59e95370`.

```sh
python3 scripts/sound_log.py --seed seeds/match_challenge.seed \
    --runs patch_p1_wins --full --traces DIR --out DIR/log
sed -n '535,600p' DIR/patch_p1_wins.ndjson > tests/fixtures/window_p1_wins.ndjson
```

The window starts where the opponent has no latched manoeuvre. Gate: all 65
ticks, computed opponent.

What it shows: on row 554 the opponent's disc meets player one, who is in the
victory sequence (state `$1a`). `$11130 beq $110ee` turns the disc round
(`neg.w ($a,a5)`, one more depth step, hook cleared) with no damage, no point
and no sound; `$c968 beq $c926` is the same for player two.
