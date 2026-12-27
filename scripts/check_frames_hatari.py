#!/usr/bin/env python3
"""Check scripts/capture_frames.py's reference method against Hatari.

Three checks, from a savestate of the challenge match the seed came from:

  memory   From a seed minted here, disc-oracle's two screen buffers equal
           Hatari's at later $9700 hits of the same $6ab4. Only the first
           STRICT frames must agree: the oracle does not model cycle-exact
           main-loop pacing, so longer runs can part.
  picture  With the game paused (key P), a screenshot equals the screen
           buffer shown through the rebuilt per-line palette, pixel for pixel.
  lines    The shown buffer is overwritten with all sixteen indices in every
           16 pixels; the screenshot then gives each line's sixteen colours.

Needs hatari, Xvfb, python-xlib, the disk image and a TOS ROM
(scripts/fetch_assets.sh). Screenshots and dumps stay in --work.

    python3 scripts/check_frames_hatari.py --state tmp/match_challenge.sav
"""
import argparse, json, os, shutil, struct, subprocess, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import capture_frames as cf
import collect
from oracle_timing import ST  # reports/main-loop-pacing.md section 7

# Where Hatari (--zoom 1, no status bar) puts the 320x200 picture, doubled.
LEFT, TOP = 96, 58
# $6ab4 offsets from the minted seed at which the screens are compared.
OFFSETS = (1, 2, 4, 8, 16, 32, 64, 120)
STRICT = 32


def bmp(path):
    with open(path, "rb") as f:
        d = f.read()
    off = struct.unpack_from("<I", d, 10)[0]
    w, h = struct.unpack_from("<ii", d, 18)
    stride = (w * 3 + 3) & ~3

    def px(x, y):
        i = off + (h - 1 - y) * stride + x * 3
        return d[i + 2], d[i + 1], d[i]

    def picture(x, y):
        return px(LEFT + 2 * x, TOP + 2 * y)
    return picture


def rgb(st_colour):
    """An ST colour word as Hatari's ST-mode screenshot writes it."""
    return tuple(((st_colour >> s) & 7) * 34 for s in (8, 4, 0))


def words(st_rgb):
    return "%x%x%x" % tuple(c // 34 for c in st_rgb)


def read(path):
    with open(path, "rb") as f:
        return f.read()


def pause(h):
    h.cmd("hatari-event keydown 25")  # ST scancode of P; $8380 toggles $6c57
    h.wait_frames(4)
    h.cmd("hatari-event keyup 25")
    h.wait_frames(50)


def memory_check(h, state, oracle, w, failures):
    """Mint a seed at $8198, then compare both screen buffers with the oracle's
    at later $9700 hits of the same $6ab4. All breakpoints are armed while the
    emulator is stopped. The load itself needs it running."""
    h.stateload(state)
    h.wait_frames(2)  # the load takes effect on a running emulator
    h.cmd("hatari-stop")
    counter = h.peek_word(0x6AB4)
    if counter < 100:
        raise SystemExit("check_frames_hatari: the savestate did not load "
                         "($6ab4=%d)" % counter)
    base = counter + 20

    def arm(condition, name, commands):
        script = os.path.join(w, name + ".dbg")
        with open(script, "w") as f:
            f.write(commands)
        h.dbg_capture("b %s :once :trace :file %s" % (condition, script))

    dumps = {}
    for off in OFFSETS:
        dumps[off] = os.path.join(w, "at%d.ram" % off)
        if os.path.exists(dumps[off]):
            os.unlink(dumps[off])
        arm("pc = $9700 && ($6ab4).w = %d" % (base + off), "at%d" % off,
            "savebin %s $0 $100000\n" % dumps[off])
    seed = os.path.join(w, "check.seed")
    arm("pc = $8198 && ($6ab4).w = %d" % base, "seed",
        "savebin %s $0 $100000\nr\nm b $fffa19-$fffa22\n" % seed)
    mark = os.path.getsize(h.logpath)
    h.cmd("hatari-cont")
    h.wait_frames(20 + max(OFFSETS) + 40)

    with open(h.logpath, errors="replace") as f:
        f.seek(mark)
        text = f.read()
    text = text[text.index(seed):][:6000]  # the seed script's own output
    regs = {k.upper(): int(v, 16) for k, v in h._REGLINE.findall(text)}
    regs["SR"] = int(h._SR.search(text).group(1), 16)
    regs["PC"] = h.VBL_HANDLER
    mfp = {}
    for line in h._MEMLINE.finditer(text):
        at = int(line.group(1), 16) & 0xFFFFFF
        for k, byte in enumerate(line.group(2).split()):
            mfp[at + k] = int(byte, 16)
    meta = {"registers": regs,
            "mfp": {n: mfp[at] for n, at in (("TACR", 0xFFFA19), ("TBCR", 0xFFFA1B),
                                             ("TADR", 0xFFFA1F), ("TBDR", 0xFFFA21))},
            "sha256": cf.sha(read(seed)), "pc": h.VBL_HANDLER,
            "joystick_6c58": read(seed)[0x6C58]}
    with open(seed + ".json", "w") as f:
        json.dump(meta, f)

    probe = os.path.join(w, "oracle.probe")
    subprocess.run([oracle, *ST, "--seed", seed, "--frames", str(max(OFFSETS) + 8),
                    "--trace", os.devnull, "--probe-out", probe,
                    "--probe", "0x9700", "0x0", "0x80000"], check=True)
    hits = {}
    with open(probe) as f:
        for line in f:
            mem = bytes.fromhex(json.loads(line)["mem"])
            hits.setdefault(cf.word(mem, 0x6AB4), mem)
    os.unlink(probe)

    for off, path in dumps.items():
        ours = hits.get(base + off)
        if ours is None or not os.path.exists(path):
            print("memory: +%-3d not reached" % off)
            if off <= STRICT:
                failures.append("memory: +%d not reached" % off)
            continue
        ram = read(path)
        differ = sum(x != y for x, y in zip(ram[cf.SCREENS[0]:cf.SCREENS[1]],
                                            ours[cf.SCREENS[0]:cf.SCREENS[1]]))
        print("memory: +%-3d %d of 64000 screen bytes differ" % (off, differ))
        if differ and off <= STRICT:
            failures.append("memory: +%d" % off)


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--state", required=True,
                    help="savestate of the match; copied, never written")
    ap.add_argument("--oracle", default=os.path.join(cf.ROOT, "oracle",
                                                     "disc-oracle"))
    ap.add_argument("--disk", default=collect.DEF_DISK)
    ap.add_argument("--tos", default=collect.DEF_TOS)
    ap.add_argument("--work", default=os.path.join(cf.ROOT, "tmp", "frames-hatari"))
    a = ap.parse_args()
    w = os.path.abspath(a.work)
    os.makedirs(w, exist_ok=True)
    state = os.path.join(w, "match.sav")
    disk = os.path.join(w, "disc.st")
    shutil.copyfile(a.state, state)
    shutil.copyfile(a.disk, disk)
    failures = []

    h = collect.Hatari(disk=disk, tos=a.tos, logpath=os.path.join(w, "hatari.log"),
                       shotdir=os.path.join(w, "shots"))
    with h.start():
        h.cmd("hatari-option --frameskips 0")

        memory_check(h, state, a.oracle, w, failures)

        # picture and lines: a fresh load, paused so the screen holds still.
        h.stateload(state)
        h.wait_frames(40)
        pause(h)
        ram_path = os.path.join(w, "paused.ram")
        h.dump(ram_path, 0, 0x100000)
        h.screen("paused.bmp")
        ram = read(ram_path)
        shown = int.from_bytes(ram[0x6AB0:0x6AB4], "big")
        table = [cf.word(ram, 0x156FC + 2 * i) for i in range(16)]
        lines = cf.palette_lines(table, cf.word(ram, 0x6C54))
        idx = cf.decode(ram[shown:shown + cf.SCREEN_BYTES])
        px = bmp(os.path.join(w, "shots", "paused.bmp"))
        bad = [(x, y) for y in range(200) for x in range(320)
               if px(x, y) != rgb(lines[y][idx[y * 320 + x]])]
        print("picture: %d of 64000 pixels differ" % len(bad))
        if bad:
            failures.append("picture: first at %s" % (bad[0],))

        stripes = os.path.join(w, "stripes.bin")
        group = b"".join(
            sum(((x >> p) & 1) << (15 - x) for x in range(16)).to_bytes(2, "big")
            for p in range(4))
        with open(stripes, "wb") as f:
            f.write(group * (cf.SCREEN_BYTES // 8))
        h.dbg_capture("loadbin %s $%x" % (stripes, shown))
        h.wait_frames(20)
        h.screen("stripes.bmp")
        px = bmp(os.path.join(w, "shots", "stripes.bmp"))
        off = []
        for y in range(200):
            for x in range(320):
                if px(x, y) != rgb(lines[y][x % 16]):
                    off.append((x, y))
        print("lines: %d of 64000 striped pixels differ from the rebuilt palette"
              % len(off))
        for x, y in off:
            print("lines:   line %d x %d index %d: %s, rebuilt %s"
                  % (y, x, x % 16, words(px(x, y)), words(rgb(lines[y][x % 16]))))
        # Known: Timer B's last write, colour 15, lands a few pixels into line
        # 40. Anything else is a failure.
        if any(y != cf.SPLIT_1 or x % 16 != 15 or x >= 32 for x, y in off):
            failures.append("lines: differences outside line 40's first pixels")

    if failures:
        sys.exit("check_frames_hatari: " + "; ".join(failures))
    print("check_frames_hatari: ok")


if __name__ == "__main__":
    main()
