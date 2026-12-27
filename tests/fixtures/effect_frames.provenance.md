# Provenance: `effect_frames.ndjson`

faithful-arena-rendering group 5 (discr-1e1.3.2.5): discs, their trails and
shadows, wall marks, the near wall's flash, the bonus icon and the barrier.

## Command

```sh
python3 scripts/capture_effect_frames.py \
    --seed seeds/match_challenge.seed --oracle oracle/disc-oracle
```

Seed `match_challenge.seed`, sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
`--check` compares instead of writing.

## What was recorded

Oracle only (`disc-oracle`); **not compared with Hatari**.

| kind | records | read at |
|---|---|---|
| `frame` | players `$6ca0`, tiles `$7596`-`$77de`, objects `$6e00`-`$7340`, the disc records of the last two passes (`$a4ea`), each mark's world point, and the hash of the finished frame | `$9700` |
| `strike` | a disc record and both tile banks before the pass, and what `$aae8` and `$a434` made of it | `$a4ea`, `$a6b2`, `$aae8`, `$a434` |
| `slots` | the `$722e` and `$770e` slots after each iteration | `$9700` |

The `ref_*` frames are the reference frames of `frames.ndjson`, unpoked. All
others are **not natural play**: discs are put next to walls, tiles removed, a
bonus icon or a barrier put up (the pokes are in the script), and the screen
buffers, restore buffer and floor mask are redrawn from the poked tile banks
with the original's `$121d0`. No instruction of the drawing code is patched.
Disc heights are 60 or more; below that the original indexes its line table
`$6aba` with a negative line.

## Limits

* The status bar is zeroed before hashing (`match-hud-and-screens` draws it).
* One backdrop (`DECOR03`), one opponent.
* A surviving tile's flash (`$769e`) is covered by `tile_frames.ndjson`; the
  frame test skips records that have one.
