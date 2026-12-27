#!/usr/bin/env python3
"""Record the original's discs, wall marks, bonus icons and barrier.

The seeds are poked (discs placed near walls, players walked into the sides, a
bonus icon or a barrier put up) and nothing in the program is patched: every
frame is the original's whole picture. See
tests/fixtures/effect_frames.provenance.md.

Writes tests/fixtures/effect_frames.ndjson and, for the overlap programmes,
tests/fixtures/overlap_frames.ndjson (frame records only). Three kinds:

  frame  the state at $9700 (players, tiles, and $6e00..$7340: bonus, discs,
         trails, wall marks), the first $1e bytes of each disc record as the
         last two passes found it ($a4ea), the world point of every wall mark,
         the tile banks of the iteration before, the status display's values,
         the order of the sorted draw list ($9e74) and the SHA-256 of the
         colour indices of the whole finished frame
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
import oracle_palette as op
from capture_tile_frames import RTS, poked
from oracle_timing import LEGACY  # reports/main-loop-pacing.md section 7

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
# `jsr (A0)` of the sorted list's loop ($9d9c): A0 the draw routine, A5 the
# object. One hit per entry drawn, farthest first.
SORTED_PC = 0x9E74
ROUTINES = {0xAA98: "disc", 0x12438: "barrier",
            0x12D30: "p1", 0x130DA: "p1", 0x1334A: "p1", 0x138E4: "p1",
            0x14072: "p2", 0x141F6: "p2", 0x14324: "p2", 0x1455C: "p2"}
# The players' routines by what they draw (the long at $6cce / $6d4e).
HOOKS = {0x12D30: "stand", 0x14072: "stand",
         0x130DA: "silhouette", 0x141F6: "silhouette",
         0x1334A: "behind", 0x14324: "behind",
         0x138E4: "front", 0x1455C: "front"}
# The animation list a mark plays says which wall it is on.
LISTS = {0x4F00: "side", 0x4EB6: "far", 0x4F4A: "near"}
# $a472: the screen offset of the near wall's flash, by cell.
NEAR_OFFSETS = 0xA472

# The far wall's flash slots, the screen offset of a wall tile by cell ($9f3a,
# the low word of a long) and the two lists a flash plays ($5088).
FLASH_SLOTS, WALL_OFFSETS, FLASH_LISTS = 0x769E, 0x9F3A, 0x5088


def far_flashes(ram, tiles):
    """[slot, cell, age] of each busy $769e slot, from the tile window."""
    word = lambda at: int.from_bytes(ram[at:at + 2], "big")
    offsets = [word(WALL_OFFSETS + 4 * cell + 2) for cell in range(9)]
    bases = [int.from_bytes(ram[FLASH_LISTS + 4 * t:][:4], "big")
             for t in (1, 2)]
    out = []
    for i in range(4):
        at = FLASH_SLOTS + 0x10 * i - TILES[0]
        live = tiles[at + 0xC]
        if not live:
            continue
        entry = int.from_bytes(tiles[at + 8:at + 12], "big")
        if live == 0xFF:
            age, = [(entry - base) // 4 - 1 for base in bases
                    if 0 < entry - base <= 16]
        else:
            age = {2: 4, 1: 5}[live]
        cell = offsets.index(int.from_bytes(tiles[at + 14:at + 16], "big"))
        out.append([i, cell, age])
    return out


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
    # Discs off the right wall at the front, where the wall is past screen x
    # 300: $12b2a (marks with a layer) has no right bound.
    "rightwall": (LEDGER + disc(0, 154, 70, 1, vx=2)
                  + disc(1, 154, 100, 3, vx=2)
                  + disc(2, 154, 84, 5, vx=2, owner=0xFF),
                  [], [3, 4, 5, 6, 8, 10, 13]),
    # ...and pushes against them while moving in depth.
    "depth": (NO_DISC, stick([(10, 0x04), (48, 0x05), (60, 0x06),
                              (75, 0x00)]),
              list(range(48, 66, 3))),
    # A bonus icon appearing, leaving and gone, on each picture.
    "bonus": (NO_DISC + bonus_tile(2, 12),
              [], [1, 2, 4, 6, 8, 12, 14, 16, 19, 21, 23, 26]),
    "bonus5": (NO_DISC + bonus_tile(5, 200), [], [1, 10]),
    # Training's first stage: the gate puts a target mark out by itself
    # ($9d8a, code 10), with nothing else showing.
    "target": (NO_DISC + [(0x6CA0, "01"), (0x6C9E, "0000"), (0x6E16, "0000"),
                          (0x6E38, "0000"), (0x6E3A, "0000"),
                          (0x6E3C, "0000")],
               [], [2, 4, 6, 9, 12]),
    # The barrier appearing, animating past its list's end and leaving, with
    # discs on both sides of it.
    "barrier": (LEDGER + disc(0, 30, 81, 20) + disc(1, 90, 81, 60, kind=-1,
                                                     owner=0xFF)
                + barrier(0x40, 45),
                [], [3, 5, 9, 13, 21, 33, 37, 41, 46, 49, 52]),
}
# Pictures put on top of one another (tasks.md 6.1), written to their own
# fixture. Player 1 stands at x 117, depth 18, player 2 at x 90, depth 54, on
# the seed.
P1_X, P2_X = 106, 80
OVERLAPS = {
    # A disc behind a player, one in front and one at the player's depth.
    "over_p1": (LEDGER + disc(0, P1_X, 81, 24) + disc(1, P1_X - 8, 75, 12)
                + disc(2, P1_X + 8, 85, 17),
                [], [3, 4, 5, 6, 7, 8]),
    "over_p2": (LEDGER + disc(0, P2_X, 81, 60) + disc(1, P2_X - 8, 75, 46)
                + disc(2, P2_X + 8, 85, 53),
                [], [3, 4, 5, 6, 7, 8]),
    # Player 2 behind the barrier, then player 1 in front of it: the barrier
    # across from each, discs on either side of its depth.
    # (A disc at 70 or more would knock the barrier out.)
    "over_barrier": (LEDGER + barrier(0x50, 200) + disc(0, 70, 66, 30)
                     + disc(1, 72, 62, 48) + disc(2, 86, 68, 39),
                     [], [3, 4, 5, 6, 8, 10]),
    "over_barrier_p1": (LEDGER + barrier(0x70, 200) + disc(0, 110, 66, 30),
                        [], [3, 5, 8]),
    # Discs staying over the mark they left on a side wall.
    "over_mark": (LEDGER + disc(0, 1, 81, 40, vx=-2) + disc(1, 152, 70, 20,
                                                            vx=2,
                                                            owner=0xFF)
                  + disc(2, 3, 76, 34),
                  [], [3, 4, 5, 6, 8, 9, 12]),
    # The bonus icon on the far wall with player 2 and discs before it.
    "over_icon": (LEDGER + bonus_tile(2, 200) + disc(0, 90, 70, 66)
                  + disc(1, 104, 64, 72),
                  [], [3, 4, 6, 8, 12, 16]),
    # The near wall's flash over player 1 and a disc.
    "over_near": (LEDGER + disc(0, P1_X, 81, 9, kind=-3)
                  + disc(1, P1_X - 8, 75, 14, kind=1),
                  [], [3, 4, 5, 6, 7, 8, 9]),
}
# The programmes whose slots are recorded every iteration.
SLOT_RUNS = ("walls", "walk")


BANKS = (0x7596, 0x769E)
STATUS_BYTES = 160 * 40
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
    tiles and effects it was saved with. A bonus mark is not drawn. The lines
    of the status display (0..39) stay the seed's, labels and names."""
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
    cmd = [oracle, *LEGACY, "--seed", stopped, "--call", "0x121d0", out + ".in", out]
    for lo, hi in (BANKS, RESTORE, MASK):
        cmd += ["--call-window", hex(lo), hex(hi)]
    run_ = subprocess.run(cmd, stderr=subprocess.PIPE, text=True)
    with open(out, "rb") as f:
        data = f.read()
    if run_.returncode or len(data) != len(record) + 1 or data[-1]:
        sys.exit("capture_effect_frames: $121d0 failed:\n" + run_.stderr)
    banks = BANKS[1] - BANKS[0]
    picture = data[banks:banks + cf.SCREEN_BYTES]
    ram[MASK[0]:MASK[1]] = data[banks + cf.SCREEN_BYTES:-1]
    for buffer in (RESTORE[0], 0x70600, 0x78300):
        ram[buffer + STATUS_BYTES:buffer + cf.SCREEN_BYTES] = \
            picture[STATUS_BYTES:]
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
    """The probe lines of one oracle run; each finished frame's line also
    holds the run's video frames' colours (`palettes`)."""
    path = os.path.join(tmp, name + ".txt")
    with open(path, "w") as f:
        f.write("".join(line + "\n" for line in script))
    out = os.path.join(tmp, name + ".probe")
    cmd = [oracle, *LEGACY, "--seed", seed, "--script", path, "--frames",
           str(frames + 4), "--trace", os.devnull, "--probe-out", out,
           "--palette-out", out + ".pal"]
    for pc, lo, hi in ((PASS_PC,) + PASS, (PROJECT_PC,) + DISCS,
                       (MARK_PC,) + PLAYERS, (NEAR_PC, 0x6D90, 0x6DA0),
                       (cf.PRESENT_PC,) + STATE,
                       (cf.PRESENT_PC,) + cf.SCREENS,
                       (cf.TIMER_PC,) + cf.CLOCK,
                       (SORTED_PC,) + PLAYERS):
        cmd += ["--probe", hex(pc), hex(lo), hex(hi)]
    done = subprocess.run(cmd, stderr=subprocess.PIPE, text=True)
    if done.returncode:
        sys.exit("capture_effect_frames: %s: oracle failed:\n%s"
                 % (name, done.stderr))
    palettes = op.load(out + ".pal")
    with open(out) as f:
        for line in f:
            r = json.loads(line)
            r["mem"] = bytes.fromhex(r["mem"])
            if r["pc"] == cf.PRESENT_PC:
                r["palettes"] = palettes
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


def record_programme(oracle, seed, name, script, wanted, tmp):
    """[(frame record, screen indices)], strikes, slot records."""
    frames, strikes, slots = [], [], []
    passes, seen, iteration = [], set(), 0
    mem, spawned = {}, [None] * 6
    projected, this_pass = None, {}
    with open(seed, "rb") as f:
        ram = f.read()
    previous, clock, order = ram[BANKS[0]:BANKS[1]], None, []
    bodies = [["stand", 0], ["stand", 0]]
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
            free = mem.setdefault("busy", [0] * 6)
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
        elif pc == cf.TIMER_PC:
            clock = m
        elif pc == SORTED_PC:
            what = ROUTINES[regs[8]]
            if what == "disc":
                what = "d%d" % ((regs[13] - DISCS[0]) // 0x42)
            elif what in ("p1", "p2"):
                who = int(what[1]) - 1
                # $6cd2 / $6d52, before the routine steps it.
                bodies[who] = [HOOKS[regs[8]], signed(words(
                    m, lo, 0x6CD2 + 0x80 * who)[0])]
            order.append(what)
        elif lo == STATE[0]:
            mem["state"] = m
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
                record = {
                    "kind": "frame", "name": "%s_%03d" % (name, due[-1]),
                    "frame": r["frame"],
                    "players": mem["players"].hex(),
                    "state_lo": TILES[0], "state": tiles.hex(),
                    "objects": objects.hex(),
                    "status": cf.status_of(ram, mem["state"], clock),
                    "order": order,
                    "discs_1": heads(passes[-1][0]),
                    "discs_2": heads(passes[-2][0]),
                    "marks": [[s["wall"], s["x"], s["height"], s["depth"],
                               s["layer"], s["sx"], s["sy"],
                               s["busy"], s["k"], s["count"]] for s in marks],
                    "index_sha256": cf.sha(index),
                    "palette_sha256": op.sha(op.shown(r["palettes"],
                                                      r["frame"])),
                }
                if any(hook != "stand" for hook, _ in bodies):
                    record["bodies"] = [list(b) for b in bodies]
                # The iteration before's banks, where they differ.
                if previous != tiles[BANKS[0] - TILES[0]:BANKS[1] - TILES[0]]:
                    record["banks_prev"] = previous.hex()
                frames.append((record, index))
            elif due:
                seen.update(due)
            previous = tiles[BANKS[0] - TILES[0]:BANKS[1] - TILES[0]]
            order = []
            bodies = [["stand", 0], ["stand", 0]]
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
    """The reference frames of frames.ndjson, whole."""
    out = []
    for programme in cf.SCRIPTS:
        # The end of the match is capture_frames.py's own fixture.
        wanted = {at: n for n, p, at in cf.FRAMES
                  if p == programme and not n.startswith("end_")}
        frames, _, _ = record_programme(
            oracle, seed, "ref_" + programme, cf.SCRIPTS[programme],
            sorted(wanted), tmp)
        for record, index in frames:
            at = int(record["name"].rsplit("_", 1)[1])
            record["name"] = "ref_" + wanted[at]
            record["script"] = cf.SCRIPTS[programme]
            out.append((record, index))
    return out


def capture(oracle, seed, tmp, programmes, natural=True):
    frames, strikes, slots = [], [], []
    for name, (pokes, script, wanted) in programmes.items():
        path, _ = poked(seed, clean() + IDLE + pokes, tmp, name)
        sha = redrawn(oracle, path, tmp)
        got, _, per_iteration = record_programme(
            oracle, path, name, script, wanted, tmp)
        for record, index in got:
            record["seed_sha256"] = sha
        frames += got
        slots += per_iteration
        if natural:
            strikes += strikes_of(oracle, path, name, script, max(wanted),
                                  tmp)
    if natural:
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
    ap.add_argument("--overlap-out", default=os.path.join(
        cf.ROOT, "tests", "fixtures", "overlap_frames.ndjson"))
    ap.add_argument("--dump", default=os.path.join(cf.ROOT, "tmp", "effects"),
                    help="colour indices per frame record (never commit these)")
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    for path in (a.seed, a.oracle):
        if not os.path.exists(path):
            sys.exit("capture_effect_frames: missing %s" % path)
    with tempfile.TemporaryDirectory() as tmp:
        oracle, seed = os.path.abspath(a.oracle), os.path.abspath(a.seed)
        records, pictures = capture(oracle, seed, tmp, PROGRAMMES)
        over, more = capture(oracle, seed, tmp, OVERLAPS, natural=False)
    pictures.update(more)
    os.makedirs(a.dump, exist_ok=True)
    for name, index in pictures.items():
        with open(os.path.join(a.dump, name + ".idx"), "wb") as f:
            f.write(index)
    over = [r for r in over if r["kind"] == "frame"]
    for path, got in ((a.out, records), (a.overlap_out, over)):
        text = "".join(json.dumps(r, separators=(",", ":")) + "\n"
                       for r in got)
        if a.check:
            with open(path) as f:
                if f.read() != text:
                    sys.exit("capture_effect_frames: %s differs" % path)
        else:
            with open(path, "w") as f:
                f.write(text)
        kinds = {k: sum(r["kind"] == k for r in got)
                 for k in ("frame", "strike", "slots")}
        print("capture_effect_frames: %s: %s, %d bytes" % (path, kinds,
                                                           len(text)))


if __name__ == "__main__":
    main()
