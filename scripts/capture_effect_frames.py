#!/usr/bin/env python3
"""Record the original's discs, wall marks, bonus icons and barrier.

The seeds are poked (discs placed near walls, players walked into the sides, a
bonus icon or a barrier put up) and nothing in the program is patched: every
frame is the original's whole picture. See
tests/fixtures/effect_frames.provenance.md.

Writes tests/fixtures/effect_frames.ndjson, of three kinds:

  frame  the state at $9700 (players, tiles, and $6e00..$7340: bonus, discs,
         trails, wall marks), the first $1e bytes of each disc record as the
         last two passes found it ($a4ea), the world point of every wall mark, and the SHA-256 of
         the finished frame's colour indices with the status bar zeroed
  strike one pass of one disc that reached a wall: the records $a4ea found,
         the tile banks, and what $aae8 and $a434 made of it
  slots  the six $722e and four $770e slots after each iteration of one run

No pixel is written; the pictures go to --dump (under tmp/, gitignored).

    python3 scripts/capture_effect_frames.py            # regenerate
    python3 scripts/capture_effect_frames.py --check    # compare, write nothing
"""
import argparse, json, os, subprocess, sys, tempfile

sys.dont_write_bytecode = True
import capture_frames as cf
import loriciel_depack as ld
from capture_tile_frames import RTS, covered, poked

PLAYERS = (0x6CA0, 0x6D90)
OBJECTS = (0x6E00, 0x7340)
TILES = (0x7596, 0x77DE)
DISCS = (0x6E3E, 0x704E)
# The oracle takes eight probes, so windows are read whole and cut here.
PASS = (0x6E00, 0x77DE)
STATE = cf.STATE

# Entry of the disc loop (a pass), the disc's projection, the two spawns and
# the finished frame.
PASS_PC, PROJECT_PC, MARK_PC, NEAR_PC = 0xA4EA, 0xA6B2, 0xAAE8, 0xA434
# The animation list a mark plays says which wall it is on.
LISTS = {0x4F00: "side", 0x4EB6: "far", 0x4F4A: "near"}
# $a472: the screen offset of the near wall's flash, by cell.
NEAR_OFFSETS = 0xA472

# No computer opponent input and no bonus roll.
IDLE = [(0x6DA0, "00"), (0x6DA1, "00"), (0x6E3C, "7fff")]


def clean():
    """No trail, mark or flash left from the seed. A trail record keeps its row
    count (+$06), which $a4ea never writes."""
    trails = [(0x704E + 0x1E * i + o, v) for i in range(16)
              for o, v in ((0x04, "0000"), (0x1A, "00000000"))]
    return trails + [(0x722E, "00" * 0xF0), (0x770E, "00" * 0x50)]


def disc(slot, x, y, z, vx=0, kind=1, owner=0):
    """Pokes for disc record `slot`: the seed's disc 0, moved."""
    base = 0x6E3E + 0x42 * slot
    fields = [(0, x), (2, y), (4, z), (6, vx), (8, 0), (0x0A, kind)]
    return ([("copy", base, 0x6E3E, 0x42)]
            + [(base + o, "%04x" % (v & 0xFFFF)) for o, v in fields]
            + [(base + 0x10, "ff%02x" % owner), (base + 0x12, "00000000"),
               (base + 0x2A, "0000"), (base + 0x3A, "0000"),
               (base + 0x3E, "%08x" % (0x704E + 0x3C * slot))])


def no_tile(bank, *cells):
    """Take tiles (and their walk copies) out of a bank."""
    return [(bank + 8 * c, "00000000") for cell in cells
            for c in (cell, cell + 8)]


LEDGER = [(0x6D8A, "0000"), (0x6D8C, "0008"), (0x6D0C, "0005"),
          (0x6D0A, "0005")]
NO_DISC = [(0x6E3E + 0x10, "00")]


def bonus_tile(pos, life):
    """$9aea by hand: an icon on position `pos` with `life` gate calls."""
    pictures = [0x1E41C, 0x1E51C]
    picture = pictures[[0, 1, 0, 1, 1, 0, 1, 0][pos]]
    offset = [0x2F10, 0x2F20, 0x2F30, 0x2F40, 0x39B0, 0x39C0, 0x39D0, 0x39E0]
    return [(0x6E16, "ff"), (0x6E1C, "%08x" % picture),
            (0x6E24, "%04x" % offset[pos]), (0x6E20, "0001d51c"),
            (0x6E36, "%04x" % pos), (0x6E38, "%04x" % life),
            (0x6E3A, "0001"), (0x6E32, "00000000"),
            (0x759E + 8 * pos + 2, "0081"), (0x761E + 8 * pos + 2, "0081")]


def barrier(x, life):
    """$9ab6 by hand: a barrier at x with `life` gate calls."""
    return [(0x6E17, "ff"), (0x6E18, "00004f94"), (0x6E36, "%04x" % x),
            (0x6E38, "%04x" % life), (0x6E20, "00000ee6"),
            (0x6E32, "00000000")]


def stick(steps):
    return ["j %d %02x 00" % (at, bits) for at, bits in steps]


# name: (pokes, script, frames recorded). Heights (the second coordinate) stay
# at 60 or more: below that the projected y is negative and the original reads
# its line table out of bounds, which Unicorn lets run even where a 68000 would
# take an address error.
PROGRAMMES = {
    # Discs both ways, both owners, at every size, off both side walls.
    "fly": (LEDGER + disc(0, 70, 81, 2) + disc(1, 100, 60, 74, kind=-1,
                                                owner=0xFF)
            + disc(2, 150, 90, 30, vx=2) + disc(3, 6, 65, 42, vx=-2,
                                                 owner=0xFF)
            + disc(4, 40, 95, 62, vx=1, kind=-3),
            [], [3, 4, 5, 6, 8, 10, 13, 16, 19, 22, 25, 30, 40]),
    # The far wall with no tile in the way, then the near wall with and
    # without tiles.
    "walls": (LEDGER + no_tile(0x7596, 1, 4, 5, 8) + no_tile(0x7616, 4)
              + disc(0, 10, 81, 76, owner=0xFF) + disc(1, 140, 60, 72,
                                                        owner=0xFF)
              + disc(2, 20, 60, 9, kind=-3) + disc(3, 100, 81, 15, kind=-3)
              + disc(4, 140, 65, 24, kind=-3)
              + disc(5, 154, 60, 77, vx=2, owner=0xFF),
              [], [3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 15, 17, 19, 21, 24]),
    # Far tiles that take the hit: no mark.
    "tiles": (LEDGER + disc(0, 50, 81, 77, owner=0xFF)
              + disc(1, 100, 81, 4, kind=-3),
              [], [3, 4, 12]),
    # Player 1 walks into both side walls.
    "walk": (NO_DISC, stick([(10, 0x04), (120, 0x00), (130, 0x08),
                             (300, 0x00)]),
             list(range(50, 56)) + list(range(230, 280, 4))),
    # ...and pushes against them while moving in depth.
    "depth": (NO_DISC, stick([(10, 0x04), (48, 0x05), (60, 0x06),
                              (75, 0x00)]),
              list(range(48, 66, 3))),
    # A bonus icon appearing, leaving and gone, on each picture.
    "bonus": (NO_DISC + bonus_tile(2, 12),
              [], [1, 2, 4, 6, 8, 12, 14, 16, 19, 21, 23, 26]),
    "bonus5": (NO_DISC + bonus_tile(5, 200), [], [1, 10]),
    # The barrier appearing, animating past its list's end and leaving, with
    # discs on both sides of it.
    "barrier": (LEDGER + disc(0, 30, 81, 20) + disc(1, 90, 81, 60, kind=-1,
                                                     owner=0xFF)
                + barrier(0x40, 45),
                [], [3, 5, 9, 13, 21, 33, 37, 41, 46, 49, 52]),
}
# The programmes whose slots are recorded every iteration.
SLOT_RUNS = ("walls", "walk")


# The status bar's disc counters reach further with eight discs a side.
HUD = [(70, 20, 75, 30), (190, 2, 207, 30)]
BANKS = (0x7596, 0x769E)
MASK = (0x6AE80, 0x6AE80 + 8000)
RESTORE = cf.RESTORE


def backdrop():
    """DECOR03's screen, the seed's opponent's, off the disk image."""
    with open(os.path.join(cf.ROOT, "assets", "disch", "DSC"), "rb") as f:
        dsc = f.read()
    for e in ld._parse_directory(dsc):
        if e["name"].upper() == "DECOR03.DAT":
            off = e["offset"] + (ld.CONTAINER_OFFSET_DELTA
                                 if e["flag"] == 1 else 0)
            return ld.depack_ice(dsc[off:off + e["byte_size"]])[32:]
    sys.exit("capture_effect_frames: no DECOR03.DAT")


def redrawn(oracle, path, tmp):
    """Draw the poked banks afresh, as a round's start does ($121d0), into the
    restore buffer, the floor mask and both screen buffers: the seed's hold the
    tiles and effects it was saved with. A bonus mark is not drawn."""
    with open(path, "rb") as f:
        ram = bytearray(f.read())
    with open(path + ".json") as f:
        meta = json.load(f)
    drawing = bytearray(ram)
    drawing[0x12358:0x1235A] = bytes.fromhex(RTS)
    for at in range(BANKS[0], BANKS[1], 8):
        drawing[at + 3] &= 0x7F
    stopped = path + ".draw"
    with open(stopped, "wb") as f:
        f.write(drawing)
    with open(stopped + ".json", "w") as f:
        json.dump(dict(meta, sha256=cf.sha(drawing), ram=stopped), f)
    record = (bytes(drawing[BANKS[0]:BANKS[1]]) + backdrop()
              + bytes(MASK[1] - MASK[0]))
    out = os.path.join(tmp, "draw.out")
    with open(out + ".in", "wb") as f:
        f.write(record)
    cmd = [oracle, "--seed", stopped, "--call", "0x121d0", out + ".in", out]
    for lo, hi in (BANKS, RESTORE, MASK):
        cmd += ["--call-window", hex(lo), hex(hi)]
    run_ = subprocess.run(cmd, stderr=subprocess.PIPE, text=True)
    with open(out, "rb") as f:
        data = f.read()
    if run_.returncode or len(data) != len(record) + 1 or data[-1]:
        sys.exit("capture_effect_frames: $121d0 failed:\n" + run_.stderr)
    banks = BANKS[1] - BANKS[0]
    picture = data[banks:banks + cf.SCREEN_BYTES]
    ram[RESTORE[0]:RESTORE[1]] = picture
    ram[MASK[0]:MASK[1]] = data[banks + cf.SCREEN_BYTES:-1]
    for buffer in (0x70600, 0x78300):
        ram[buffer:buffer + cf.SCREEN_BYTES] = picture
    with open(path, "wb") as f:
        f.write(ram)
    meta["sha256"] = cf.sha(ram)
    with open(path + ".json", "w") as f:
        json.dump(meta, f)
    return meta["sha256"]


def signed(v):
    return v - 0x10000 if v & 0x8000 else v


def words(mem, lo, at, n=1):
    return [int.from_bytes(mem[at - lo + 2 * i:at - lo + 2 * i + 2], "big")
            for i in range(n)]


def long(mem, lo, at):
    return int.from_bytes(mem[at - lo:at - lo + 4], "big")


def run(oracle, seed, name, script, frames, tmp):
    """The probe lines of one oracle run."""
    path = os.path.join(tmp, name + ".txt")
    with open(path, "w") as f:
        f.write("".join(line + "\n" for line in script))
    out = os.path.join(tmp, name + ".probe")
    cmd = [oracle, "--seed", seed, "--script", path, "--frames",
           str(frames + 4), "--trace", os.devnull, "--probe-out", out]
    for pc, lo, hi in ((PASS_PC,) + PASS, (PROJECT_PC,) + DISCS,
                       (MARK_PC,) + PLAYERS, (NEAR_PC, 0x6D90, 0x6DA0),
                       (cf.PRESENT_PC,) + STATE,
                       (cf.PRESENT_PC,) + cf.SCREENS):
        cmd += ["--probe", hex(pc), hex(lo), hex(hi)]
    done = subprocess.run(cmd, stderr=subprocess.PIPE, text=True)
    if done.returncode:
        sys.exit("capture_effect_frames: %s: oracle failed:\n%s"
                 % (name, done.stderr))
    with open(out) as f:
        for line in f:
            r = json.loads(line)
            r["mem"] = bytes.fromhex(r["mem"])
            yield r
    os.unlink(out)


def marks_of(objects, spawned):
    """The busy $722e slots, each with the world point it was made at."""
    out = []
    for slot in range(6):
        at = 0x722E + 0x28 * slot
        busy = objects[at + 0xA - OBJECTS[0]]
        if not busy:
            continue
        sx, sy, layer = words(objects, OBJECTS[0], at, 3)
        entry = long(objects, OBJECTS[0], at + 0x10)
        count = words(objects, OBJECTS[0], at + 0x14)[0]
        wall, k = next((w, (entry - base) // 14) for base, w in LISTS.items()
                       if 0 <= entry - base <= 5 * 14)
        made = spawned[slot]
        assert (made["sx"], made["sy"], made["layer"], made["wall"]) == (
            sx, sy, layer, wall), (made, sx, sy, layer, wall)
        out.append(dict(made, slot=slot, busy=busy, k=k, count=count))
    return out


def cut(mem, lo, window):
    return mem[window[0] - lo:window[1] - lo]


def heads(discs):
    """The first $1e bytes of every disc record, as hex."""
    return b"".join(discs[0x42 * i:0x42 * i + 0x1E] for i in range(8)).hex()


def blank(index):
    """The indices with the rest of the status bar zeroed."""
    out = bytearray(index)
    for left, top, right, bottom in HUD:
        for y in range(top, bottom + 1):
            out[320 * y + left:320 * y + right + 1] = bytes(right - left + 1)
    return bytes(out)


def record_programme(oracle, seed, name, script, wanted, tmp):
    """[(frame record, screen indices)], strikes, slot records."""
    frames, strikes, slots = [], [], []
    passes, seen, iteration = [], set(), 0
    mem, spawned = {}, [None] * 6
    projected, this_pass = None, {}
    for r in run(oracle, seed, name, script, max(wanted), tmp):
        pc, lo, m, regs = r["pc"], r["lo"], r["mem"], r["regs"]
        if pc == PASS_PC:
            passes = (passes + [(cut(m, lo, DISCS), cut(m, lo, TILES))])[-2:]
            projected = None
        elif pc == PROJECT_PC:
            # A5 is the disc: its world point was written back at $a65e.
            # $a6ba: D4 is -1 unless the pass leaves a mark.
            at = regs[13] - DISCS[0]
            projected = None if regs[4] & 0x8000 else (
                regs[13], [signed(v) for v in words(m, 0, at, 3)])
        elif pc == MARK_PC:
            sx, sy, layer = (regs[i] & 0xFFFF for i in (0, 1, 4))
            wall = LISTS[regs[9]]
            if projected:
                x, height, depth = projected[1]
                slot_of = (projected[0] - DISCS[0]) // 0x42
                this_pass.setdefault(slot_of, {})["mark"] = [wall, layer]
                this_pass[slot_of]["at"] = [x, height, depth]
                projected = None
            else:
                # A player at a side wall: $f6f4 (left, x 0), $fbfa (x $9f).
                x = 0 if signed(sx) < 160 else 0x9F
                height, depth = 0x50, layer
            # $aae8 takes the first free slot.
            free = mem.get("busy", [0] * 6)
            if 0 in free:
                slot = free.index(0)
                free[slot] = 0xFF
                spawned[slot] = {"wall": wall, "x": x, "height": height,
                                 "depth": depth, "layer": layer, "sx": sx,
                                 "sy": sy, "born": iteration}
        elif pc == NEAR_PC:
            slot_of = (regs[13] - DISCS[0]) // 0x42
            this_pass.setdefault(slot_of, {})["near"] = [
                (regs[5] & 0xFFFF) // 8, regs[4] & 0xFFFF]
        elif lo == STATE[0]:
            mem["players"] = cut(m, lo, PLAYERS)
            mem["objects"] = cut(m, lo, OBJECTS)
            mem["tiles"] = cut(m, lo, TILES)
            mem["buffer"] = long(m, lo, 0x6AAC)
        else:
            # The finished frame of an iteration.
            objects, tiles = mem["objects"], mem["tiles"]
            marks = marks_of(objects, spawned)
            mem["busy"] = [objects[0x722E + 0x28 * i + 0xA - OBJECTS[0]]
                           for i in range(6)]
            near = []
            for i in range(4):
                at = 0x770E + 0x14 * i
                live = tiles[at + 0x12 - TILES[0]]
                if live:
                    near.append([i, words(tiles, TILES[0], at)[0],
                                 long(tiles, TILES[0], at + 2),
                                 long(tiles, TILES[0], at + 6), live])
            if name in SLOT_RUNS:
                slots.append({
                    "kind": "slots", "name": name, "iteration": iteration,
                    "marks": [[s["slot"], s["wall"], s["born"], s["busy"],
                               s["k"], s["count"]] for s in marks],
                    "near": near})
            iteration += 1
            due = [n for n in wanted if n not in seen and r["frame"] >= n]
            if due and len(passes) == 2:
                seen.update(due)
                screen = m[mem["buffer"] - lo:][:cf.SCREEN_BYTES]
                index = cf.decode(screen)
                frames.append(({
                    "kind": "frame", "name": "%s_%03d" % (name, due[-1]),
                    "frame": r["frame"],
                    "players": mem["players"].hex(),
                    "state_lo": TILES[0], "state": tiles.hex(),
                    "objects": objects.hex(),
                    "discs_1": heads(passes[-1][0]),
                    "discs_2": heads(passes[-2][0]),
                    "marks": [[s["wall"], s["x"], s["height"], s["depth"],
                               s["layer"], s["sx"], s["sy"],
                               s["busy"], s["k"], s["count"]] for s in marks],
                    "index_sha256": cf.sha(blank(covered(index))),
                }, index))
            elif due:
                seen.update(due)
    return frames, strikes, slots


def strikes_of(oracle, seed, name, script, frames, tmp):
    """One record per pass of a disc that made a mark or a near-wall flash."""
    out, before, made = [], None, {}

    def flush():
        for slot, what in sorted(made.items()):
            at = 0x42 * slot
            out.append({"kind": "strike", "name": name, "slot": slot,
                        "disc": before[0][at:at + 0x42].hex(),
                        "tiles_near": before[1][0x80:0x108].hex(),
                        "tiles_far": before[1][:0x88].hex(),
                        "mark": what.get("mark"), "at": what.get("at"),
                        "near": what.get("near")})

    projected = None
    for r in run(oracle, seed, name, script, frames, tmp):
        pc, lo, m, regs = r["pc"], r["lo"], r["mem"], r["regs"]
        if pc == PASS_PC:
            flush()
            before = (cut(m, lo, DISCS), cut(m, lo, TILES))
            made, projected = {}, None
        elif pc == PROJECT_PC:
            at = regs[13] - DISCS[0]
            projected = None if regs[4] & 0x8000 else (
                at // 0x42, [signed(v) for v in words(m, 0, at, 3)])
        elif pc == MARK_PC and projected:
            entry = made.setdefault(projected[0], {})
            entry["mark"] = [LISTS[regs[9]], regs[4] & 0xFFFF]
            entry["at"] = projected[1]
            projected = None
        elif pc == NEAR_PC:
            entry = made.setdefault((regs[13] - DISCS[0]) // 0x42, {})
            entry["near"] = [(regs[5] & 0xFFFF) // 8, regs[4] & 0xFFFF]
    flush()
    return out


def references(oracle, seed, tmp):
    """The reference frames of frames.ndjson, whole but for the status bar."""
    out = []
    for programme in cf.SCRIPTS:
        wanted = {at: n for n, p, at in cf.FRAMES if p == programme}
        frames, _, _ = record_programme(
            oracle, seed, "ref_" + programme, cf.SCRIPTS[programme],
            sorted(wanted), tmp)
        for record, index in frames:
            at = int(record["name"].rsplit("_", 1)[1])
            record["name"] = "ref_" + wanted[at]
            record["script"] = cf.SCRIPTS[programme]
            out.append((record, index))
    return out


def capture(oracle, seed, tmp):
    frames, strikes, slots = [], [], []
    for name, (pokes, script, wanted) in PROGRAMMES.items():
        path, _ = poked(seed, clean() + IDLE + pokes, tmp, name)
        sha = redrawn(oracle, path, tmp)
        got, _, per_iteration = record_programme(
            oracle, path, name, script, wanted, tmp)
        for record, index in got:
            record["seed_sha256"] = sha
        frames += got
        slots += per_iteration
        strikes += strikes_of(oracle, path, name, script, max(wanted), tmp)
    frames += references(oracle, seed, tmp)
    records = [r for r, _ in frames] + strikes + slots
    return records, {r["name"]: index for r, index in frames}


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", default=os.environ.get(
        "DISCR_SEED", os.path.join(cf.ROOT, "seeds", "match_challenge.seed")))
    ap.add_argument("--oracle",
                    default=os.path.join(cf.ROOT, "oracle", "disc-oracle"))
    ap.add_argument("--out", default=os.path.join(
        cf.ROOT, "tests", "fixtures", "effect_frames.ndjson"))
    ap.add_argument("--dump", default=os.path.join(cf.ROOT, "tmp", "effects"),
                    help="colour indices per frame record (never commit these)")
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    for path in (a.seed, a.oracle):
        if not os.path.exists(path):
            sys.exit("capture_effect_frames: missing %s" % path)
    with tempfile.TemporaryDirectory() as tmp:
        records, pictures = capture(os.path.abspath(a.oracle),
                                    os.path.abspath(a.seed), tmp)
    os.makedirs(a.dump, exist_ok=True)
    for name, index in pictures.items():
        with open(os.path.join(a.dump, name + ".idx"), "wb") as f:
            f.write(index)
    text = "".join(json.dumps(r, separators=(",", ":")) + "\n"
                   for r in records)
    if a.check:
        with open(a.out) as f:
            if f.read() != text:
                sys.exit("capture_effect_frames: %s differs" % a.out)
    else:
        with open(a.out, "w") as f:
            f.write(text)
    kinds = {k: sum(r["kind"] == k for r in records)
             for k in ("frame", "strike", "slots")}
    print("capture_effect_frames: %s: %s, %d bytes" % (a.out, kinds,
                                                       len(text)))


if __name__ == "__main__":
    main()
