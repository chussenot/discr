# Provenance: `effect_frames.ndjson`, `overlap_frames.ndjson`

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

The frame records also hold the status display's values (`status`), the order
`$9d9c` called the sorted routines in (`order`, probe at `$9e74`), the routine
and counter of a player not standing (`bodies`), the banks of the iteration
before where they differ (`banks_prev`) and the hash of all 64000 pixels.
The `target_*` frames are training's first stage (`$6ca0` = 1): the gate
`$9d8a` puts the target mark (bonus code 10) out by itself.

The `rightwall_*` frames (polish1) have discs hitting the right wall at depths
1, 3 and 5, where the wall projects past screen x 300: two of the three marks
stand at x 307 and 303. `$12b2a` draws them (it has no right bound, unlike
`$12a0c`), and their pictures run on into the next lines.

`overlap_frames.ndjson` is the `OVERLAPS` table of the script (41 frames):
discs across each player and the barrier from both sides of their depth, a
disc on its wall mark, a player and discs on the bonus icon, the near wall's
flash over them.

## The order of one main-loop iteration

Read from the program (`disc-oracle --disasm 0x969a 40`), straight-line code:

| call | draws |
|---|---|
| `$9e7a` | erases the last frame's pictures |
| `$ab98` | (hit effects, erasing) |
| `$a4a0`, `$9c44` | (barrier, bonus erase) |
| `$a1d4`, `$a0f2`, `$a4bc` | floors dissolving and the far tiles' flashes |
| `$96be`..`$96cc`, `$10f16`, `$c76c` | the simulation passes and the controllers |
| `$ab42` | wall marks with a layer |
| `$9c36` | bonus icon |
| `$9d9c` | discs, players, barrier, farthest first |
| `$ab64` | wall marks of layer 0 |
| `$a484` | near wall's flash |
| `$9970`..`$9a36` | status display |

Within `$9d9c` the measured order is each record's `order`.

## Limits

* `palette_sha256` of every frame record: the colours of the 200 lines under
  the picture, over big-endian words masked to `$0777`, from the program's own
  palette writes as the oracle records them (`disc-oracle --palette-out`,
  `scripts/oracle_palette.py`): those of the video frame after the one the
  picture was finished in. The two lower bands come from the Timer B handlers
  run on the side (`oracle/README.md`); oracle only.
* One backdrop (`DECOR03`), one opponent.
