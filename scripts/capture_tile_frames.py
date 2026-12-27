#!/usr/bin/env python3
"""Capture the original's floors and back wall while tiles are hit.

The seeds are poked (discs placed one step short of a wall, tiles given hit
points) and two drawing calls are replaced by RTS so that nothing covers the
tiles: $9d9c (players and discs) and $a484 (the effect of a hit on the near
wall). The tile code is untouched. See tests/fixtures/tile_frames.provenance.md.

Writes tests/fixtures/tile_frames.ndjson. No pixel is written to it; the
pictures go to --dump (under tmp/, gitignored).

    python3 scripts/capture_tile_frames.py            # regenerate
    python3 scripts/capture_tile_frames.py --check    # compare, write nothing
"""
import argparse, json, os, subprocess, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import capture_frames as cf  # noqa: E402
import oracle_palette as op  # noqa: E402
from oracle_timing import LEGACY  # reports/main-loop-pacing.md section 7

RESTORE_BUFFER = 0x1571C
RTS = "4e75"
NO_SPRITES = [(0x9D9C, RTS), (0xA484, RTS)]
# No second joystick and no computer opponent, and no bonus roll.
IDLE = [(0x6DA0, "00"), (0x6DA1, "00"), (0x6E3C, "7fff")]


def disc(slot, fields):
    """Pokes for disc record `slot`: a copy of the seed's disc 0, changed."""
    base = 0x6E3E + 0x42 * slot
    return [("copy", base, 0x6E3E, 0x42)] + [(base + o, v) for o, v in fields]


def far_disc(slot, x, y, z):
    """Player 1's disc, going out, at (x, y, z)."""
    return disc(slot, [(0, "%04x" % x), (2, "%04x" % y), (4, "%04x" % z),
                       (0x11, "ff")])


LEDGER = [(0x6D8A, "0000"), (0x6D8C, "0003"), (0x6D0C, "0001"),
          (0x6D0A, "0001")]

# name: (pokes, frames captured)
PROGRAMMES = {
    # Far tile 8 takes a hit and survives: 4 hit points, the disc takes 3.
    "hit": (LEDGER + far_disc(0, 130, 81, 78) + [(0x75D8, "0004")],
            [1, 2, 3, 4, 5, 6, 7, 10]),
    # The indestructible tile is hit.
    "hit7": (LEDGER + far_disc(0, 130, 81, 78) + [(0x75D8, "0007")],
             [1, 2, 3, 6, 7, 10]),
    # Far tile 8 is destroyed, as in farhit.ndjson.
    "break": (LEDGER + far_disc(0, 130, 81, 78) + [(0x75D8, "0001")],
              [1, 2, 3, 6, 10, 11, 18, 26, 34, 41, 42, 43, 46, 49, 50, 51, 52,
               55]),
    # Two far tiles collapse at once, one hit survives, and a near tile (7,
    # as in fall_p1.ndjson) collapses with them.
    "two": (LEDGER + far_disc(0, 130, 81, 78) + [(0x75D8, "0001")]
            + far_disc(1, 40, 40, 75) + [(0x75A8, "0001")]
            + far_disc(2, 100, 40, 76) + [(0x75B8, "0005")]
            + disc(3, [(0, "0060"), (2, "0000"), (4, "0002"), (8, "0000"),
                       (0x0A, "fffd"), (0x11, "00")])
            + [(0x7650, "0001")],
            [1, 2, 3, 4, 5, 6, 7, 8, 12, 16, 22, 28, 34, 40, 44, 48, 50, 51, 52,
             53, 54, 56, 60]),
}


def poked(seed, pokes, tmp, name):
    """A copy of `seed` with `pokes` applied, and its sidecar."""
    with open(seed, "rb") as f:
        ram = bytearray(f.read())
    original = bytes(ram)
    for poke in pokes:
        if poke[0] == "copy":
            _, to, start, length = poke
            ram[to:to + length] = original[start:start + length]
        else:
            data = bytes.fromhex(poke[1])
            ram[poke[0]:poke[0] + len(data)] = data
    path = os.path.join(tmp, name + ".seed")
    with open(path, "wb") as f:
        f.write(ram)
    with open(seed + ".json") as f:
        meta = json.load(f)
    meta["sha256"], meta["ram"] = cf.sha(ram), path
    with open(path + ".json", "w") as f:
        json.dump(meta, f)
    return path, cf.sha(ram)


def redrawn(oracle, path, tmp):
    """Draw the poked banks' wall into the seed's buffers, as a round's start
    would have ($121d0): the seed's still show the tiles it was saved with."""
    with open(path, "rb") as f:
        ram = bytearray(f.read())
    ram[0x12358:0x1235A] = bytes.fromhex(RTS)
    stopped = path + ".draw"
    with open(stopped, "wb") as f:
        f.write(ram)
    with open(path + ".json") as f:
        meta = json.load(f)
    meta["sha256"], meta["ram"] = cf.sha(ram), stopped
    with open(stopped + ".json", "w") as f:
        json.dump(meta, f)
    banks = bytes(ram[0x7596:0x769E])
    before = bytes(ram[RESTORE_BUFFER:RESTORE_BUFFER + cf.SCREEN_BYTES])
    after = draw_tiles(oracle, stopped, [banks + before], tmp)[0]

    with open(path, "rb") as f:
        ram = bytearray(f.read())
    ram[RESTORE_BUFFER:RESTORE_BUFFER + cf.SCREEN_BYTES] = after
    # The wall's rows, 75..107, x 96..223, in both screen buffers.
    for buffer in (0x70600, 0x78300):
        for y in range(75, 108):
            row = 160 * y + 48
            ram[buffer + row:buffer + row + 64] = \
                after[row:row + 64]
    with open(path, "wb") as f:
        f.write(ram)
    with open(path + ".json") as f:
        meta = json.load(f)
    meta["sha256"] = cf.sha(ram)
    with open(path + ".json", "w") as f:
        json.dump(meta, f)
    return cf.sha(ram)


def draw_tiles(oracle, seed, records, tmp):
    """Call $121d0 once per record (banks + restore buffer); the buffers."""
    records_in = os.path.join(tmp, "draw.in")
    records_out = os.path.join(tmp, "draw.out")
    with open(records_in, "wb") as f:
        f.write(b"".join(records))
    run = subprocess.run(
        [oracle, *LEGACY, "--seed", seed, "--call", "0x121d0", records_in, records_out,
         "--call-window", "0x7596", "0x769e", "--call-window",
         hex(RESTORE_BUFFER), hex(RESTORE_BUFFER + cf.SCREEN_BYTES)],
        stderr=subprocess.PIPE, text=True)
    if run.returncode:
        sys.exit("capture_tile_frames: $121d0 failed:\n" + run.stderr)
    size = len(records[0])
    out = []
    with open(records_out, "rb") as f:
        for _ in records:
            data = f.read(size + 1)
            if len(data) != size + 1 or data[-1]:
                sys.exit("capture_tile_frames: $121d0 did not return")
            out.append(data[size - cf.SCREEN_BYTES:size])
    return out


def restore_buffers(oracle, seed, tmp):
    """Run the round-start tile routine $121d0 on an empty buffer, for every
    tile type and hit points. [record]."""
    # $12358 jumps on to the screen's dissolve; stop before it.
    path, seed_sha = poked(seed, [(0x12358, RTS)], tmp, "restore")
    kinds = [(t, hp) for hp in range(1, 8) for t in (1, 2)]
    cases = []
    for start in range(0, len(kinds), 2):
        banks = bytearray(0x769E - 0x7596)
        for base in (0, 0x80):
            for cell in range(1, 9):
                t, hp = kinds[(start + cell - 1) % len(kinds)]
                # One tile gone, the floor's gaps elsewhere than the wall's.
                # No bonus flag: a round starts without one ($121fe would draw
                # a flagged tile as 7 hit points).
                if cell == 1 + start % 8:
                    t = hp = 0
                walk = 0 if cell == 1 + (start + 5) % 8 else 1
                for at, words in ((cell, (t, hp)), (cell + 8, (walk, 1))):
                    banks[base + 8 * at:base + 8 * at + 4] = b"".join(
                        w.to_bytes(2, "big") for w in words)
        cases.append(bytes(banks))
    buffers = draw_tiles(
        oracle, path, [banks + bytes(cf.SCREEN_BYTES) for banks in cases],
        tmp)
    return [{
        "name": "restore_%d" % i,
        "seed_sha256": seed_sha,
        "banks_7596": banks.hex(),
        "index_sha256": cf.sha(cf.decode(buffer)),
    } for i, (banks, buffer) in enumerate(zip(cases, buffers))]


def capture(oracle, seed, tmp):
    """[(record, screen)]."""
    out = []
    for name, (pokes, wanted) in PROGRAMMES.items():
        path, _ = poked(seed, NO_SPRITES + IDLE + pokes, tmp, name)
        seed_sha = redrawn(oracle, path, tmp)
        with open(path, "rb") as f:
            ram = f.read()
        banks = ram[0x7596:0x769E].hex()
        previous = banks
        probe = os.path.join(tmp, name + ".probe")
        cmd = [oracle, *LEGACY, "--seed", path, "--frames", str(max(wanted) + 3),
               "--trace", os.devnull, "--probe-out", probe,
               "--palette-out", probe + ".pal"]
        for lo, hi in (cf.STATE, cf.SCREENS):
            cmd += ["--probe", hex(cf.PRESENT_PC), hex(lo), hex(hi)]
        cmd += ["--probe", hex(cf.TIMER_PC), hex(cf.CLOCK[0]),
                hex(cf.CLOCK[1])]
        run = subprocess.run(cmd, stderr=subprocess.PIPE, text=True)
        if run.returncode:
            sys.exit("capture_tile_frames: %s: oracle failed:\n%s"
                     % (name, run.stderr))
        state, seen, done = None, -1, set()
        palettes = op.load(probe + ".pal")
        with open(probe) as f:
            for line in f:
                r = json.loads(line)
                mem = bytes.fromhex(r["mem"])
                if r["pc"] == cf.TIMER_PC:
                    clock = mem
                    continue
                if r["lo"] == cf.STATE[0]:
                    state = mem
                    continue
                frame = r["frame"]
                before, previous = previous, state[
                    0x7596 - cf.STATE[0]:0x769E - cf.STATE[0]].hex()
                if frame not in wanted or frame == seen:
                    continue
                seen = frame
                done.add(frame)
                at = int.from_bytes(state[0x6AAC - cf.STATE[0]:][:4], "big")
                screen = mem[at - cf.SCREENS[0]:][:cf.SCREEN_BYTES]
                out.append(({
                    "name": "%s_%03d" % (name, frame),
                    "seed_sha256": seed_sha,
                    "banks_before": banks,
                    "banks_prev": before,
                    "status": cf.status_of(ram, state, clock),
                    "frame": frame,
                    "index_sha256": cf.sha(cf.decode(screen)),
                    "palette_sha256": op.sha(op.shown(palettes, frame)),
                    "state_lo": cf.STATE[0],
                    "state": state.hex(),
                }, screen))
        if done != set(wanted):
            sys.exit("capture_tile_frames: %s: frames missed: %s"
                     % (name, sorted(set(wanted) - done)))
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", default=os.environ.get(
        "DISCR_SEED",
        os.path.join(cf.ROOT, "seeds", "match_challenge.seed")))
    ap.add_argument("--oracle",
                    default=os.path.join(cf.ROOT, "oracle", "disc-oracle"))
    ap.add_argument("--out", default=os.path.join(
        cf.ROOT, "tests", "fixtures", "tile_frames.ndjson"))
    ap.add_argument("--restore-out", default=os.path.join(
        cf.ROOT, "tests", "fixtures", "tile_restore.ndjson"))
    ap.add_argument("--dump", default=os.path.join(cf.ROOT, "tmp", "frames"))
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        oracle, seed = os.path.abspath(a.oracle), os.path.abspath(a.seed)
        frames = capture(oracle, seed, tmp)
        restored = restore_buffers(oracle, seed, tmp)
    os.makedirs(a.dump, exist_ok=True)
    for rec, screen in frames:
        with open(os.path.join(a.dump, rec["name"] + ".scr"), "wb") as f:
            f.write(screen)
    fixtures = [(a.out, [rec for rec, _ in frames]),
                (a.restore_out, restored)]
    for path, records in fixtures:
        text = "".join(json.dumps(r, separators=(",", ":")) + "\n"
                       for r in records)
        if a.check:
            with open(path) as f:
                if f.read() != text:
                    sys.exit("capture_tile_frames: %s differs" % path)
        else:
            with open(path, "w") as f:
                f.write(text)
        print("capture_tile_frames: %s: %d records, %d bytes"
              % (path, len(records), len(text)))


if __name__ == "__main__":
    main()
