# `p1_edges.ndjson` — provenance

169 frames (0-168), oracle-only. Minted for OpenSpec change
`live-opponent-animation`, group 1 (bead `discr-1e1.1.1.1`): player 1 walking
within 24 units of both edges of the floor.

    printf 'j 5 08 00\nj 19 00 00\nj 30 04 00\nj 80 00 00\nj 95 08 00\nj 118 00 00\nj 135 08 00\n' > p1_edges.script
    ./oracle/disc-oracle --timing legacy --seed seeds/match_challenge.seed \
        --script p1_edges.script --frames 169 \
        --trace tests/fixtures/p1_edges.ndjson

* **Seed**: `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
  Gitignored; see `seeds/MANIFEST.md`.
* **Not compared with Hatari.** It measures disc-core against the oracle.
* Stops at frame 168, before player 1 walks past X = 152 and enters state 14,
  which disc-core does not model.

## What it shows

| frames | walk | what happens to `player+$3a` |
|---|---|---|
| 10-20 | right, X 117 to 147 | held at `$293c` (cell 1) once X + 24 > 152 |
| 35-81 | left, X 147 to 9 | wraps at the last cell; held at `$2aa2` (cell 4) once X - 24 < 8 |
| 100-119 | right, X 9 to 66 | normal |
| 140-168 | right, X 66 to 150 | held at `$2954`, the **last** cell |

X keeps advancing by 3 throughout each hold. The turns into and out of a right
walk load `$2f74`, not the left walk's `$2f7e`.

The last hold reloads the count from past the terminator (0), so `$6ce2` wraps
on the next pass. The trace does not sample `$6ce2`; that part is a code read
(`$f996`-`$f9a6`), and the trace only shows the cursor staying put.

## Use

`crates/disc-core/tests/anim_measure.rs`,
`player_one_holds_its_walk_cell_beside_the_edge`, compares player 1's cursor,
hit box, X and state on every frame. Player 2, the discs and the tiles are
copied from the trace there, because the run reaches a bonus placement at
frame 37 that disc-core does not model, so `tracecheck` alone stops at 36.

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
