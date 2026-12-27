# `shield_stance.ndjson` — provenance

1698 rows in 28 independent runs. Oracle-only, **not compared with Hatari**,
and from **poked seeds**: not natural play. Minted for OpenSpec change
`player-one-offense`, group 5 (bead `discr-1e1.2.1.5`).

    make -C oracle
    python3 scripts/shield_probes.py --seed seeds/match_challenge.seed

The command rewrites this file and `shield_deflect.ndjson` byte for byte.

* **Seed**: `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
  Gitignored.
* **sha256** of this file:
  `9398986423e8bcbd9fb470eb8f1d71abda2dad3a411f047b887dd2b38df764f2`.
* **Pokes in every run** (`BASE` in the script): two players (`$6da0`=0, so
  player 2 reads the second port and the AI does not run), no bonus roll
  (`$6e3c`=`7fff`), every disc slot cleared, player 2 idle. Each run adds its
  own: positions, discs, disc counts.
* **Columns**: `run`, then those of `scripts/thin_p2_trace.py`, with `k` (the
  second port's byte in each pass) for `a`, and `s` (the score).

## What it shows

| run | what |
|---|---|
| `turns` | both players: up, left and right stances, every release, and turns (player 1: 9->8, 8->10, 10->8, 8->9; player 2: 8->9->8->10->8) |
| `edge_*`, `hole` | player 1 takes or turns to a side stance only with `X` > 28 (left) or < 132 (right) and floor 13 units to that side; else state 8 |
| `p2_edge_*` | player 2 takes a side stance at `X` 8 and 152: no probe |
| `from_*` | fire+down from a walk and from states 5 and 6 |
| `fire_alone` | `$80` alone raises nothing and drops a held shield |
| `p1_*_high/low`, `p2_*_high/low` | a disc that passes outside the box: the swing starts with the disc within 10 in depth, high from disc height 80 |
| `p1_two_discs` | the disc nearest the player picks the swing; a second swing follows |
| `p1_receding`, `p1_passed` | a disc going away, or already past, raises no swing |

Turns and releases of player 2's shields had been read from code only until
this recording. The AI's own shields are in `match_p2*.ndjson`.

## Use

`crates/disc-core/tests/shield.rs` starts each run from its first row and
computes both players, the discs, both tile banks and the score, comparing on
every row. The same file also replays player 1's shields in `match_p2*.ndjson`
(natural play, random joystick: 594 frames).
