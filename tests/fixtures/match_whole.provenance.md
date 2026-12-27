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
* 449 rows from set-up's frame to three past the clock stopping (frame 445 of
  the match): the entrance, a bonus roll, player 2 scores twice, player 1 loses.
  `match_whole.progression.json` is `$6c5d` and `$6ab4` at `$11782` (20 frames
  after the exit).
* `state_sha256` and the discs' `sx`/`sy`, which no replay reads, are removed.
  Every row is needed, so it is not thinned (870 KB).

Replayed from `GameState::new_match` by `disc-tools`
(`computed::training_stages::a_whole_match_set_up_here_leaves_the_originals_generator`).
