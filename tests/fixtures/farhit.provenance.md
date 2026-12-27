# farhit.ndjson -- provenance

bd discr-1e1.2.2.2 (falling-and-floor-loss 2). 130 frames, idle. The first
recording of a far-wall destroy and its collapse.

**Oracle-only**, not compared with Hatari, and from a **poked seed**: not
natural play.

* Base seed `seeds/match_challenge.seed`, sha256
  `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
* Poked copy, sha256
  `02f566146afb06378c75106a638b61c112d5a8bed6a17322fafa9d7d24119f6a`
  (the `.json` sidecar's `sha256` recomputed to match):

| address | value | why |
|---|---|---|
| `$6e3e` | `0082` | disc 0 `world_x` 130: the disc's cell is 8 |
| `$6e42` | `004e` | disc 0 `world_z` 78, one step short of the far wall |
| `$6e4f` | `ff` | disc 0 is player 1's, so `$a5d6` damages |
| `$6d8a` `$6d8c` `$6d0c` `$6d0a` | 0, 3, 1, 1 | the ledger as `$a5ea`'s transfer would leave it |
| `$75d8` | `0001` | far tile 8 at 1 hit point |
| `$6e3c` | `7fff` | no bonus roll in the window (disc-core has no bit 7) |

```python
import hashlib, json
src = "seeds/match_challenge.seed"; dst = "far.seed"
ram = bytearray(open(src, "rb").read())
for a, v in [(0x6e3e, "0082"), (0x6e42, "004e"), (0x6e4f, "ff"), (0x6d8a, "0000"),
             (0x6d8c, "0003"), (0x6d0c, "0001"), (0x6d0a, "0001"),
             (0x75d8, "0001"), (0x6e3c, "7fff")]:
    b = bytes.fromhex(v); ram[a:a + len(b)] = b
open(dst, "wb").write(ram)
meta = json.load(open(src + ".json"))
meta["sha256"] = hashlib.sha256(ram).hexdigest(); meta["ram"] = dst
json.dump(meta, open(dst + ".json", "w"))
```

    oracle/disc-oracle --timing legacy --seed far.seed --frames 130 --trace tests/fixtures/farhit.ndjson

## What it shows

| frame | far cell 8 | far cell 16 (`$7616`) | near cells 8, 16 |
|---|---|---|---|
| 0 | (1,1) | (1,1) | unchanged throughout |
| 2 | (0,0) destroyed | (1,1) | |
| 51 | (0,0) | (0,1) collapsed | |

`--watch 0x775e 0x779e` over the same run: `$a142` claims `$775e` (`$ff`) and
`$a160` stores the target `$7616`. `--watch 0x7596 0x769e`: `$014994` clears
`$7616`. Nothing writes `$7696`, the near bank's tile 8 copy.

## Gate

`--min-agree 129`, the whole recording, with and without `--skip-waived`.
disc-core without a far pool diverged at frame 51 (`tiles[16].tile_type`: it
cleared the near copy). It then stopped at frame 115 (`players[0].world_y`, ST
16, disc-core 15, player 1 in state 18, which no collapse touches) until the
moves in depth were transcribed (commit b90a6af); the gate stayed at 114 until
bd discr-1e1.2.1.7.

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
