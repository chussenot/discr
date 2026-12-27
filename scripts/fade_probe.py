#!/usr/bin/env python3
"""Record the original's palette fade, call by call.

The VBL handler's fade ($8250-$82f2) reads and writes the palette registers,
which disc-oracle does not model. So a temporary copy of the seed is patched in
two places, and the original code then runs on a palette kept in RAM:

    $8270, $82c8   lea $8240.w,A0  ->  lea $0400.w,A0
    $82f4          tst.b $6c4b.w   ->  rts   (the handler's end, not the fade)

Each case is a whole fade: the routine is called once per VBL, each call fed
the previous one's memory, until both flags are clear. A record is the state
after one call. The arithmetic is the original's; nothing else is patched.

    python3 scripts/fade_probe.py            # regenerate the fixture
    python3 scripts/fade_probe.py --check    # compare, write nothing
"""
import argparse, hashlib, json, os, subprocess, sys, tempfile
from oracle_timing import LEGACY  # reports/main-loop-pacing.md section 7

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# Where the patched code finds the palette, and where the target table goes.
HARDWARE, TARGET = 0x0400, 0x0500
# $6c4c fade in, $6c4d fade out, $6c4e target pointer, $6c52 counter.
FLAGS = (0x6C4C, 0x6C54)
PATCHES = [(0x8270, "41f88240", "41f80400"),
           (0x82C8, "41f88240", "41f80400"),
           (0x82F4, "4a38", "4e75")]

# The match table of the seed (colours of DECOR03 after $115d4) and a table
# with every level of every gun.
MATCH = "0000077704110311075207410730062003630242013100200635051404130200"
RAMPS = "0000011102220333044405550666077707000070000707700077070701230456"
GREY = "0333" * 16
# (name, start palette, target, fade in, fade out, counter)
CASES = [
    ("in_match", "0000" * 16, MATCH, True, False, 2),
    ("out_match", MATCH, MATCH, False, True, 2),
    ("in_ramps", "0000" * 16, RAMPS, True, False, 0),
    ("out_ramps", RAMPS, RAMPS, False, True, 1),
    # Guns already above the target stay there: the fade only counts up.
    ("in_above", GREY, RAMPS, True, False, 2),
    # Both flags at once: the fade in runs first and reloads the counter.
    ("in_and_out", GREY, RAMPS, True, True, 0),
]
# Calls per case: seven levels at three VBLs each, and some to spare.
CALLS = 30


def step(oracle, seed, tmp, state):
    """Run the fade once on each of `state`'s memory images."""
    inp, out = os.path.join(tmp, "in"), os.path.join(tmp, "out")
    with open(inp, "wb") as f:
        f.write(b"".join(state))
    cmd = [oracle, *LEGACY, "--seed", seed, "--call", "0x8250", inp, out]
    for lo, hi in ((HARDWARE, HARDWARE + 32), FLAGS, (TARGET, TARGET + 32)):
        cmd += ["--call-window", hex(lo), hex(hi)]
    run = subprocess.run(cmd, stderr=subprocess.PIPE, text=True)
    if run.returncode:
        sys.exit("fade_probe: oracle failed:\n" + run.stderr)
    with open(out, "rb") as f:
        data = f.read()
    n = len(state[0])
    assert len(data) == len(state) * (n + 1)
    results = []
    for i in range(len(state)):
        record = data[i * (n + 1):(i + 1) * (n + 1)]
        if record[n]:
            sys.exit("fade_probe: the routine did not return")
        results.append(record[:n])
    return results


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", default=os.environ.get(
        "DISCR_SEED", os.path.join(ROOT, "seeds", "match_challenge.seed")))
    ap.add_argument("--oracle", default=os.path.join(ROOT, "oracle", "disc-oracle"))
    ap.add_argument("--out", default=os.path.join(ROOT, "tests", "fixtures",
                                                  "palette_fade.ndjson"))
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()

    with open(a.seed, "rb") as f:
        ram = bytearray(f.read())
    for at, old, new in PATCHES:
        old, new = bytes.fromhex(old), bytes.fromhex(new)
        if ram[at:at + len(old)] != old:
            sys.exit("fade_probe: $%x is not the expected code" % at)
        ram[at:at + len(new)] = new

    state = []
    for _, start, target, up, down, counter in CASES:
        flags = bytes([0xFF * up, 0xFF * down]) + TARGET.to_bytes(4, "big")
        state.append(bytes.fromhex(start) + flags + counter.to_bytes(2, "big")
                     + bytes.fromhex(target))
    lines = [[] for _ in CASES]
    with tempfile.TemporaryDirectory() as tmp:
        seed = os.path.join(tmp, "patched.seed")
        with open(seed, "wb") as f:
            f.write(ram)
        with open(a.seed + ".json", "rb") as f, open(seed + ".json", "wb") as g:
            meta = json.load(f)
            meta["sha256"] = hashlib.sha256(ram).hexdigest()
            g.write(json.dumps(meta).encode())
        for call in range(1, CALLS + 1):
            state = step(os.path.abspath(a.oracle), seed, tmp, state)
            for i, mem in enumerate(state):
                lines[i].append({
                    "case": CASES[i][0], "call": call,
                    "palette": mem[:32].hex(), "fade_in": mem[32] != 0,
                    "fade_out": mem[33] != 0,
                    "counter": int.from_bytes(mem[38:40], "big")})

    records = []
    for i, (name, start, target, up, down, counter) in enumerate(CASES):
        records.append({"case": name, "call": 0, "palette": start,
                        "target": target, "fade_in": up, "fade_out": down,
                        "counter": counter})
        records += lines[i]
    text = "".join(json.dumps(r, separators=(",", ":")) + "\n" for r in records)
    if a.check:
        with open(a.out) as f:
            if f.read() != text:
                sys.exit("fade_probe: %s differs from a fresh run" % a.out)
        print("fade_probe: identical to %s" % a.out)
        return
    with open(a.out, "w") as f:
        f.write(text)
    print("fade_probe: %d records" % len(records))


if __name__ == "__main__":
    main()
