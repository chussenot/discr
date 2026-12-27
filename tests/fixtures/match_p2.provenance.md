# `match_p2.ndjson` — provenance

1389 frames (0-1388), oracle-only (not compared with Hatari). Minted for
OpenSpec change `live-opponent-animation`, group 2 (bead `discr-1e1.1.1.2`): a
long match in which player 1 moves at random and the original opponent AI
plays. `match_p2_ko.ndjson` and `match_p2_exits.ndjson` belong with it.

    ./oracle/disc-oracle --seed seeds/match_challenge.seed \
        --script tests/fixtures/match_p2.script --frames 3000 --trace full.ndjson
    scripts/thin_p2_trace.py full.ndjson tests/fixtures/match_p2.ndjson

The run stops by itself at frame 1388, on the oracle's first floppy access.

* **Seed**: `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* **sha256** of the thinned trace:
  `5bd52dbe48dd95ca318a70c930359de14b6f0062b5501d976b540db4cc6d3765`.
* **Script**: run 518 of a 2,000-run random search (player 1's joystick held
  for 2-45 frames at a time), picked for the number of player 2 states it
  reaches.
* **Thinned**: every frame is kept, but only the columns a replay of player 2
  reads (`scripts/thin_p2_trace.py` lists them). It is not a `tracecheck`
  trace.

## What it shows: player 2

States 0-7, 9-12, 15-20, 26, 27. In particular:

| frame | what happens |
|---|---|
| 41-64 | intercept (18), fire not held, idle again when the pose ends |
| 200-218 | a disc on the right: state 19, commits into state 16 |
| 455-474 | shield right (10), swings (7), struck during the swing (11) |
| 1033-1043 | shield left (9), swings |
| 1134 | player 1 is out: state 26, the victory pose |

Sequence bases seen (`player+$3a`, first cell): walks `$434a` `$449e`,
up/down `$4522` `$459a`, throws `$45c2` `$45ea` `$45f0`, smashes `$46f0`
`$472a`, turns `$4988` `$4992`, intercept `$4612`, state 19 `$463e` -> `$45c8`,
reach `$466a`, struck `$4764` `$4774`, shields `$4882` `$4896`, swings `$4916`
`$4960`, victory `$47e8`, idle `$468c`.

## Use

`crates/disc-core/src/player/replay.rs` computes player 2 from frame 0 with no
feed and compares its state, x, y, `$6d29`, grid cell, animation cursor, X
delta and hit box on every frame. Discs, tiles and player 1 are copied from the
recording before each tick. Disc counts and energy are not compared: player 1's
shield, which moves them, is not modelled.
