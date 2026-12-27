#!/usr/bin/env python3
"""Where the two raster splits' palette writes land, on Hatari and the oracle.

bd discr-1e1.3.2.18.  Timer B interrupts at the end of display lines 39 and
124; its handlers rewrite colours ($8320: colours 4-15 by $8344; $8362: colour
15 by $836e).  A write made after a line's picture has ended shows from the
next line: the split is then a line late.  Both emulators start from one seed
with no input, and each records the video position (cycles since the frame
began) at the instruction after the last write of each handler.

    cp tmp/match_challenge.sav "$W"/
    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/raster_split_hatari.py \\
        --state "$W"/match_challenge.sav --work "$W" \\
        --out tests/fixtures/raster_split_hatari.ndjson
"""
import inspect, json, os, subprocess

import cycles_hatari
import hatari_replay as hr
from oracle_timing import ST  # reports/main-loop-pacing.md section 7

VBL, SPLIT_40, SPLIT_125 = 0x8198, 0x8344, 0x836E
PCS = (VBL, SPLIT_40, SPLIT_125)
# Line 63 is display line 0; a line is 512 cycles and its picture ends at 376.
TOP, LINE, PICTURE_END = 63, 512, 376
FRAME = 160256


def hatari(a):
    """cycles_hatari's run, printing the video position instead of the clock."""
    source = inspect.getsource(cycles_hatari.hatari)
    space = dict(cycles_hatari.__dict__, PCS=PCS)
    exec(source.replace('"e CycleCounter"', '"e FrameCycles"'), space)
    return space["hatari"](a)


def oracle(a):
    probes = os.path.join(a.work, "o.probe")
    cmd = [a.oracle, *ST, "--seed", a.seed, "--frames", str(a.frames),
           "--trace", os.devnull, "--probe-out", probes]
    for pc in PCS:
        cmd += ["--probe", hex(pc), "0x6ab4", "0x6ab4"]
    subprocess.run(cmd, check=True, capture_output=True)
    return [(e["pc"], e["cyc"] % FRAME) for e in map(json.loads, open(probes))]


def frames(events):
    """Per video frame, the cycles past the start of line 40 and of line 125."""
    out = []
    for pc, c in events:
        if pc == VBL:
            out.append({})
        elif out:
            line = 40 if pc == SPLIT_40 else 125
            out[-1][pc] = c - (TOP + line) * LINE
    return [[f[SPLIT_40], f[SPLIT_125]] for f in out if len(f) == 2]


def main():
    ap = hr.arguments(__doc__)
    ap.add_argument("--frames", type=int, default=600)
    a = ap.parse_args()
    os.makedirs(a.work, exist_ok=True)
    a.work, a.seed = os.path.abspath(a.work), os.path.abspath(a.seed)
    with open(a.out, "w") as out:
        for name, run in (("hatari", hatari), ("oracle", oracle)):
            seen = frames(run(a))
            late = [sum(f[i] > PICTURE_END for f in seen) for i in (0, 1)]
            print("%s: %d frames, line 40 late in %d, line 125 late in %d"
                  % (name, len(seen), *late))
            out.write(json.dumps({"emulator": name, "frames": len(seen),
                                  "late_40": late[0], "late_125": late[1],
                                  "past_line_start": seen},
                                 separators=(",", ":")) + "\n")


if __name__ == "__main__":
    main()
