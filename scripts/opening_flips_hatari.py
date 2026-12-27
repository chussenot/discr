#!/usr/bin/env python3
"""How long each frame of the opening stays on screen (match-hud-and-screens 4.2).

screens_opening.ndjson times the VBLs between two instructions that follow both
of a frame's decodes ($2d50, $2e32).  That is not the time a frame is shown, and
it has no value for title frame 0, whose second turn of the loop is far longer
than any other.  This records the VBL of every screen flip instead: the copy of
the palette that follows the wait for the VBL, at $2cfa in the logo loop and
$2df6 in the title loop, with d0 the frame just shown.

    python3 scripts/opening_flips_hatari.py --work DIR

The video rate is set to 50 Hz once LAUNCHER runs, as a European ST's TOS
leaves it.  The repository's TOS is a US build, which leaves 60 Hz ($ff820a =
0); LAUNCHER never writes the register, so the title, whose frames take as long
as they take to decode, would be counted in 60ths.

Two Hatari runs, each the logo and two full turns of the title.  The fixture is
written only if every frame's durations agree within one VBL.
"""
import argparse
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True
import collect
import screens_hatari as screens

OUT = os.path.join(screens.ROOT, "tests", "fixtures", "screens_opening_flips.ndjson")
LOGO, TITLE = 1, 2
FLIPS = {LOGO: 0x2CFA, TITLE: 0x2DF6}
FRAMES = {LOGO: 36, TITLE: 50}
MARK = 900000
# The shifter's sync mode register, and its value at 50 Hz.
SYNC, PAL = 0xFF820A, 2
# VBLs after LAUNCHER starts: the logo, the load of 50.NSQ, over two title turns.
RUN_VBLS = 2600


def flips(log):
    """(loop, d0, VBL) of every flip the breakpoints printed, in order."""
    lines = open(log, errors="replace").read().split("\n")
    out = []
    for i, line in enumerate(lines):
        m = re.match(r"> evaluate #90000([12])$", line)
        if not m:
            continue
        values, expression = [], None
        for later in lines[i + 1:]:
            if later.startswith("> evaluate "):
                expression = later[len("> evaluate "):]
            found = re.search(r"#(\d+) \(dec\)", later)
            if found and expression in ("d0 & $ffff", "VBL"):
                values.append((expression, int(found.group(1))))
                expression = None
                if len(values) == 2:
                    break
        # The marker is also printed once when the breakpoint file is read.
        if [v[0] for v in values] == ["d0 & $ffff", "VBL"]:
            out.append((int(m.group(1)), values[0][1], values[1][1]))
    return out


def run(work, disk, tos):
    s = screens.Session(work, disk, tos)
    with s.h.start():
        s.h.cmd("hatari-option --frameskips 0")
        s.h.fast_forward(True)
        s.boot()
        s.h.dbg_capture("w b $%x $%x" % (SYNC, PAL))
        out = s.h.dbg_capture("evaluate ($%x).b" % SYNC)
        if int(screens.collect.Hatari._DEC.search(out.split("=", 1)[1]).group(1)) & 3 != PAL:
            raise ValueError("the video rate was not set: %s" % out.strip())
        for loop, pc in FLIPS.items():
            script = os.path.join(work, "flip%d.dbg" % loop)
            with open(script, "w") as f:
                f.write("evaluate #%d\nevaluate d0 & $ffff\nevaluate VBL\n" % (MARK + loop))
            out = s.h.dbg_capture("b pc = $%x :trace :file %s" % (pc, script))
            if "added" not in out:
                raise ValueError("breakpoint refused: %s" % out.strip())
        s.h.wait_frames(RUN_VBLS)
    return flips(os.path.join(work, "hatari.log"))


def durations(seen):
    """Per tag, the VBLs each showing of the frame lasted; the logo-to-title gap."""
    logo = [f for f in seen if f[0] == LOGO]
    title = [f for f in seen if f[0] == TITLE and f[1] < FRAMES[TITLE]]
    if [f[1] for f in logo] != list(range(FRAMES[LOGO])):
        sys.exit("logo flips missing: %r" % [f[1] for f in logo])
    turns = 2 * FRAMES[TITLE]
    if len(title) <= turns or any(f[1] != i % FRAMES[TITLE] for i, f in enumerate(title)):
        sys.exit("title flips missing or out of order")
    shown = {}
    for n, (a, b) in enumerate(zip(logo, logo[1:])):
        shown["logo%02d" % n] = [b[2] - a[2]]
    for i in range(turns):
        shown.setdefault("title%02d" % (i % FRAMES[TITLE]), []).append(
            title[i + 1][2] - title[i][2])
    return shown, title[0][2] - logo[-1][2]


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--work", required=True)
    ap.add_argument("--out", default=OUT)
    ap.add_argument("--disk", default=screens.asset(collect.DEF_DISK))
    ap.add_argument("--tos", default=screens.asset(collect.DEF_TOS))
    a = ap.parse_args()
    runs = [durations(run(os.path.join(os.path.abspath(a.work), "run%d" % i), a.disk, a.tos))
            for i in (1, 2)]
    records = []
    for tag in runs[0][0]:
        vbls = runs[0][0][tag] + runs[1][0][tag]
        if max(vbls) - min(vbls) > 1:
            sys.exit("%s: durations differ by more than a VBL: %r" % (tag, vbls))
        records.append({"tag": tag, "vbls": vbls})
    # The last logo frame stays up while 50.NSQ is read from the floppy.
    records.append({"tag": "logo35_to_title00", "vbls": [r[1] for r in runs]})
    with open(a.out, "w") as f:
        f.write("".join(json.dumps(r, separators=(",", ":")) + "\n" for r in records))
    print("opening_flips_hatari: %d records -> %s" % (len(records), a.out))


if __name__ == "__main__":
    main()
