# gap_*.ndjson -- provenance

bd discr-1e1.2.2.4 (falling-and-floor-loss 4) and discr-1e1.2.2.6. The walk's
gap jumps (states 21, 22) and stumbles (13, 14), both players.

**Oracle-only**, not compared with Hatari, and from **poked seeds**: not
natural play. Base seed `seeds/match_challenge.seed` (gitignored), sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.

    make -C oracle
    python3 -I scripts/edge_probes.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --work /tmp/edges --out tests/fixtures

The script holds every poke and joystick script: `$6da0 = $6da1 = 0` (two
players, so the second joystick drives player 2), the disc in play retired,
player 2 idle, both players placed in their row, and floor removed by zeroing
walk copies (`$7616` for player 1, `$7596` for player 2). Columns `tracecheck`
does not read are dropped, as in `fall.provenance.md`. `pass_joy2` (`$6c59` per
pass) was added to the oracle for these: player 2's byte in a two-player trace.

| file | rows | sha256 | poked seed sha256 |
|---|---|---|---|
| `gap_jump_left.ndjson` | 75 | `724949da0c88d1c89d94f48f63983ac7ff7b7d45de75ec0a1c34e652b21e0556` | `4b7e0c77f9f919fb1d5977e86158de74a9bc8eb944d4677923bcd778c40ca5a4` |
| `gap_jump_right.ndjson` | 75 | `7ba5ee6bf54a81c46e945989c28b8f0fc5c2b56c4ec0fdf753e57d6d07306cb4` | `9d155dad313ed62f8757562381cd14fc878902e340404680207375c6cdcbfad7` |
| `gap_jump_left_b.ndjson` | 75 | `1d34f98629a7d73b271aec7dd1528a8730b460e5f7244d27c5457046b2d9f724` | `d209787ffb051ed3123a80623e3981a4410a0926965c8d12f3fe7b5db721ab32` |
| `gap_jump_right_b.ndjson` | 75 | `9df0b3973d7392cb55404e6541184de033ec2a4fc2d89818a4798c54c75cc5de` | `2652962a4bc2e4a64c151a331ae13f073fa449dec48f3fb78b8927a706f14e14` |
| `gap_jump_released.ndjson` | 60 | `564b449e847acbdf44b2b3afc6f0e269a523e7e7bd589fa8b7c62850b7b4413d` | `dc0bcb9ffc0d40ac80dcb6d62858db9ce37a2e456140d593927b75b8e526e1ee` |
| `gap_stumble_left.ndjson` | 75 | `95569c7cd59de9021c6d5489c6b4cea84ec2f915f15791366d6530c10ff0a0ef` | `e2747aa43e16cf1b2459882a569b3b885a1a5bb2fcad12b7f05aaa9b9c45e7f8` |
| `gap_stumble_right.ndjson` | 60 | `4049897d284356084bc03f2a197dc8ccf89088073a93ed8ab1369c1aa09844b1` | `ce230ad1c737e70fe59a60506e6598043fb01931018ee10e3a3a52b6113c9556` |
| `gap_side.ndjson` | 60 | `17236629ada9c1a88d7678cbc6ad304d4dfc5f9481aed498a7a69f68e5416dd4` | `a4960a5ac10c4ee8d98abb28ece5b5b58bee2e4389696820a7323ededa9f483e` |
| `gap_fall_left_p1.ndjson` | 100 | `3f59b460ae5bfeaa12fbc53360fdc149647a365f94a08bb26983b37f178216b7` | `b643138d8394dfc8b5df8073012d9967ed9234285348a7cc375a50f6761fad2d` |
| `gap_fall_left_p2.ndjson` | 100 | `dea086b6e0d930b9848af93b03d20c8f335bf9fbd0b4fdbbebe3fb74e4938957` | `d2083552b23bc0df12b9b6bbb431d59da729935927612c657b9db5790d296ed2` |
| `gap_fall_right_p1.ndjson` | 100 | `d93cb95e1386a44cfd429cb0d817b9b58e8f3064b76b3a5866bad2ed5a33805e` | `82e0d046668cfd24f6454c8c0cbb8031cdff0f27ba718178a0511c76b938b819` |
| `gap_fall_right_p2.ndjson` | 100 | `97bb0f9e41e7e36c8fd4bead2ecf3369e9fdda99e5b3f4b31b51899bb2512fbd` | `85654d16836f952c3fa4e414b4242cd79b862fb8e163bc8f137c2f912107d6f7` |
| `gap_wall.ndjson` | 240 | `4d823bd61cf83af9b2bd1fd30187523de3470d00c22de5592a0ded897cbdb7bd` | `9750f151eb326ea75046bb33b542274a6f821449bdf4938fc481fc00df09dc1b` |

`edge_probes.py` also drops `barrier_6e17`, `pos_6e36` and `life_6e38`, which
the oracle has written only since these files were recorded (`26fe20c`): with
them dropped the command above writes all 17 `gap_*` and `hit_*` files byte for
byte (checked, bd discr-1e1.1.2.16).

## What they show

| fixtures | shows |
|---|---|
| `gap_jump_{left,right}`, `_b` | a one-tile gap each way: 72 units from the walk's first cell, 54 from any other; the two files swap which player does which |
| `gap_jump_released` | the stick released during the turn: no walk, so no jump |
| `gap_stumble_{left,right}` | a two-tile gap, released: the step is taken back, stumble, idle |
| `gap_side` | a hole in column 1 or 4: stumble, nothing beyond to reach |
| `gap_fall_{left,right}_{p1,p2}` | the same with the stick held: 2 units over the edge, state 31 |
| `gap_wall` | X 8 and 152 with the floor intact: stumble, never a fall |

All are reproduced on every row with nothing waived (`mise run core-check`).

## `hit_*.ndjson` (discr-1e1.2.2.10)

    python3 -I scripts/edge_probes.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --work DIR --out tests/fixtures \
        hit_jump_left hit_jump_right hit_stumble_left hit_stumble_right

Recorded on the oracle; **confirmed on Hatari** (`drops_hatari.provenance.md`).
The `gap_*` runs of the same name with one disc per player poked
into slots 0 and 1. Both players are struck in the named state: 21 and 22 keep
it, 13 and 14 end in the knock-down (11, or 12 in `hit_stumble_left`).
