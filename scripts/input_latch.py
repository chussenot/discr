#!/usr/bin/env python3
"""Measure the fire latch and the port assignment (OpenSpec input-devices 1.1).

    make -C oracle
    python3 scripts/input_latch.py --seed seeds/match_challenge.seed

Runs the oracle on tests/fixtures/input_latch_*.script and writes the matching
.ndjson files. Each row is the oracle's trace row plus two columns taken with
--probe: `pass_in` and `pass_out`, the [$6c58, $6c59] pair before and after
each call of the player dispatcher $10eac. (The trace's own `pass_joy` is
$6c58 AFTER the dispatcher.)

The seed is a one-player match. The other modes are reached by poking bytes
into a temporary copy of it (see SEEDS). The script then asserts what the
fixtures are cited for, and runs three checks that leave no fixture: keys,
port 0 in a one-player match, and the P key.
"""
import argparse
import collections
import hashlib
import json
import pathlib
import subprocess
import tempfile
from oracle_timing import LEGACY  # reports/main-loop-pacing.md section 7

ROOT = pathlib.Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "tests" / "fixtures"

SEEDS = {
    "one": {},
    "two": {0x6DA0: 0x00},                             # two players
    "two-nodisc": {0x6DA0: 0x00, 0x6D8D: 0x02},        # p2 disc_cap 4 -> 2
    "two-swapped": {0x6DA0: 0x00, 0x6C97: 0xFF},       # ports exchanged
}
RUNS = [  # fixture, script, seed, frames
    ("input_latch_walk", "input_latch_walk", "two-nodisc", 84),
    ("input_latch_depth", "input_latch_depth", "two-nodisc", 60),
    ("input_latch_disc", "input_latch_disc", "two", 50),
    ("input_latch_ports", "input_latch_ports", "two", 42),
    ("input_latch_swapped", "input_latch_ports", "two-swapped", 42),
    ("input_latch_busy", "input_latch_busy", "two", 190),
]
# INSTRUCT.TXT's two key maps (without P, checked apart), arrows and space.
KEYS = {
    "Q": 0x10, "W": 0x11, "E": 0x12, "A": 0x1E, "S": 0x1F, "D": 0x20,
    "Z": 0x2C, "X": 0x2D, "C": 0x2E, "I": 0x17, "O": 0x18, "K": 0x25,
    ";": 0x27, ",": 0x33, ".": 0x34, "/": 0x35, "Return": 0x1C,
    "Up": 0x48, "Left": 0x4B, "Right": 0x4D, "Down": 0x50, "Space": 0x39,
}


def make_seed(seed, name, tmp):
    ram = bytearray(seed.read_bytes())
    for addr, value in SEEDS[name].items():
        ram[addr] = value
    out = tmp / f"{name}.seed"
    out.write_bytes(ram)
    meta = json.loads(pathlib.Path(f"{seed}.json").read_text())
    meta["sha256"] = hashlib.sha256(ram).hexdigest()
    pathlib.Path(f"{out}.json").write_text(json.dumps(meta))
    return out


def oracle(args, seed, script, frames, tmp, extra=()):
    trace = tmp / "trace.ndjson"
    subprocess.run(
        [args.oracle, *LEGACY, "--seed", seed, "--script", script,
         "--frames", str(frames), "--trace", trace, *extra],
        check=True)
    return [json.loads(line) for line in trace.open()]


def record(args, seed, script, frames, tmp):
    probes = tmp / "probes.ndjson"
    rows = oracle(args, seed, script, frames, tmp, (
        "--probe", "0x96c2", "0x6c58", "0x6c98",
        "--probe", "0x96c6", "0x6c58", "0x6c5a", "--probe-out", probes))
    passes = collections.defaultdict(lambda: ([], []))
    for line in probes.open():
        e = json.loads(line)
        mem = bytes.fromhex(e["mem"])
        pair = list(mem[:2])
        if e["pc"] == 0x96C2:
            swapped = mem[0x6C97 - 0x6C58]
        # What happens after sample f is counted in row f + 1.
        passes[e["frame"] + 1][e["pc"] == 0x96C6].append(pair)
    for row in rows:
        row["swap_6c97"] = swapped
        row["pass_in"], row["pass_out"] = passes.get(row["frame"], ([], []))
    return rows


def passes(rows, port):
    """(frame, byte before, byte after, player record) for each pass."""
    player = 0 if port == 1 else 1
    for row in rows:
        for before, after in zip(row["pass_in"], row["pass_out"]):
            yield row["frame"], before[port != 1], after[port != 1], row["player"][player]


def check_latch(runs):
    for port in (1, 0):
        walk = list(passes(runs["input_latch_walk"], port))
        used = [(b, a) for _, b, a, _ in walk if a != b]
        # Every press, and every change with the button held, is used once.
        assert used == [(0x84, 0x04), (0x84, 0x04), (0x85, 0x05), (0x81, 0x01),
                        (0x84, 0x04), (0x80, 0x00)], (port, used)
        # Idle with the button held: never used, and directions do not walk.
        idle = [(b, a, p["x"], p["state"]) for f, b, a, p in walk if 70 <= f <= 79]
        assert {b for b, _, _, _ in idle} >= {0x80, 0x84, 0x88}, idle
        assert all(a == b and s == 0 for b, a, _, s in idle), idle
        assert len({x for _, _, x, _ in idle}) == 1, idle
        depth = list(passes(runs["input_latch_depth"], port))
        used = [(b, a) for _, b, a, _ in depth if a != b]
        assert used == [(0x81, 0x01)], (port, used)
        # Down held: walking down (state 6) happens, and fire is never used.
        assert any(p["state"] == 6 for _, _, _, p in depth)
        down = [(b, a) for _, b, a, _ in depth if b & 0x82 == 0x82]
        assert down and all(a == b for b, a in down), (port, down)
    disc = runs["input_latch_disc"]
    assert any(a != b for _, b, a, _ in passes(disc, 1))
    assert all(a == b for _, b, a, _ in passes(disc, 0))


def check_two_passes(runs):
    """A fire used up in a frame's first pass is absent in its second."""
    seen = [row for row in runs["input_latch_busy"]
            if len(row["pass_in"]) == 2
            and any(a & 0x80 and not b & 0x80
                    for a, b in zip(row["pass_in"][0], row["pass_out"][0]))]
    assert seen
    for row in seen:
        assert row["pass_in"][1] == row["pass_out"][0], row["frame"]
    # A report that landed during a dispatch would leave it open which byte a
    # player read, so this recording has none.
    for row in runs["input_latch_busy"]:
        for found, left in zip(row["pass_in"], row["pass_out"]):
            assert all(b in (a, a & 0x7F) for a, b in zip(found, left)), row["frame"]


def check_ports(runs):
    def moved(rows):
        span = [r["player"] for r in rows if r["frame"] >= 29]
        return tuple(span[-1][i]["x"] - span[0][i]["x"] for i in (0, 1))

    # Port 1 says left and port 0 right: the sign says who heard which.
    one, two = moved(runs["input_latch_ports"])
    assert one < 0 < two, (one, two)
    one, two = moved(runs["input_latch_swapped"])
    assert two < 0 < one, (one, two)


# The supervisor stack (A7 is $7e20 in the seed), with the frames the VBL and
# ACIA handlers leave on it: the residue of being interrupted, not game state.
STACK = range(0x7D00, 0x7E26)


def ram_diff(args, seed, script_text, frames, tmp):
    """Addresses where a run with this script ever differs from an idle run."""
    images = []
    for text in ("", script_text):
        script = tmp / "diff.script"
        script.write_text(text)
        rows = oracle(args, seed, script, frames, tmp,
                      ("--window", "0", "0x100000"))
        images.append([(bytes.fromhex(r["mem"]), r) for r in rows])
    differ = set()
    for (a, _), (b, _) in zip(*images):
        if a != b:
            for lo in range(0, len(a), 4096):
                if a[lo:lo + 4096] != b[lo:lo + 4096]:
                    differ.update(i for i in range(lo, lo + 4096) if a[i] != b[i])
    return sorted(differ - set(STACK)), [r for _, r in images[1]]


def check_keys(args, seed, tmp):
    script = "".join(
        f"k {5 + 3 * n} {code:x} 1\nk {7 + 3 * n} {code:x} 0\n"
        for n, code in enumerate(KEYS.values()))
    for name in ("one", "two"):
        differ, _ = ram_diff(args, make_seed(seed, name, tmp), script,
                             5 + 3 * len(KEYS) + 4, tmp)
        print(f"{len(KEYS)} keys, {name}: RAM outside the stack differs at "
              f"{[hex(a) for a in differ]}")
        assert differ == [0x6C56]
    differ, _ = ram_diff(args, make_seed(seed, "one", tmp),
                         "j 5 00 04\nj 20 00 88\nj 30 00 00\n", 45, tmp)
    print(f"port 0 in a one-player match: RAM outside the stack differs at {[hex(a) for a in differ]}")
    assert differ == [0x6C59]
    _, rows = ram_diff(args, make_seed(seed, "one", tmp),
                       "k 5 19 1\nk 7 19 0\n", 30, tmp)
    ran = [r["updates"] for r in rows[10:]]
    print(f"after scancode $19 (P): passes per frame {sorted(set(ran))}")
    assert set(ran) == {0}


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", type=pathlib.Path,
                    default=ROOT / "seeds" / "match_challenge.seed")
    ap.add_argument("--oracle", default=ROOT / "oracle" / "disc-oracle")
    args = ap.parse_args()
    with tempfile.TemporaryDirectory() as d:
        tmp = pathlib.Path(d)
        runs = {}
        for name, script, seed_name, frames in RUNS:
            runs[name] = record(args, make_seed(args.seed, seed_name, tmp),
                                FIXTURES / f"{script}.script", frames, tmp)
            out = FIXTURES / f"{name}.ndjson"
            out.write_text("".join(
                json.dumps(r, separators=(",", ":")) + "\n" for r in runs[name]))
            print(f"{out.name}: {len(runs[name])} rows, {out.stat().st_size} bytes")
        check_latch(runs)
        check_ports(runs)
        check_two_passes(runs)
        check_keys(args, args.seed, tmp)
        print("all checks passed")


if __name__ == "__main__":
    main()
