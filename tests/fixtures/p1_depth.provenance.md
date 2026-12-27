# `p1_depth*.ndjson` — provenance

Oracle-only, **not compared with Hatari**. Minted for OpenSpec change
`player-one-offense`, group 1 (bead `discr-1e1.2.1.1`). One-player match from
the seed, nothing poked.

* **Seed**: `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
  Gitignored; see `seeds/MANIFEST.md`.

## `p1_depth.ndjson` — 212 frames (0-211)

    printf 'j %s 00\n' '5 01' '10 00' '16 02' '30 00' '36 09' '42 00' '48 06' \
        '56 00' '62 05' '68 00' '74 0a' '80 00' '86 04' '112 00' '118 08' \
        '152 00' '166 01' '170 02' '176 00' '184 81' '190 00' '196 01' \
        '199 81' '204 00' > p1_depth.script
    ./oracle/disc-oracle --timing legacy --seed seeds/match_challenge.seed \
        --script p1_depth.script --frames 212 \
        --trace tests/fixtures/p1_depth.ndjson

| frames | input | what player 1 does |
|---|---|---|
| 7-12 | up | state 5: row 18 to 22, one row a frame; release goes to idle |
| 18-32 | down | state 6: row 22 to 9 |
| 38-44 | up + right | row +1 and X +1 a frame |
| 50-58 | down + left | |
| 64-70 | up + left | |
| 76-82 | down + right | |
| 88-117 | left | the ordinary walk, X 115 to 49 |
| 120-157 | right | the ordinary walk, X 49 to 139 |
| 168-178 | up, then down | state 5, one idle frame, state 6 |
| 186-191 | fire + up from idle | nothing moves |
| 198-206 | up, fire added | state 5 carries on; the press shows in one row's `joy_6c58` only |

The player's cell (`$6cb0`) follows the position on every frame.

The turns and walk cycles were already transcribed by
`live-opponent-animation` group 1.

## `p1_depth_up.ndjson` (16 rows), `p1_depth_down.ndjson` (25 rows)

    printf 'j 5 01 00\n' > up.script      # --frames 48, first 16 rows kept
    printf 'j 5 02 00\n' > down.script    # --frames 48, first 25 rows kept

The last row of each is the limit: row 25 and state 24 (frame 15), row 2 and
state 25 (frame 24). Seen past the cut, not committed: with the direction
released both states run 31 frames without moving and return to idle.

## Use

`crates/disc-core/tests/anim_measure.rs`:
`player_one_moves_in_depth_as_the_original_does` and
`player_one_stops_at_the_depth_limits` compare player 1's state, facing, X,
row, cell, cursor, X delta and hit box on every frame. Player 2, the discs and
the tiles are copied from the trace, so `tracecheck` alone stops at frame 26 of
`p1_depth.ndjson` on player 2. A disc late in that file carries steering hook
`$a88a`, which the crate lacks; the test drops it.

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
