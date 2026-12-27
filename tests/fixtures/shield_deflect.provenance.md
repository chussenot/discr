# `shield_deflect.ndjson` — provenance

2218 rows in 55 independent runs. Oracle-only, **not compared with Hatari**,
and from **poked seeds**: not natural play. Minted for OpenSpec change
`player-one-offense`, group 6 (bead `discr-1e1.2.1.6`). Command, seed, common
pokes and columns: see `shield_stance.provenance.md`.

* **sha256** of this file:
  `0f8ac4fbec13c913dfe8e3e8c95e7d46448ce1ba3df493c296cd4ba2b8e6991e`.

## What it shows

| run | what |
|---|---|
| `p1_{up,left,right}_{high,low}` | player 1 turns back player 2's disc: `vel_x` +0 / -2 / +2, the disc and the four ledgers go to player 1, player 1 goes back 2 rows, no energy lost |
| `p1_*_own`, `p2_*_own` | a player's own disc turns too; no ledger moves |
| `p2_{up,left,right}_{high,low}` | the same for player 2, who goes back 2 rows the other way |
| `p1_fast`, `p1_slanted_*` | the return leg's kind 3; the push adds to a disc's own `vel_x` |
| `p1_edge_*`, `p2_edge_*` | the box is `[X + low - 8, X + high + 4]`: one unit inside and outside each end |
| `p1_body_right`, `p2_edge_left_85`, `p2_edge_right_91` | a disc outside the box that the body box covers strikes as usual |
| `p1_row_2`, `p1_row_3`, `p2_row_68`, `p2_row_69` | the push stops at row 2 (player 1) and `$45` (player 2) |
| `p1_training` | `$6ca0`=1: the disc turns and stays player 2's. A bonus appears on the first frame |
| `p1_stale_*`, `p2_stale_empty_box` | a disc crossing on the first pass in a stance is tested against the previous stance's box, or against zeroes |

## Use

`crates/disc-core/tests/shield.rs`, as for the stances. It ignores hp bit 7
(the bonus marker) when it compares the floors.
