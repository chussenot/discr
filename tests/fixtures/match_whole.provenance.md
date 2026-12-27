# match_whole.ndjson -- provenance

game-modes-and-progression, bd discr-1e1.5.1.11. One whole challenge match, set-up
to exit, under random joystick input.

    python3 scripts/match_whole.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out tests/fixtures

sha256 `a590c52cfac0194b6d6a4c95c25e47a28f87e9c6889c734e72205faab5d6b3c0`.

* **Seed**: `seeds/match_challenge.seed` (gitignored), sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`, resumed
  at `$963e` (match set-up) with opponent 15; `--permissive`. Input:
  `random.Random(19)`, the shortest of seeds 1..24.
* **Oracle only**, not compared with Hatari.
* **The fade never ends** (bd discr-1e1.1.2.26): the seed is resumed with
  `$6c4a` still set, which the game never does, so the wipe and the cost of
  every third VBL are not the original's. The same holds of `match_report` and
  `match_walk`, and of `match_entrance`'s set-up. A legacy recording is never
  made again; the `*_st` ones are entered as the game enters a set-up.
* 449 rows from set-up's frame to three past the clock stopping (frame 445 of
  the match): the entrance, a bonus roll, player 2 scores twice, player 1 loses.
  `match_whole.progression.json` is `$6c5d` and `$6ab4` at `$11782` (20 frames
  after the exit).
* `state_sha256` and the discs' `sx`/`sy`, which no replay reads, are removed.
  Every row is needed, so it is not thinned (870 KB).

Replayed from `GameState::new_match` by `disc-tools`
(`computed::training_stages::a_whole_match_set_up_here_leaves_the_originals_generator`).

## match_report.ndjson

bd discr-1e1.4.2.11: a joystick report that lands while the player dispatcher
runs. The same command with `--input-seed 376 --rows 258 --name match_report`,
sha256 `256c04008fc121346b5e57ae65348460ed31a04c8d931e280d82f33db3b2c3df`.

* The row with `pass_read` is a two-pass frame: `pass_joy`, sampled at `$96c6`,
  holds the byte of the report that had just landed; `pass_read` the byte the
  dispatcher read (`oracle/README.md`). Replayed from `new_match` it follows the
  original to its last row; without the column it leaves it on that row
  (`computed::training_stages::a_report_landing_in_the_dispatcher_replays_from_the_byte_read`).
* Oracle only. Also replayed to the exit, not committed (2 to 3.6 MB each):
  input seeds 6, 11 and 21, which left the original at rows 1375, 431 and 777
  without `pass_read`. Input seed 22 still leaves it at row 684
  (`discs[2].active`): the retired disc's count of a long iteration, not the
  joystick.
