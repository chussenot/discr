#!/usr/bin/env python3
"""Record what disc_core::effects models, over whole runs of the original.

Each run is a replayable trace: the oracle is run again with the trace's own
command and probes, the trace it writes must be the committed one, and the
probes give, at the end of every main-loop iteration ($9700):

  sizes   per disc slot, the depth band of disc+$1a (the disc's size)
  discs   bit n: disc slot n is occupied (+$10)
  trails  [slot, age, owner byte, size band] of each live trail ($704e)
  marks   [slot, wall, x, height, depth, layer, age] of each busy $722e slot;
          the world point is the one $aae8 was called for
  near    [slot, cell, tile type, age] of each busy $770e slot
  far     [slot, cell, age] of each busy $769e slot (a far tile's flash)
  bar     $6e17 and the list entry $6e18 names (0..31)

A "start" record holds `sizes`, and [slot, owner] of the newer trails and the
`near` and `far` slots, as the first pass found them. See
tests/fixtures/effect_runs.provenance.md.

    python3 scripts/capture_effect_runs.py            # regenerate
    python3 scripts/capture_effect_runs.py --check    # compare, write nothing
"""
import argparse, json, os, subprocess, sys, tempfile

sys.dont_write_bytecode = True
import capture_frames as cf
import capture_effect_frames as fx
from capture_tile_frames import poked
import oracle_timing  # reports/main-loop-pacing.md section 7

FIXTURES = os.path.join(cf.ROOT, "tests", "fixtures")

# Player 1 walks into both side walls, throwing on the way.
WALK_SCRIPT = [(10, 0x04), (60, 0x84), (70, 0x04), (80, 0x00), (85, 0x08),
               (150, 0x88), (160, 0x08), (175, 0x05), (195, 0x06),
               (215, 0x00)]

# Every far tile at 5 hit points, one of them indestructible, and player 1's
# discs put on their way to the far wall.
FLASH_POKES = ([(0x7596 + 8 * cell + 2, "0007" if cell == 8 else "0005")
                for cell in range(1, 9)]
               + fx.LEDGER
               + fx.disc(0, 130, 81, 70, owner=0xFF)
               + fx.disc(1, 40, 60, 66, owner=0xFF)
               + fx.disc(2, 100, 60, 58, owner=0xFF))

# Seven marks with six slots (bd discr-1e1.3.2.13).  Disc n meets the left wall
# on pass n + 1 (4 a pass), the first at depth 1, where its mark's third
# picture is off the screen; the seventh meets it after that slot was freed and
# while the first mark's list would still have been running.
# Player 2's animation hold ($6d62) is 3, not 2: with this many discs the second
# iteration takes two frames, and a replay, which infers the hold from the rows,
# then starts from the right one.
CUT_POKES = (fx.LEDGER + [(0x6D62, "0003")]
             + fx.disc(0, 2, 81, 0, vx=-4, owner=0xFF)
             + [p for n in range(1, 6)
                for p in fx.disc(n, 2 + 4 * n, 70, 20 + n, vx=-4, owner=0xFF)]
             + fx.disc(6, 74, 75, 30, vx=-4, owner=0xFF))

# name: (frames, seed pokes, extra oracle arguments, the trace, new?)
RUNS = {
    "idle": (929, [], [], "match_idle.ndjson", False),
    "barrier": (200, [(0x6C5D, "1f")], ["--permissive"],
                "barrier_match.ndjson", False),
    "rally": (240, [], ["--autopilot", "11", "4", "10"], "rally.ndjson",
              False),
    "walk": (240, [], [], "effects_walk.ndjson", True),
    "flash": (121, FLASH_POKES, [], "effects_flash.ndjson", True),
    "cut": (61, CUT_POKES, [], "effects_cut.ndjson", True),
}


def bands(discs):
    """disc+$1a of the eight records, as depth bands."""
    return [(fx.long(discs, 0, 0x42 * i + 0x1A) - 0x4A46) // 0xC0
            for i in range(8)]


def iteration(ram, objects, tiles, spawned, near_offsets):
    """The record of one finished iteration."""
    def at(address, n=1):
        return int.from_bytes(
            objects[address - fx.OBJECTS[0]:address - fx.OBJECTS[0] + n],
            "big")

    discs = objects[fx.DISCS[0] - fx.OBJECTS[0]:fx.DISCS[1] - fx.OBJECTS[0]]
    occupied = [i for i in range(8) if discs[0x42 * i + 0x10]]
    trails = []
    for i in occupied:
        for age in range(2):
            t = 0x704E + 0x3C * i + 0x1E * age
            if at(t + 4) & 0x80:
                table = at(t + 0xA, 4) - 0x4A46 - 0x40 * (age + 1)
                assert table % 0xC0 == 0, hex(table)
                trails.append([i, age, at(t + 8), table // 0xC0])
    marks = []
    for m in fx.marks_of(objects, spawned):
        busy, k, count = m["busy"], m["k"], m["count"]
        if busy == 0xFF:
            age = 0 if k == 0 else 13 if k == 5 else 3 * k + 1 - count
        elif k < 5:
            # $12c00/$12ac8: picture k was off the screen; the mark is over.
            age = -1 - k
        else:
            age = {2: 14, 1: 15}[busy]
        marks.append([m["slot"], m["wall"], m["x"], m["height"], m["depth"],
                      m["layer"], age])
    near = []
    for i in range(4):
        base = 0x770E + 0x14 * i - fx.TILES[0]
        live = tiles[base + 0x12]
        if not live:
            continue
        offset = fx.words(tiles, 0, base)[0]
        routine = fx.long(tiles, 0, base + 2)
        entry = fx.long(tiles, 0, base + 6)
        age = ((entry - 0x5EFC) // 4 - 1 if live == 0xFF
               else {2: 3, 1: 4}[live])
        near.append([i, near_offsets.index(offset),
                     {0x14D74: 1, 0x14E1A: 2}[routine], age])
    return {
        "sizes": bands(discs),
        "discs": sum(1 << i for i in occupied),
        "trails": trails,
        "marks": marks,
        "near": near,
        "far": fx.far_flashes(ram, tiles),
        "bar": [at(0x6E17), (at(0x6E18, 4) - 0x4F94) // 4],
    }


def same_run(old, new):
    """Whether two traces hold the same run: an older one may lack columns a
    newer oracle writes, and the later entries of a tile list."""
    a, b = old.splitlines(), new.splitlines()
    def agrees(x, y):
        if isinstance(x, list):
            return all(map(agrees, x, y))
        if isinstance(x, dict):     # a thinned trace drops the discs' sx/sy
            return all(agrees(v, y[k]) for k, v in x.items())
        return x == y
    return len(a) == len(b) and all(
        agrees(v, q[k]) for p, q in zip(map(json.loads, a), map(json.loads, b))
        for k, v in p.items() if k in q and k != "state_sha256")


def trace_name(trace, timing):
    """The `_st` recording's name under ST timing."""
    return trace.replace(".ndjson", "_st.ndjson") if timing == "st" else trace


def record(oracle, seed, name, tmp, timing):
    frames, pokes, extra, trace, new = RUNS[name]
    trace = trace_name(trace, timing)
    if pokes:
        seed, _ = poked(seed, pokes, tmp, name)
    with open(seed, "rb") as f:
        ram = f.read()
    # $a472, by cell.
    near_offsets = fx.words(ram, 0, fx.NEAR_OFFSETS, 9)
    if name == "walk":
        script = os.path.join(tmp, "walk.txt")
        with open(script, "w") as f:
            f.write("".join(line + "\n" for line in fx.stick(WALK_SCRIPT)))
        extra = extra + ["--script", script]
    out, traced = (os.path.join(tmp, name + e) for e in (".probe", ".trace"))
    cmd = [oracle, *oracle_timing.flags(timing), "--seed", seed, "--frames", str(frames), "--trace", traced,
           "--probe-out", out] + extra
    for pc, lo, hi in ((fx.PASS_PC,) + fx.PASS, (fx.PROJECT_PC,) + fx.DISCS,
                       (fx.MARK_PC,) + fx.PLAYERS,
                       (cf.PRESENT_PC,) + fx.PASS):
        cmd += ["--probe", hex(pc), hex(lo), hex(hi)]
    done = subprocess.run(cmd, stderr=subprocess.PIPE, text=True)
    # A match that ends stops the oracle at its first floppy access.
    if done.returncode and "ff8606" not in done.stderr:
        sys.exit("capture_effect_runs: %s: oracle failed:\n%s"
                 % (name, done.stderr))

    records, spawned, busy = [], [None] * 6, [0] * 6
    projected, started = None, False
    with open(out) as f:
        for line in f:
            r = json.loads(line)
            pc, lo, regs = r["pc"], r["lo"], r["regs"]
            m = bytes.fromhex(r["mem"])
            if pc == fx.PASS_PC:
                projected = None
                if not started:
                    started = True
                    # The newer trail of each slot, which the first pass
                    # makes the older one.
                    before = iteration(ram, fx.cut(m, lo, fx.OBJECTS),
                                       fx.cut(m, lo, fx.TILES), spawned,
                                       near_offsets)
                    # A mark's world point is only known from its making, and
                    # no barrier's cursor could be seeded either.
                    assert not before["marks"] and not before["bar"][0]
                    live = [[i, m[0x704E + 0x3C * i + 8 - lo]]
                            for i in range(8)
                            if m[0x704E + 0x3C * i + 4 - lo] & 0x80]
                    records.append({
                        "kind": "start", "run": name, "trails": live,
                        "near": before["near"], "far": before["far"],
                        "sizes": bands(fx.cut(m, lo, fx.DISCS))})
            elif pc == fx.PROJECT_PC:
                a = regs[13] - fx.DISCS[0]
                projected = None if regs[4] & 0x8000 else [
                    fx.signed(v) for v in fx.words(m, 0, a, 3)]
            elif pc == fx.MARK_PC:
                sx, sy, layer = (regs[i] & 0xFFFF for i in (0, 1, 4))
                wall = fx.LISTS[regs[9]]
                if projected:
                    x, height, depth = projected
                    projected = None
                else:
                    x = 0 if fx.signed(sx) < 160 else 0x9F
                    height, depth = 0x50, layer
                # $aae8 takes the first free slot.
                if 0 in busy:
                    slot = busy.index(0)
                    busy[slot] = 0xFF
                    spawned[slot] = {"wall": wall, "x": x, "height": height,
                                     "depth": depth, "layer": layer,
                                     "sx": sx, "sy": sy}
            else:
                objects = fx.cut(m, lo, fx.OBJECTS)
                records.append(dict(
                    {"kind": "iteration", "run": name, "frame": r["frame"]},
                    **iteration(ram, objects, fx.cut(m, lo, fx.TILES), spawned,
                                near_offsets)))
                busy = [objects[0x722E + 0x28 * i + 0xA - fx.OBJECTS[0]]
                        for i in range(6)]
    with open(traced, "rb") as f:
        rows = f.read()
    return records, rows, trace, new


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", default=os.environ.get(
        "DISCR_SEED", os.path.join(cf.ROOT, "seeds", "match_challenge.seed")))
    ap.add_argument("--oracle",
                    default=os.path.join(cf.ROOT, "oracle", "disc-oracle"))
    ap.add_argument("--out")
    oracle_timing.add_argument(ap)
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    a.out = a.out or os.path.join(FIXTURES,
                                  trace_name("effect_runs.ndjson", a.timing))
    for path in (a.seed, a.oracle):
        if not os.path.exists(path):
            sys.exit("capture_effect_runs: missing %s" % path)
    records, stale = [], []
    with tempfile.TemporaryDirectory() as tmp:
        for name in RUNS:
            got, rows, trace, new = record(os.path.abspath(a.oracle),
                                           os.path.abspath(a.seed), name, tmp,
                                           a.timing)
            records += got
            path = os.path.join(FIXTURES, trace)
            if new and not a.check:
                with open(path, "wb") as f:
                    f.write(rows)
            with open(path, "rb") as f:
                if not same_run(f.read(), rows):
                    stale.append(trace)
    if stale:
        sys.exit("capture_effect_runs: the oracle no longer writes %s"
                 % ", ".join(stale))
    text = "".join(json.dumps(r, separators=(",", ":")) + "\n"
                   for r in records)
    if a.check:
        with open(a.out) as f:
            if f.read() != text:
                sys.exit("capture_effect_runs: %s differs" % a.out)
    else:
        with open(a.out, "w") as f:
            f.write(text)
    print("capture_effect_runs: %s: %d records, %d bytes"
          % (a.out, len(records), len(text)))


if __name__ == "__main__":
    main()
