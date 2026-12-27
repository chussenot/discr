# tile_frames.ndjson, tile_restore.ndjson -- provenance

faithful-arena-rendering group 4 (discr-1e1.3.2.4): what the original draws for
its floors and far wall. **No pixel is in either file.**

**Oracle-only**, not compared with Hatari (the oracle's screen memory was, in
`frames.provenance.md`), and from **poked, patched seeds**: not natural play.

    make -C oracle
    python3 scripts/capture_tile_frames.py            # writes both
    python3 scripts/capture_tile_frames.py --check    # or only compares

Seed: `seeds/match_challenge.seed`, sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
The pictures go to `tmp/frames/` (original art, never commit them). The pokes
of each programme are `PROGRAMMES` in the script.

## tile_frames.ndjson

Changes to the seed, all programmes:

| address | value | why |
|---|---|---|
| `$9d9c` | `4e75` (RTS) | no player or disc is drawn over the tiles |
| `$a484` | `4e75` | nor the effect of a hit on the near wall |
| `$6da0`, `$6da1` | 0 | no computer opponent |
| `$6e3c` | `7fff` | no bonus roll |

The tile routines are untouched. After the pokes, `$121d0` is run once
(`--call`, with `$12358` = RTS) and the far wall it draws is copied into the
restore buffer and both screens: a seed still shows the tiles it was saved with.

The probes are `--probe 0x9700` over `$6a00..$7800` and the two screens.

| programme | what happens (frame = oracle frame, one main-loop iteration each) |
|---|---|
| `hit` | far tile 8 at 4 hit points is hit at frame 1 and survives: frames 2-5 flash |
| `hit7` | the same tile, indestructible: it flashes too |
| `break` | tile 8 destroyed at frame 1: the wall breaks over frames 2-41, the floor tile dissolves over 2-49 |
| `two` | far tile 8 and near tile 7 destroyed at once, a second and third far disc |

Fields: `frame`; `state` = RAM `$6a00..$7800` at `$9700`; `banks_before` = the
poked `$7596..$769e`; `banks_prev` = the banks of the iteration before;
`status` = the status display's values (the clock as `$998c` read it);
`index_sha256` = all 64000 colour indices.

## tile_restore.ndjson

`$121d0` run by `--call` on an empty buffer with seven pairs of banks, which
between them hold both tile types at 1 to 7 hit points, destroyed wall tiles
and floor gaps. `index_sha256` is over the whole buffer it wrote.

## What it shows

* Wall pictures by hit points, both types: 1 circle, 2 equals, 3 triangle,
  4 square, 5 pentagon, 6 hexagon, 7 lemniscate.
* A surviving hit draws a plain flash picture for 4 iterations, then the new
  shape. A destroyed wall tile runs 5 pictures of 8 iterations, then shows the
  backdrop. Both start on the iteration after the hit.
* The floor tile stays at first and dissolves through 48 masks, one an
  iteration, from the same iteration on.

## Colours (`palette_sha256`)

The SHA-256 of the colours of each line under the picture (big-endian words,
masked to `$0777`), from the program's own palette writes as the oracle records
them (`disc-oracle --palette-out`, `scripts/oracle_palette.py`,
`oracle/README.md`), taken in the run that records the frame, for the video frame after the one the
picture was finished in. Oracle only.
