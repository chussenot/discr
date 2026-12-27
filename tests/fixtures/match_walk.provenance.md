# match_walk.ndjson -- provenance

player-one-offense, bd discr-1e1.2.1.14. The first 230 rows of a challenge match
against opponent 15, set-up on, under another random joystick script than
`match_whole.ndjson`'s.

    python3 scripts/match_whole.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out tests/fixtures \
        --input-seed 10 --rows 230 --name match_walk

sha256 `47b3536597aef3da46fa13e43fac82f1ab818941c3a811a1bb9f3e598d9b4396`.

* **Seed**: as `match_whole.provenance.md`. Input `random.Random(10)`.
* **Oracle only**, not compared with Hatari.
* What it shows: a tile destroyed at frame 188 (`$a390`) is cleared from player
  1's walk copy (`$14bb8`, cell `$7686`) by the iteration of frame 239, at
  `$96b6` and so before its passes. Player 1 is walking left 24 short of it: the
  probe of the same iteration (`$f60a`-`$f64e`) finds the hole and holds cell
  `$2a90` (`$f78e`) until the jump at row 207. Rows 201-206 show it.

Replayed from `GameState::new_match` by `disc-tools`
(`computed::training_stages::a_walk_probe_sees_the_floor_its_own_iteration_cleared`).
