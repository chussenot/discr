# sound_events.ndjson and sound_<run>.ndjson

openspec `original-audio` 4.1 (bd discr-1e1.6.1.4): short runs of the original,
each with every sample start in it, replayed by `tracecheck --sounds` and by
`the_recorded_runs_sound_where_the_original_does`. **Oracle only** -- nothing
here was compared with Hatari and nothing was listened to.

* Seed `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* sha256 of `sound_events.ndjson`: `7c0595b216c1f105703cad567f6744d9b4de67eca51389ed7618a90b210493fc`.

```sh
python3 scripts/sound_log.py --seed seeds/match_challenge.seed \
    --runs idle,rand6,hold_up,patch_p1_dies,patch_clock,patch_two_down,patch_two10,patch_two15 \
    --full --traces DIR --out DIR/log
```

then, for each run below but `idle`, `head -n ROWS DIR/<run>.ndjson >
tests/fixtures/sound_<run>.ndjson`, and `sound_events.ndjson` is the lines of
`DIR/log` of these runs with `frame < ROWS`. `idle` replays the committed
`match_idle.ndjson` (929 rows; the same run, from before the oracle added the
17th grid entry and four columns). The `.ai.json` files are copies of
`match_idle.ai.json`: the runs start from the same seed. Runs named
`patch_*` change RAM first and are **not ordinary play**
(`sound_starts.provenance.md`).

| run | rows | replayed | holds |
|---|---|---|---|
| `idle` | 929 | computed opponent | a whole match: throws, rebounds, tile hits and destructions, strikes, the barrier, the knock-out, the dropped victory |
| `rand6` | 80 | computed | player one knocked over the back edge (`$105c2`) |
| `hold_up` | 70 | computed | player one over the edge in depth (`$10b2c`), the opponent's victory dropped |
| `patch_p1_dies` | 30 | computed | player one knocked out |
| `patch_clock` | 30 | computed | the gong |
| `patch_two_down` | 70 | fed, two players | the opponent over the edge (`$c4de`), player one's victory |
| `patch_two10` | 100 | fed | the opponent's parry (`$c8d4`) |
| `patch_two15` | 200 | fed | the opponent knocked over the back edge (`$bebe`) |

Not here, and tested in `disc-core` instead: player one's parry
(`tests/shield.rs`), the floor gone (`tests/falling.rs`), the far wall's
destroyed tile and the marked and indestructible ones (`tests/sound.rs`).

## The longer runs

The 39 programmes of `scripts/sound_log.py` in full, unthinned, replayed the
same way (not committed: 150 MB of traces):

    tracecheck DIR/<run>.ndjson --computed-opponent --sounds DIR/log --sounds-run <run>

(`patch_two*` without `--computed-opponent`, each computed run with
`match_idle.ai.json` beside it as `<run>.ai.json`). Result: of 960 records,
904 lie in rows the replay reaches, and all 904 are reported on the same frame
with the same priority, with nothing extra. 888 also name the same sample; the
other 16 are `patch_small_memory`, where `$88` = 0 makes the original start
IMPACT for rebounds and strikes (the recreation plays the large-memory set).
The other 56 records lie after a divergence of the state itself, which
predates this work: `holds37` row 1375 (49), `patch_p1_wins` row 554 (3),
`patch_p2_floor` row 1 (3, the generator), `rand9` row 468 (1).
`hold_right` (row 442) and `leftright` (row 443) diverge after their last
record.

Four sites are still not reached by any run: `$bf5e`, `$c01a`, `$c42a`,
`$10bea`.
