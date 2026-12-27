#!/usr/bin/env python3
"""Record the original's projection and player blits for disc-app's renderer.

Runs disc-oracle from the seed with a few input programmes and probes

  $a6b2   a disc's screen position, just after the projection
  $12d9a  player 1's, before its shadow and picture ($140d8: player 2)
  $12da6  player 1's picture's top left corner ($140e4: player 2)
  $9700   the finished frame

and writes three kinds of record to tests/fixtures/players.ndjson:

  proj   world (x, height, depth) -> screen (sx, sy), one per distinct input
  blit   where a player's picture was put, and its frame block's fields
  frame  the player and tile state at $9700, the rectangles each player's
         picture and shadow lie in, and the SHA-256 of the screen's colour
         indices inside them. No pixel is written.

The "frame" records come from a seed in which discs and hit effects are not
drawn, so that
a rectangle holds only backdrop, tiles, shadow and player. For the eight
reference frames of frames.ndjson the seed is unpatched: "covered" lists the
pixels inside the rectangles that the discs painted over, found as those that
differ between the two runs (same state); they are left out of the hash. In
every frame record "covered" also lists the pixels of a bonus icon ($1490c,
from its mask): the icon's routine cannot be patched away.

    python3 scripts/capture_players.py            # regenerate the fixture
    python3 scripts/capture_players.py --check    # compare, write nothing
"""
import argparse, json, os, subprocess, sys, tempfile

sys.dont_write_bytecode = True
import capture_frames as cf
from capture_tile_frames import poked

RTS = "4e75"
# $aa98 draws a disc, $12438 the mid-court barrier; $ab98, $ab42, $ab64 and
# $a484 draw the effects of hits.
# None of them draws a player. ($9c36 cannot be left out: the run then reaches
# a disk access.)
NO_DISCS = [(at, RTS)
            for at in (0xAA98, 0x12438, 0xAB98, 0xAB42, 0xAB64, 0xA484)]
# The four slots of a wall tile's hit flash, 16 bytes each, +$c set while live.
FLASH_SLOTS = 0x769E

PLAYERS = (0x6CA0, 0x6D90)
TILES = (0x7596, 0x77DE)

# Input programmes in the oracle's script format: name -> (frames, script).
# Joystick bits: 1 up, 2 down, 4 left, 8 right, $80 fire.
def stick(steps):
    """[(first frame, port 1 byte)] as script lines."""
    return ["j %d %02x 00" % (at, bits) for at, bits in steps]


PROGRAMMES = {
    "idle": (900, []),
    "play": (300, cf.SCRIPTS["play"]),
    "walk": (700, stick([
        (10, 0x04), (60, 0x00), (80, 0x08), (170, 0x00), (190, 0x01),
        (215, 0x00), (230, 0x02), (260, 0x00), (280, 0x84), (290, 0x00),
        (330, 0x88), (340, 0x00), (380, 0x81), (390, 0x00), (430, 0x04),
        (470, 0x05), (490, 0x06), (520, 0x09), (540, 0x0A), (570, 0x00),
        (600, 0x82), (610, 0x00), (650, 0x08), (670, 0x04),
        (680, 0x00)])),
}
# Every how many frames a "frame" record is taken.
EVERY = 23

PROBES = [
    (0xA6B2, (0x6E3E, 0x704E)),
    (0x12D9A, PLAYERS), (0x12DA6, PLAYERS),
    (0x140D8, PLAYERS), (0x140E4, PLAYERS),
    (cf.PRESENT_PC, PLAYERS), (cf.PRESENT_PC, TILES),
    (cf.PRESENT_PC, (0x6A00, 0x6B00)),
]
# $1490c's row loop, which paints a bonus icon on the far wall (group 5's).
ICON = (0x14940, (0x6E20, 0x6E30))
# The normal draw hooks in $6cce and $6d4e.
HOOKS = (0x12D30, 0x14072)
# A player record's fields, as offsets from PLAYERS[0]: player 2's are $80 on.
# x, height, depth, visibility, pixel pointer, rows, x and y offset, width and
# plane bytes, draw hook.
P = {"x": (0x6CA2, 2), "y": (0x6CA4, 2), "z": (0x6CA6, 2),
     "hidden": (0x6CAB, 1), "cb4": (0x6CB4, 1), "cb5": (0x6CB5, 1),
     "dx": (0x6CB6, 2), "dy": (0x6CB8, 2), "hook": (0x6CCE, 4),
     "h": (0x6CD6, 2), "ptr": (0x6CE4, 4)}


def field(mem, who, name):
    at, size = P[name]
    at += 0x80 * who - PLAYERS[0]
    return int.from_bytes(mem[at:at + size], "big")


def signed(v):
    return v - 0x10000 if v & 0x8000 else v


def run(oracle, seed, name, frames, script, probes, tmp):
    """The probe lines of one oracle run."""
    path = os.path.join(tmp, name + ".txt")
    with open(path, "w") as f:
        f.write("".join(line + "\n" for line in script))
    out = os.path.join(tmp, name + ".probe")
    cmd = [oracle, "--seed", seed, "--script", path, "--frames",
           str(frames + 4), "--trace", os.devnull, "--probe-out", out]
    for pc, (lo, hi) in probes:
        cmd += ["--probe", hex(pc), hex(lo), hex(hi)]
    done = subprocess.run(cmd, stderr=subprocess.PIPE, text=True)
    if done.returncode:
        sys.exit("capture_players: oracle failed:\n" + done.stderr)
    with open(out) as f:
        for line in f:
            r = json.loads(line)
            r["mem"] = bytes.fromhex(r["mem"])
            yield r
    os.unlink(out)


def projections(oracle, seed, tmp):
    """(proj records, blit records), one per distinct input."""
    proj, blit = {}, {}
    for name, (frames, script) in PROGRAMMES.items():
        for r in run(oracle, seed, name, frames, script, PROBES[:5], tmp):
            pc, regs, mem = r["pc"], r["regs"], r["mem"]
            sx, sy = signed(regs[0] & 0xFFFF), signed(regs[1] & 0xFFFF)
            if pc == 0xA6B2:
                at = regs[13] - r["lo"]
                x, y, z = (signed(int.from_bytes(mem[at + i:at + i + 2], "big"))
                           for i in (0, 2, 4))
                proj.setdefault(("disc", x, y, z), (sx, sy))
                continue
            who = 0 if pc in (0x12D9A, 0x12DA6) else 1
            x, y, z = (field(mem, who, k) for k in "xyz")
            if pc in (0x12D9A, 0x140D8):
                proj.setdefault(("p%d" % (who + 1), x, y, z), (sx, sy))
                continue
            block = tuple(field(mem, who, k)
                          for k in ("ptr", "h", "dx", "dy", "cb4", "cb5"))
            blit.setdefault(("p%d" % (who + 1), x, z) + block, (sx, sy))
    return ([{"kind": "proj", "of": k[0], "x": k[1], "y": k[2], "z": k[3],
              "sx": v[0], "sy": v[1]} for k, v in sorted(proj.items())],
            [{"kind": "blit", "of": k[0], "x": k[1], "z": k[2], "ptr": k[3],
              "h": k[4], "dx": signed(k[5]), "dy": signed(k[6]), "cb4": k[7],
              "cb5": k[8], "left": v[0], "top": v[1]}
             for k, v in sorted(blit.items())])


def icon_pixels(ram, offset, mask):
    """The screen pixels $1490c paints a bonus icon on: 16 rows of two mask
    words from `mask`, at screen offset `offset`."""
    left, top = offset % 160 * 2, offset // 160
    return {320 * (top + i // 2) + left + 16 * (i % 2) + bit
            for i in range(32) for bit in range(16)
            if int.from_bytes(ram[mask + 2 * i:mask + 2 * i + 2], "big")
            & 0x8000 >> bit}


def frames_of(oracle, seed, name, frames, script, wanted, tmp):
    """{n: (frame, players, tiles, indices, feet, icon)} for the first $9700 hit
    at or after each frame n of `wanted`. feet holds each player's (sx, sy),
    icon the pixels of a bonus icon."""
    with open(seed, "rb") as f:
        ram = f.read()
    out, players, tiles, feet, icon = {}, None, None, [None, None], None
    for r in run(oracle, seed, name, frames, script,
                 [PROBES[1], PROBES[3]] + PROBES[5:]
                 + [(cf.PRESENT_PC, cf.SCREENS), ICON], tmp):
        pc, lo, mem = r["pc"], r["lo"], r["mem"]
        if pc == ICON[0]:
            # Once a row; the first hit holds the mask's start in A3.
            if icon is None:
                icon = icon_pixels(ram, int.from_bytes(mem[4:6], "big"),
                                   r["regs"][11])
        elif pc != cf.PRESENT_PC:
            feet[0 if pc == 0x12D9A else 1] = tuple(
                signed(r["regs"][i] & 0xFFFF) for i in (0, 1))
        elif lo == PLAYERS[0]:
            players = mem
        elif lo == TILES[0]:
            tiles = mem
        elif lo == 0x6A00:
            buffer = int.from_bytes(mem[0xAC:0xB0], "big")
        else:
            due = [n for n in wanted if n not in out and r["frame"] >= n]
            if due:
                screen = mem[buffer - lo:buffer - lo + cf.SCREEN_BYTES]
                for n in due:
                    out[n] = (r["frame"], players, tiles, cf.decode(screen),
                              list(feet), icon or set())
            feet, icon = [None, None], None
    missing = [n for n in wanted if n not in out]
    if missing:
        sys.exit("capture_players: %s: frames not reached: %s" % (name, missing))
    return out


def rects(players, feet):
    """[left, top, width, height] of every drawn player's shadow and picture."""
    out = []
    for who in (0, 1):
        if feet[who] is None or field(players, who, "hidden") == 0:
            continue
        sx, sy = feet[who]
        dx, dy = (signed(field(players, who, k)) for k in ("dx", "dy"))
        cb4 = field(players, who, "cb4")
        # The two hooks read the width byte differently.
        width = ((32 if cb4 == 0 else 48 if cb4 < 128 else 16) if who == 0
                 else 16 if cb4 == 0 else 32)
        out.append([max(sx + dx - 4, 0), sy - 1, 48, 3] if who == 0
                   else [sx + dx - 2, sy, 32, 1])
        out.append([sx + dx, sy + dy, width, field(players, who, "h")])
    return out


def inside(rect_list):
    """The screen offsets in the rectangles, each once, in reading order."""
    out = set()
    for left, top, width, height in rect_list:
        for y in range(max(top, 0), min(top + height, 200)):
            out.update(range(320 * y + max(left, 0),
                             320 * y + min(left + width, 320)))
    return sorted(out)


def frame_record(name, n, shot, covered, script):
    frame, players, tiles, indices, feet, icon = shot
    boxes = rects(players, feet)
    covered = sorted(set(covered) | icon.intersection(inside(boxes)))
    skip = set(covered)
    return {
        "kind": "frame", "name": name, "frame": frame, "script": script,
        "players_lo": PLAYERS[0], "players": players.hex(),
        "state_lo": TILES[0], "state": tiles.hex(),
        "rects": boxes, "covered": covered,
        "sha256": cf.sha(bytes(indices[i] for i in inside(boxes)
                               if i not in skip)),
    }


def drawn_from(shot):
    """What a frame's players and floor are drawn from."""
    _, players, tiles, _, feet, _ = shot
    return ([field(players, w, k) for w in (0, 1) for k in P], feet,
            tiles[:0x7696 - TILES[0]], tiles[0x775E - TILES[0]:])


def seed_shot(seed):
    """The seed's own displayed frame, ($6ab0), in the shape of frames_of's.
    No routine runs, so the players' projected points are looked up here, in
    the seed's tables, as $a668-$a6ae does it for points on the court."""
    with open(seed, "rb") as f:
        ram = f.read()
    word = lambda at: int.from_bytes(ram[at:at + 2], "big")
    feet = []
    players = ram[PLAYERS[0]:PLAYERS[1]]
    for who in (0, 1):
        x, height, depth = (field(players, who, k) for k in "xyz")
        row = word(0x7ABE + 2 * depth)
        sx = (160 - ram[0x59952 + row + 79 - x] if x < 80
              else 160 + ram[0x59952 + row + x - 80])
        feet.append((sx, ram[0x5B252 + word(0x7B5E + 2 * depth) + height - 60]))
    buffer = word(0x6AB0) << 16 | word(0x6AB2)
    return (0, players, ram[TILES[0]:TILES[1]],
            cf.decode(ram[buffer:buffer + cf.SCREEN_BYTES]), feet, set())


def capture(oracle, seed, tmp):
    proj, blit = projections(oracle, seed, tmp)
    records = proj + blit
    nodiscs, _ = poked(seed, NO_DISCS, tmp, "nodiscs")
    skipped, pictures, parted = {"hook": 0, "flash": 0}, {}, []

    for name, (length, script) in PROGRAMMES.items():
        wanted = list(range(1, length, EVERY))
        shots = frames_of(oracle, nodiscs, name, length, script, wanted, tmp)
        for n in wanted:
            players = shots[n][1]
            # A struck or falling player is drawn by another hook.
            if any(field(players, w, "hook") != HOOKS[w] for w in (0, 1)):
                skipped["hook"] += 1
                continue
            # A wall tile's flash is not in the state disc-app draws from.
            if any(shots[n][2][FLASH_SLOTS - TILES[0] + 16 * i + 12]
                   for i in range(4)):
                skipped["flash"] += 1
                continue
            label = "%s_%03d" % (name, n)
            records.append(frame_record(label, n, shots[n], [], script))
            pictures[label] = shots[n][3]

    shot = seed_shot(seed)
    records.append(frame_record("ref_seed", 0, shot, [], []))
    pictures["ref_seed"] = shot[3]

    for programme in cf.SCRIPTS:
        wanted = [at for _, p, at in cf.FRAMES if p == programme]
        length, script = max(wanted), cf.SCRIPTS[programme]
        real = frames_of(oracle, seed, programme, length, script, wanted, tmp)
        bare = frames_of(oracle, nodiscs, programme, length, script, wanted,
                         tmp)
        for name, p, at in cf.FRAMES:
            if p != programme:
                continue
            boxes = rects(real[at][1], real[at][4])
            # Without the disc drawing the loop runs faster, and in time the
            # two runs part: then nothing can be attributed to the discs.
            covered = []
            if drawn_from(real[at]) == drawn_from(bare[at]):
                covered = [i for i in inside(boxes)
                           if real[at][3][i] != bare[at][3][i]]
            else:
                parted.append(name)
            records.append(frame_record("ref_" + name, at, real[at], covered,
                                        script))
            pictures["ref_" + name] = real[at][3]
    return records, pictures, skipped, parted


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", default=os.environ.get(
        "DISCR_SEED", os.path.join(cf.ROOT, "seeds", "match_challenge.seed")))
    ap.add_argument("--oracle",
                    default=os.path.join(cf.ROOT, "oracle", "disc-oracle"))
    ap.add_argument("--out", default=os.path.join(cf.ROOT, "tests", "fixtures",
                                                  "players.ndjson"))
    ap.add_argument("--dump", default=os.path.join(cf.ROOT, "tmp", "players"),
                    help="colour indices per frame record (never commit these)")
    ap.add_argument("--check", action="store_true",
                    help="compare with --out instead of writing it")
    a = ap.parse_args()
    for path in (a.seed, a.oracle):
        if not os.path.exists(path):
            sys.exit("capture_players: missing %s" % path)
    with tempfile.TemporaryDirectory() as tmp:
        records, pictures, skipped, parted = capture(
            os.path.abspath(a.oracle), os.path.abspath(a.seed), tmp)
    os.makedirs(a.dump, exist_ok=True)
    for name, indices in pictures.items():
        with open(os.path.join(a.dump, name + ".idx"), "wb") as f:
            f.write(indices)
    text = "".join(json.dumps(r, separators=(",", ":")) + "\n"
                   for r in records)
    if a.check:
        with open(a.out) as f:
            if f.read() != text:
                sys.exit("capture_players: %s differs" % a.out)
    else:
        with open(a.out, "w") as f:
            f.write(text)
    kinds = {k: sum(r["kind"] == k for r in records)
             for k in ("proj", "blit", "frame")}
    print("capture_players: %s: %s, frames skipped %s, %d bytes" % (a.out, kinds, skipped, len(text)))
    print("  runs parted (no disc pixels attributed): %s" % parted)
    for r in records:
        if r["kind"] == "frame" and r["name"].startswith("ref_"):
            print("  %s: %d pixels covered" % (r["name"],
                                                       len(r["covered"])))


if __name__ == "__main__":
    main()
