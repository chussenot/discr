#!/usr/bin/env python3
"""Record movement in depth and what it runs into: the row limits (states 24,
25), holes ahead, and the diagonal jumps (29, 30).

Each run is a copy of the seed with the computer opponent off, the disc in play
retired, player 2 standing idle, both players placed (X, row, cell), and floor
cells removed by zeroing their words. See tests/fixtures/drops.provenance.md.

    python3 -I scripts/depth_probes.py --seed seeds/match_challenge.seed \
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

U, D, L, R = 0x01, 0x02, 0x04, 0x08
# Columns tracecheck does not read, dropped to keep the fixtures small.
DROP = (
    "state_sha256", "rng_6c5d", "latch_id", "latch_prio",
    "mint_6e3a", "gate_6e3c", "code_6d9e", "code_6d9c",
)
P = ({"x": 0x6CA2, "cell": 0x6CB0, "bank": 0x7616},
     {"x": 0x6D22, "cell": 0x6D30, "bank": 0x7596})


def cell_of(who, x, y):
    """$10f16 / $c76c: the far row is above 14 for player 1, to 58 for 2."""
    far = y > 14 if who == 0 else y <= 58
    return 9 + x // 40 + (4 if far else 0)


def run(p1, p2, holes, joys, frames, stop=None, start=5):
    """p1, p2: (x, row). holes: (player, cell) pairs, cells 1..8 being that
    bank's hp records. joys: the two sticks, held from `start` to `stop`."""
    script = [(start, *joys)]
    if stop:
        script.append((stop, 0, 0))
    return {"at": (p1, p2), "holes": holes, "script": script, "frames": frames}


IDLE1, IDLE2 = (115, 18), (45, 54)

RUNS = {
    # The four row limits, stick released while stopped there.
    "drop_limit_released": run((115, 18), (45, 54), [], (U, D), 70, stop=20),
    "drop_limit_safe": run((115, 18), (45, 54), [], (D, U), 140, stop=90),
    # The two limits that give way, stick held.
    "drop_back_p1": run((115, 18), IDLE2, [], (U, 0), 90),
    "drop_front_p2": run(IDLE1, (45, 54), [], (0, D), 90),
    # A hole straight ahead: released, then held, each way.
    "drop_hole_released": run((115, 10), (45, 62), [(0, 15), (1, 14)],
                              (U, D), 70, stop=15),
    "drop_hole_back_released": run((115, 18), (45, 54), [(0, 11), (1, 10)],
                                   (D, U), 70, stop=15),
    "drop_hole_up_p1": run((115, 10), IDLE2, [(0, 15)], (U, 0), 90),
    "drop_hole_down_p1": run((115, 18), IDLE2, [(0, 11)], (D, 0), 90),
    "drop_hole_down_p2": run(IDLE1, (45, 62), [(1, 14)], (0, D), 90),
    "drop_hole_up_p2": run(IDLE1, (45, 54), [(1, 10)], (0, U), 90),
    # Diagonal jumps with floor to land on: player 1 in one direction, player 2
    # in the opposite one.
    "drop_jump_up_right": run((75, 14), (75, 59), [(0, 14), (1, 14)],
                              (U | R, D | R), 60, stop=8),
    "drop_jump_up_left": run((85, 14), (85, 59), [(0, 15), (1, 15)],
                             (U | L, D | L), 60, stop=8),
    "drop_jump_down_right": run((45, 15), (75, 58), [(0, 10), (1, 10)],
                                (D | R, U | R), 60, stop=8),
    "drop_jump_down_left": run((115, 15), (85, 58), [(0, 11), (1, 11)],
                               (D | L, U | L), 60, stop=8),
    # ST bugs: player 2 up-left asks player 1's hp record 2; down reads its own
    # hp records 7 and 6 where the walk copies 15 and 14 are what it lands on.
    "drop_bug_up_left_p2": run(IDLE1, (85, 58), [(1, 11), (1, 10)],
                               (0, U | L), 100, stop=8),
    "drop_bug_up_left_blocked": run(IDLE1, (85, 58), [(1, 11), (0, 2)],
                                    (0, U | L), 40, stop=8),
    "drop_bug_down_right_p2": run(IDLE1, (75, 59), [(1, 14), (1, 15)],
                                  (0, D | R), 100, stop=8),
    "drop_bug_down_left_p2": run(IDLE1, (85, 59), [(1, 15), (1, 14)],
                                 (0, D | L), 100, stop=8),
    # No floor to land on: the column step is undone (14, 13), or, when only
    # the row changed, the row step is (24, 25).
    "drop_block_side": run((79, 10), (79, 62), [(0, 11), (0, 15), (1, 11), (1, 7)],
                           (U | R, D | R), 60, stop=12),
    "drop_block_side_left": run((80, 10), (80, 62), [(0, 10), (0, 14), (1, 10), (1, 6)],
                                (U | L, D | L), 60, stop=12),
    "drop_block_row": run((75, 14), (75, 59), [(0, 14), (0, 15), (1, 14), (1, 7)],
                          (U | R, D | R), 60, stop=8),
    # Player 1 up and right out of column 4 stumbles sideways without asking
    # whether only the row changed; player 2 down and right from there asks.
    "drop_column_four": run((140, 14), (140, 59), [(0, 16), (1, 16)],
                            (U | R, D | R), 60, stop=8),
    # The side limits while moving in depth.
    "drop_side_limit": run((150, 18), (10, 54), [], (U | R, D | L), 70, stop=12),
}


def pokes(r):
    out = [(0x6DA0, "00"), (0x6DA1, "00"), (0x6E3C, "7fff"),
           # the disc in play: inactive, and back in player 2's hand
           (0x6E4E, "00"), (0x6D8A, "0000"),
           # player 2: standing idle instead of mid-smash
           (0x6D2E, "00"), (0x6D29, "00"), (0x6D2A, "00"),
           (0x6D5A, "0000468c"), (0x6D62, "0006")]
    for who, (p, (x, y)) in enumerate(zip(P, r["at"])):
        out.append((p["x"], f"{x:04x}"))
        out.append((p["x"] + 4, f"{y:04x}"))
        out.append((p["cell"], f"{cell_of(who, x, y):04x}"))
    for who, cell in r["holes"]:
        out.append((P[who]["bank"] + 8 * cell, "0000"))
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
                    f"s{p['state']:<2} x{p['x']:<4} y{p['y']:<3} c{p['cell']:<3} a{p['anim']:x}"
                    for p in d["player"]), "fin", d["finished"])
            prev = now


if __name__ == "__main__":
    main()
