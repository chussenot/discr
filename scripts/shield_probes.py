#!/usr/bin/env python3
"""Record the shield stances and deflections (OpenSpec player-one-offense 5, 6).

    make -C oracle
    python3 scripts/shield_probes.py --seed seeds/match_challenge.seed

Writes tests/fixtures/shield_stance.ndjson and shield_deflect.ndjson. Each file
is a list of independent oracle runs, one poked copy of the seed per run (see
the two provenance files). A row carries the run's name, then the columns of
scripts/thin_p2_trace.py, with `k` (player 2's joystick byte of each pass, the
second port in a two-player match) in place of `a`, and `s` (the score).
"""
import argparse
import hashlib
import json
import pathlib
import struct
import subprocess
import tempfile

from thin_p2_trace import DISC, PLAYER, TAIL
from oracle_timing import LEGACY  # reports/main-loop-pacing.md section 7

ROOT = pathlib.Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "tests" / "fixtures"

UP, DOWN, LEFT, RIGHT, FIRE = 0x01, 0x02, 0x04, 0x08, 0x80
HOLD, HOLD_LEFT, HOLD_RIGHT = 0x82, 0x86, 0x8A

# Two players, no bonus roll, every disc slot empty, player 2 idle.
BASE = {
    0x6DA0: "00", 0x6DA1: "00", 0x6E3C: "7fff",
    0x6D2E: "00", 0x6D29: "00", 0x6D5A: "0000468c", 0x6D62: "0006",
    0x6D8A: "0000",
    **{0x6E3E + i * 0x42: "00" * 24 for i in range(8)},
}
P1_X, P1_Y, P2_X, P2_Y = 117, 18, 90, 54


def word(value):
    return f"{value & 0xFFFF:04x}"


def disc(wx, wz, dk, own, wy=81, vx=0, dmg=1, slot=0):
    """One live disc record. `own` is 1 or 2: whose disc it is."""
    record = struct.pack(">hhhhhhhhBBIh", wx, wy, wz, vx, 0, dk, 0, 0,
                         0xFF, 0xFF if own == 1 else 0, 0, dmg)
    return {0x6E3E + slot * 0x42: record.hex()}


def ledger(p1=0, p2=0):
    """Discs out and discs held, per player ($6d0a/$6d0c, $6d8a/$6d8c)."""
    pokes = {0x6D0A: word(p1), 0x6D8A: word(p2)}
    if p1:
        pokes[0x6D0C] = word(p1)
    return pokes


def p1(events):
    return [(f, b, 0) for f, b in events]


def p2(events):
    return [(f, 0, b) for f, b in events]


def held(byte, frames, side=p1, start=2):
    return side([(start, byte), (frames, 0)])


def stance_runs():
    """(name, pokes, joystick events (frame, port 1, port 0), frames)."""
    turns = [(10, HOLD, 0), (30, 0, 0), (40, HOLD_LEFT, 0), (50, HOLD, 0),
             (70, HOLD_RIGHT, 0), (80, HOLD_LEFT, 0), (100, 0, 0),
             (120, HOLD_RIGHT, HOLD), (140, 0, HOLD_LEFT), (160, 0, HOLD_RIGHT),
             (180, 0, HOLD), (200, 0, 0), (210, 0, HOLD_LEFT), (224, 0, 0),
             (236, 0, HOLD_RIGHT), (250, 0, 0)]
    yield "turns", {}, turns, 262
    # Player 1 at the two edges; player 2 has no probe.
    for name, x in (("edge_left", 28), ("edge_inside_left", 29),
                    ("edge_right", 132), ("edge_inside_right", 131)):
        side = HOLD_LEFT if "left" in name else HOLD_RIGHT
        yield name, {0x6CA2: word(x)}, p1([(8, side), (24, 0), (30, HOLD),
                                           (40, side), (56, 0)]), 64
    for name, x in (("p2_edge_left", 8), ("p2_edge_right", 152)):
        side = HOLD_LEFT if "left" in name else HOLD_RIGHT
        yield name, {0x6D22: word(x)}, p2([(8, side), (24, 0)]), 32
    # A destroyed cell beside player 1: cell 14 ($7616 + 14*8), from x 85.
    hole = {0x6CA2: word(85), 0x6CB0: word(15), 0x7686: "0000"}
    yield "hole", hole, p1([(8, HOLD_LEFT), (24, 0), (30, HOLD),
                            (40, HOLD_LEFT), (56, 0)]), 64
    # Fire with down from a walk and from a depth move.
    yield "from_walk_left", {}, p1([(4, LEFT), (16, HOLD_LEFT), (30, 0)]), 40
    yield "from_walk_right", {0x6CA2: word(60)}, p1(
        [(4, RIGHT), (16, HOLD), (30, 0)]), 40
    yield "from_up", {}, p1([(4, UP), (9, HOLD_RIGHT), (24, 0)]), 34
    yield "from_down", {}, p1([(4, DOWN), (10, HOLD), (24, 0)]), 34
    yield "fire_alone", {}, p1([(4, FIRE), (14, HOLD), (24, FIRE), (34, 0)]), 40
    # An incoming disc that the swing does not reach: the choice by height and
    # the timing, with nothing turned back.
    for side, byte in (("up", HOLD), ("left", HOLD_LEFT), ("right", HOLD_RIGHT)):
        for height, wy in (("high", 80), ("low", 79)):
            yield (f"p1_{side}_{height}",
                   {**ledger(p2=1), **disc(40, 45, -1, 2, wy=wy)},
                   held(byte, 56), 64)
            yield (f"p2_{side}_{height}",
                   {**ledger(p1=1), **disc(30, 30, 1, 1, wy=wy)},
                   held(byte, 50, p2), 58)
    # The nearer of two discs picks the height; a receding disc is not seen.
    two = {**ledger(p2=2), **disc(30, 60, -1, 2, wy=81),
           **disc(40, 40, -1, 2, wy=60, slot=1)}
    yield "p1_two_discs", two, held(HOLD, 70), 76
    away = {**ledger(p2=1), **disc(40, 20, 1, 2)}
    yield "p1_receding", away, held(HOLD, 30), 36
    passed = {**ledger(p2=1), **disc(40, 17, -1, 2)}
    yield "p1_passed", passed, held(HOLD, 14, start=1), 20


def deflect_runs():
    stances = (("up", HOLD, 0), ("left", HOLD_LEFT, -17),
               ("right", HOLD_RIGHT, 17))
    for side, byte, dx in stances:
        for height, wy in (("high", 81), ("low", 60)):
            yield (f"p1_{side}_{height}",
                   {**ledger(p2=1), **disc(P1_X + dx, 40, -1, 2, wy=wy, dmg=3)},
                   held(byte, 44), 56)
        yield (f"p1_{side}_own",
               {**ledger(p1=1), **disc(P1_X + dx, 40, -1, 1)},
               held(byte, 44), 56)
    yield ("p1_fast", {**ledger(p2=1), **disc(P1_X, 75, -3, 2, dmg=3)},
           held(HOLD, 40), 48)
    for name, byte, x, vx in (("p1_slanted_left", HOLD_LEFT, 122, -1),
                              ("p1_slanted_right", HOLD_RIGHT, 112, 1)):
        yield (name, {**ledger(p2=1), **disc(x, 40, -1, 2, vx=vx)},
               held(byte, 44), 56)
    # The four edges of each box: px + lo - 8 and px + hi + 4, and one past.
    for side, byte, lo, hi in (("up", HOLD, -6, 6), ("left", HOLD_LEFT, -25, -10),
                               ("right", HOLD_RIGHT, 10, 25)):
        low, high = P1_X + lo - 8, P1_X + hi + 4
        for x in (low - 1, low, high, high + 1):
            yield (f"p1_edge_{side}_{x}", {**ledger(p2=1), **disc(x, 30, -1, 2)},
                   held(byte, 24), 30)
    # The push back stops at row 2.
    for y in (3, 2):
        yield (f"p1_row_{y}", {0x6CA6: word(y), **ledger(p2=1),
                               **disc(P1_X, 24, -1, 2)}, held(HOLD, 34), 40)
    yield ("p1_training", {0x6CA0: "01", **ledger(p2=1),
                           **disc(P1_X, 30, -1, 2)}, held(HOLD, 30), 36)
    # The box words are written by the stance's handler, so the disc loop of
    # the first pass in a stance still reads the previous ones.
    # Player 2 stands aside: the disc starts beyond its depth.
    stale = {0x6D22: word(20), **ledger(p2=1), **disc(P1_X - 20, 61, -1, 2)}
    yield ("p1_stale_left_box", stale,
           p1([(2, HOLD_LEFT), (14, 0), (40, HOLD), (56, 0)]), 62)
    for x in (105, 111):
        yield (f"p1_stale_empty_box_{x}",
               {**ledger(p2=1), **disc(x, 31, -1, 2)},
               p1([(10, HOLD), (24, 0)]), 30)

    yield ("p2_stale_empty_box",
           {**ledger(p1=1), **disc(P2_X - 13, 49, 1, 1)},
           held(HOLD, 14, p2), 20)
    # Outside the right box, inside the body box: the shield does not save.
    yield ("p1_body_right", {**ledger(p2=1), **disc(P1_X, 30, -1, 2)},
           held(HOLD_RIGHT, 40), 46)

    for side, byte, dx in stances:
        for height, wy in (("high", 81), ("low", 60)):
            yield (f"p2_{side}_{height}",
                   {**ledger(p1=1), **disc(P2_X + dx, 34, 1, 1, wy=wy)},
                   held(byte, 36, p2), 46)
        # From z 20, so the stance is up before the disc is near enough for
        # an idle player 2 to start steering it.
        yield (f"p2_{side}_own",
               {**ledger(p2=1), **disc(P2_X + dx, 20, 1, 2, dmg=3)},
               held(byte, 50, p2), 58)
    for side, byte, lo, hi in (("up", HOLD, -6, 6), ("left", HOLD_LEFT, -25, -10),
                               ("right", HOLD_RIGHT, 10, 25)):
        low, high = P2_X + lo - 8, P2_X + hi + 4
        for x in (low - 1, low, high, high + 1):
            yield (f"p2_edge_{side}_{x}", {**ledger(p1=1), **disc(x, 40, 1, 1)},
                   held(byte, 24, p2), 30)
    for y in (68, 69):
        yield (f"p2_row_{y}", {0x6D26: word(y), **ledger(p1=1),
                               **disc(P2_X, 50, 1, 1)}, held(HOLD, 34, p2), 40)


def record(args, tmp, name, pokes, events, frames):
    ram = bytearray(args.seed.read_bytes())
    for addr, value in {**BASE, **pokes}.items():
        raw = bytes.fromhex(value)
        ram[addr:addr + len(raw)] = raw
    seed = tmp / "poked.seed"
    seed.write_bytes(ram)
    meta = json.loads(pathlib.Path(f"{args.seed}.json").read_text())
    meta["sha256"] = hashlib.sha256(ram).hexdigest()
    meta["ram"] = str(seed)
    pathlib.Path(f"{seed}.json").write_text(json.dumps(meta))
    script = tmp / "run.script"
    script.write_text("".join(f"j {f} {a:02x} {b:02x}\n" for f, a, b in events))
    trace = tmp / "trace.ndjson"
    subprocess.run([args.oracle, *LEGACY, "--seed", seed, "--script", script,
                    "--frames", str(frames), "--trace", trace],
                   check=True, capture_output=True)
    last = {}
    for line in trace.open():
        r = json.loads(line)
        row = {
            "run": name,
            "f": r["frame"],
            "u": r["updates"],
            "o": r["outer"],
            "j": r["pass_joy"],
            "k": r["pass_joy2"],
            "p": [[p[k] for k in PLAYER] + p["box"] + [p[k] for k in TAIL]
                  for p in r["player"]],
            "d": [[i] + [d[k] for k in DISC]
                  for i, d in enumerate(r["disc"]) if d["act"]],
            "s": r["score"],
        }
        for short, key in (("g", "grid"), ("b", "banks")):
            if r[key] != last.get(key):
                row[short] = last[key] = r[key]
        yield json.dumps(row, separators=(",", ":")) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seed", type=pathlib.Path, required=True)
    parser.add_argument("--oracle", default=ROOT / "oracle" / "disc-oracle")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        tmp = pathlib.Path(directory)
        for fixture, runs in (("shield_stance", stance_runs()),
                              ("shield_deflect", deflect_runs())):
            out = FIXTURES / f"{fixture}.ndjson"
            with out.open("w") as sink:
                for run in runs:
                    sink.writelines(record(args, tmp, *run))
            digest = hashlib.sha256(out.read_bytes()).hexdigest()
            print(f"{out.name}: {out.stat().st_size} bytes, sha256 {digest}")


if __name__ == "__main__":
    main()
