# fall_p1.ndjson, fall_p2.ndjson -- provenance

bd discr-1e1.2.2.3 (falling-and-floor-loss 3). The floor vanishing under each
player, the fall, and the match ending on it, idle, to the last row before the
first floppy access.

**Oracle-only**, not compared with Hatari, and from **poked seeds**: not
natural play. `farhit.provenance.md` describes the method (a disc placed one
step short of a wall, the tile under it at 1 hit point, `$6e3c=7fff` so no
bonus is rolled). Two more pokes, `$6da0=0` and `$6da1=0`, select the
two-player dispatch (`$10ed4`), so player 2 reads the idle second joystick and
the AI `$d2cc` does not run. Without them player 2 walks off the tile before it
collapses, and the player-1 run installs a disc hook (`$a88a`) that `tracecheck`
cannot read.

Base seed `seeds/match_challenge.seed` (gitignored), sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.

```python
import hashlib, json
src = "seeds/match_challenge.seed"
def mk(dst, pokes):
    ram = bytearray(open(src, "rb").read())
    for a, v in pokes:
        b = bytes.fromhex(v); ram[a:a + len(b)] = b
    open(dst, "wb").write(ram)
    meta = json.load(open(src + ".json"))
    meta["sha256"] = hashlib.sha256(ram).hexdigest(); meta["ram"] = dst
    json.dump(meta, open(dst + ".json", "w"))
BOTH = [(0x6da0, "00"), (0x6da1, "00"), (0x6e3c, "7fff")]
# player 1 stands on cell 15 (near tile 7): player 2's disc, coming back
mk("fall_p1.seed", BOTH + [(0x6e3e, "0060"), (0x6e42, "0002"), (0x6e44, "0000"),
    (0x6e48, "fffd"), (0x6e4f, "00"), (0x6d8a, "0001"), (0x6d8c, "0004"),
    (0x6d0c, "0000"), (0x6d0a, "0000"), (0x7650, "0001")])
# player 2 comes to rest on cell 14 (far tile 6): player 1's disc, going out
mk("fall_p2.seed", BOTH + [(0x6e3e, "0032"), (0x6e42, "004e"), (0x6e4f, "ff"),
    (0x6d8a, "0000"), (0x6d8c, "0003"), (0x6d0c, "0001"), (0x6d0a, "0001"),
    (0x75c8, "0001")])
```

Poked sha256: `fall_p1.seed`
`ad70761057b0ed6364a7896c37182369aa56bcb983a3f9f5ad678d0ed54f6bc4`,
`fall_p2.seed`
`fefbd4198cc512cd6e29dd2ae37e5e4fbe9efee3198da8eb1cfec1f57ca85ea5`.

    oracle/disc-oracle --timing legacy --seed fall_p1.seed --frames 700 --trace fall_p1.raw
    oracle/disc-oracle --timing legacy --seed fall_p2.seed --frames 700 --trace fall_p2.raw

Both stop on `write.w $ff8606` (the floppy). The traces are then slimmed, to
keep the files small, by dropping columns `tracecheck` does not read
(`state_sha256`, `rng_6c5d`, `latch_id`, `latch_prio`, `mint_6e3a`,
`gate_6e3c`, `code_6d9e`, `code_6d9c`, and each disc's `sx`, `sy`); no row is
dropped:

```python
import json, sys
DROP = ("state_sha256", "rng_6c5d", "latch_id", "latch_prio",
        "mint_6e3a", "gate_6e3c", "code_6d9e", "code_6d9c",
        # columns the oracle has written only since these were recorded
        "pass_joy2", "barrier_6e17", "pos_6e36", "life_6e38")
for l in open(sys.argv[1]):
    d = json.loads(l)
    for k in DROP: d.pop(k, None)
    for x in d["disc"]: x.pop("sx", None); x.pop("sy", None)
    print(json.dumps(d, separators=(",", ":")))
```

| file | rows | sha256 |
|---|---|---|
| `fall_p1.ndjson` | 322 | `8032f535cd52da0f99c44ad593654f093d192f94c16c7a67b5fcff90a7419849` |
| `fall_p2.ndjson` | 311 | `31849a1359d16b6df17822633376387ce77511da2eed0eab271c3db522e614f7` |

Today's oracle also writes `pass_joy2` (since `359a60e`) and `barrier_6e17`,
`pos_6e36`, `life_6e38` (since `26fe20c`). With those four dropped, as above,
the recipe writes both committed files byte for byte (checked, bd
discr-1e1.1.2.16); every other column was already equal.

## What they show

Rows of the trace.

| event | `fall_p1` | `fall_p2` |
|---|---|---|
| walk copy cleared | 53 (cell 15, near) | 54 (cell 14, far) |
| state 31, same row | 53 | 54 |
| faller's lost flag, other's won flag | 54 | 55 |
| winner enters state 26 | 67 | 56 |
| `finished` 1 (the fall's sequence ended) | 78 | 79 |
| `finished` 2 (the victory sequence ended) | 299 | 288 |
| `in_match` cleared | 319 | 308 |

## Gate

`--skip-waived --min-agree`: 321 and 310, every row. It is enforced by
`cargo test` (`disc-tools`, `the_fall_fixtures_reproduce_to_the_last_row`).
Without `--skip-waived` both also match every row (`FALL_P1_FULL_MIN_AGREE`,
`FALL_P2_FULL_MIN_AGREE`); they stopped at 25 ticks, at player 2's smash,
until player 2's animation was computed (live-opponent-animation group 3).

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
