#!/usr/bin/env python3
"""Record the walk's gap jumps (states 21, 22) and edge stumbles (13, 14).

Each run is a copy of the seed with the computer opponent off ($6da0/$6da1 = 0,
so the second joystick drives player 2), the disc in play retired, player 2
standing idle, both players placed, and floor cells removed by zeroing their
walk copies. See tests/fixtures/edges.provenance.md.

    python3 -I scripts/edge_probes.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --work DIR --out tests/fixtures
"""

import argparse
import hashlib
import json
import pathlib
import subprocess
import sys

# `python3 -I` drops the script's directory from the path.
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from oracle_timing import LEGACY  # noqa: E402  reports/main-loop-pacing.md section 7

L, R = 0x04, 0x08
# Columns dropped: those tracecheck did not read when the fixtures were
# recorded, and the barrier's three, which the oracle has written only since
# (26fe20c). With them dropped this writes the committed files byte for byte.
# st_record.py puts its own list here for the `_st` set, which keeps them.
DROP = (
    "state_sha256", "rng_6c5d", "latch_id", "latch_prio",
    "mint_6e3a", "gate_6e3c", "code_6d9e", "code_6d9c",
    "barrier_6e17", "pos_6e36", "life_6e38",
)
P = ({"x": 0x6CA2, "cell": 0x6CB0, "bank": 0x7616},
     {"x": 0x6D22, "cell": 0x6D30, "bank": 0x7596})


def cell_of(x):
    """Both players start in their row that adds 4: cells 13..16."""
    return 13 + x // 40


def run(p1x, p2x, holes, script, frames):
    """holes: (player, cell) pairs. script: (frame, joy of p1, joy of p2)."""
    return {"x": (p1x, p2x), "holes": holes, "script": script, "frames": frames}


def struck(base, *discs):
    """Run `base` again with a disc per player aimed at it. discs: (x, z, dk,
    owner byte), in slots 0 and 1, at height 81 and damage 1."""
    return {**RUNS[base], "discs": discs, "frames": 70}


def walk(joy, stop, start=5):
    """Both players hold `joy` from frame `start` and let go at frame `stop`."""
    return [(start, joy, joy), (stop, 0, 0)]


RUNS = {
    # One-tile gaps. Starting one step short of the boundary leaves the walk on
    # its first cell (the long jump); starting a cell away gives the short one.
    "gap_jump_left": run(81, 117, [(0, 14), (1, 14)], walk(L, 40), 75),
    "gap_jump_right": run(37, 78, [(0, 14), (1, 15)], walk(R, 40), 75),
    "gap_jump_left_b": run(117, 81, [(0, 14), (1, 14)], walk(L, 40), 75),
    "gap_jump_right_b": run(78, 37, [(0, 15), (1, 14)], walk(R, 40), 75),
    # The jump with the stick released at once: it goes all the way.
    "gap_jump_released": run(81, 78, [(0, 14), (1, 15)],
                             [(5, L, R), (6, 0, 0)], 60),
    # Two-tile gaps, released during the stumble.
    "gap_stumble_left": run(117, 117, [(0, 14), (0, 13), (1, 14), (1, 13)],
                            walk(L, 30), 75),
    "gap_stumble_right": run(37, 37, [(0, 14), (0, 15), (1, 14), (1, 15)],
                             walk(R, 12), 60),
    # A gap in the side column has nothing beyond it.
    "gap_side": run(45, 115, [(0, 13), (1, 16)], [(5, L, R), (20, 0, 0)], 60),
    # Two-tile gaps, the stick held: the fall.
    "gap_fall_left_p1": run(117, 63, [(0, 14), (0, 13)], [(5, L, 0)], 100),
    "gap_fall_left_p2": run(117, 117, [(1, 14), (1, 13)], [(5, 0, L)], 100),
    "gap_fall_right_p1": run(37, 63, [(0, 14), (0, 15)], [(5, R, 0)], 100),
    "gap_fall_right_p2": run(117, 37, [(1, 14), (1, 15)], [(5, 0, R)], 100),
    # The platform's side limits, floor intact: a stumble, never a fall.
    "gap_wall": run(20, 140, [],
                    [(5, L, R), (60, 0, 0), (80, R, L), (170, 0, 0),
                     (185, L, R), (200, 0, 0)], 240),
}


# A disc arriving while each player jumps or stumbles (discr-1e1.2.2.10).
RUNS |= {
    "hit_jump_left": struck("gap_jump_left", (40, 81, -3, 0), (30, 19, 1, 0xFF)),
    "hit_jump_right": struck("gap_jump_right", (30, 57, -3, 0), (80, 39, 1, 0xFF)),
    "hit_stumble_left": struck("gap_stumble_left", (70, 45, -3, 0),
                               (70, 19, 1, 0xFF)),
    "hit_stumble_right": struck("gap_stumble_right", (30, 57, -3, 0),
                                (30, 34, 1, 0xFF)),
}


def pokes(r):
    out = [(0x6DA0, "00"), (0x6DA1, "00"), (0x6E3C, "7fff"),
           # the disc in play: inactive, and back in player 2's hand
           (0x6E4E, "00"), (0x6D8A, "0000"),
           # player 2: standing idle instead of mid-smash
           (0x6D2E, "00"), (0x6D29, "00"), (0x6D2A, "00"),
           (0x6D5A, "0000468c"), (0x6D62, "0006")]
    for p, x in zip(P, r["x"]):
        out.append((p["x"], f"{x:04x}"))
        out.append((p["cell"], f"{cell_of(x):04x}"))
    for who, cell in r["holes"]:
        out.append((P[who]["bank"] + 8 * cell, "0000"))
    if "discs" in r:
        # keep the slots in play: drop the two pokes that retire the disc
        out = [p for p in out if p[0] not in (0x6E4E, 0x6D8A)]
        for i, (x, z, dk, own) in enumerate(r["discs"]):
            a = 0x6E3E + 0x42 * i
            out += [(a, f"{x:04x}0051{z:04x}00000000{dk & 0xffff:04x}"),
                    (a + 0x10, f"ff{own:02x}"), (a + 0x12, "00000000"),
                    (a + 0x16, "0001")]
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    for a in ("--seed", "--oracle", "--work", "--out"):
        ap.add_argument(a, required=True, type=pathlib.Path)
    ap.add_argument("names", nargs="*", help="runs to record (default: all)")
    args = ap.parse_args()
    args.work.mkdir(parents=True, exist_ok=True)
    meta = json.loads(pathlib.Path(f"{args.seed}.json").read_text())
    base = args.seed.read_bytes()
    for name in args.names or RUNS:
        r = RUNS[name]
        ram = bytearray(base)
        for addr, hexa in pokes(r):
            data = bytes.fromhex(hexa)
            ram[addr : addr + len(data)] = data
        seed = args.work / f"{name}.seed"
        seed.write_bytes(ram)
        sha = hashlib.sha256(ram).hexdigest()
        meta.update(sha256=sha, ram=str(seed))
        pathlib.Path(f"{seed}.json").write_text(json.dumps(meta))
        script = args.work / f"{name}.script"
        script.write_text("".join(f"j {f} {a:02x} {b:02x}\n" for f, a, b in r["script"]))
        raw = args.work / f"{name}.raw"
        # A fall ends the match, and the oracle stops at the floppy access.
        done = subprocess.run(
            [args.oracle, *LEGACY, "--seed", seed, "--script", script,
             "--frames", str(r["frames"]), "--trace", raw],
            capture_output=True, text=True, check=False,
        )
        if done.returncode and "ff8606" not in done.stderr:
            raise SystemExit(f"{name}: {done.stderr}")
        rows = []
        for line in raw.read_text().splitlines():
            d = json.loads(line)
            for k in DROP:
                d.pop(k, None)
            for disc in d["disc"]:
                disc.pop("sx", None)
                disc.pop("sy", None)
            rows.append(json.dumps(d, separators=(",", ":")) + "\n")
        out = args.out / f"{name}.ndjson"
        out.write_text("".join(rows))
        digest = hashlib.sha256(out.read_bytes()).hexdigest()
        print(f"{name}: rows {len(rows)} sha256 {digest} seed {sha}")
        prev = None
        for d in map(json.loads, rows):
            now = tuple((p["state"], p["anim"]) for p in d["player"])
            if prev is None or tuple(n[0] for n in now) != tuple(n[0] for n in prev):
                print("   f%-4d " % d["frame"] + "  ".join(
                    f"s{p['state']:<2} x{p['x']:<4} c{p['cell']:<3} a{p['anim']:x}"
                    for p in d["player"]), "fin", d["finished"])
            prev = now


if __name__ == "__main__":
    main()
