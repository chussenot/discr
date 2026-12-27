# `p1_throw.ndjson` — provenance

187 rows, frames 799-985. Oracle-only, **not compared with Hatari**. Minted for
OpenSpec change `player-one-offense`, group 2 (bead `discr-1e1.2.1.2`). A
one-player CHALLENGE match from the seed, nothing poked: player 1 throws left,
right and up the discs that wall transfers gave it.

* **Seed**: `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
  Gitignored.

    printf 'j %s 00\n' '40 06' '80 00' '87 0a' '105 00' '159 06' '173 00' \
        '222 09' '230 00' '800 84' '804 04' '818 00' '840 88' '844 08' \
        '858 00' '880 81' '884 01' '898 00' > p1_throw.script
    ./oracle/disc-oracle --timing legacy --seed seeds/match_challenge.seed \
        --script p1_throw.script --frames 986 --trace full.ndjson
    awk 'NR>=800' full.ndjson > tests/fixtures/p1_throw.ndjson

The first 799 frames only move player 1 out of the way until the opponent has
missed often enough. In them player 1's `disc_cap` goes to 1 at frame 328, 2 at
361, back to 0 at 441, then 1 at 630, 2 at 668 and 3 at 700; the fixture starts
with `discs_out` 0 of `disc_cap` 3. Player 1 starts a CHALLENGE match with no
disc at all.

## What it shows

Each press is fire with a direction; fire is let go after four frames and the
direction is held until after the release.

| script frame | input | state | step | release | disc |
|---|---|---|---|---|---|
| 800 | fire + left | 15 | x 108 to 112 | 16 frames after entry | x 103, z 10, `vel_x` -1 |
| 840 | fire + right | 16 | x 108 to 104 | 16 frames after entry | x 107, z 10, `vel_x` +1 |
| 880 | fire + up | 16 (the last throw stepped left) | x 108 to 104 | 16 frames after entry | x 107, z 10, `vel_y` -5 |

The disc is served at `world_y` 81, `world_z` row + 1, owner `$ff`, kind +1,
damage 1. State 17 follows on the release frame and the step is taken back on
the way to idle.

## Use

`crates/disc-core/tests/p1_throw.rs` computes player 1 and the discs it owns
over all 187 rows and compares them on every one. Player 2, its discs and the
tiles are copied from the trace. `tracecheck` alone diverges at frame 840 on a
collapse that was already under way at frame 799, which the trace does not
record, so there is no `tracecheck` gate. The window ends before player 1's
state 18 at frame 986.

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
