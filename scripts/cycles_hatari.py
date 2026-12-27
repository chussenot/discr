#!/usr/bin/env python3
"""CPU cycles of every main-loop iteration, on Hatari and on the oracle.

openspec main-loop-pacing, bd discr-1e1.1.2.6.  Hatari is given the seed (all
of RAM and the registers) at a VBL handler entry and runs with no input while
non-stopping breakpoints print its cycle counter; the oracle runs the same seed
with the same points as probes.  Per iteration and emulator: the cycles from
$9698 (the iteration starts) to $9716 (its work is done, it waits for the
VBL), the sample player's interrupts ($83d2) in between, and the video frames
the iteration lasted.  Neither side is fed anything.

    cp tmp/match_challenge.sav "$W"/
    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/cycles_hatari.py \\
        --state "$W"/match_challenge.sav --work "$W" \\
        --out tests/fixtures/cycles_hatari.ndjson
"""
import bisect, json, os, re, subprocess, time

import hatari_replay as hr
from oracle_timing import ST  # reports/main-loop-pacing.md section 7

VBL, ITER, WAIT, SOUND = 0x8198, 0x9698, 0x9716, 0x83D2
PCS = (VBL, ITER, WAIT, SOUND)
TAG, MARK, END = 700000, 424242, 777777


def hatari(a):
    """(pc, cycle counter) of every hit, in order."""
    with hr.Replayer(a.work, a.state, a.disk, a.tos) as r:
        h = r.h
        h.fast_forward(False)
        h.stateload(r.state)
        h.wait_frames(2)
        regs = json.load(open(a.seed + ".json"))["registers"]
        mark = os.path.getsize(r.log)
        inject = ["l %s $0" % os.path.abspath(a.seed)]
        for name in ["D%d" % i for i in range(8)] + ["A%d" % i for i in range(8)] + ["USP", "ISP", "SR"]:
            inject.append("r %s=$%x" % (name.lower(), regs[name]))
        inject.append("e #%d" % MARK)
        for i, pc in enumerate(PCS):
            path = r.cmdfile("t%d.cmd" % i, ["e #%d" % (TAG + i), "e CycleCounter"])
            inject.append("b pc = $%x :trace :quiet :file %s" % (pc, path))
        # Stop a.frames frames on, by the game's own counter.
        ram = open(a.seed, "rb").read()
        last = (int.from_bytes(ram[0x6AB4:0x6AB6], "big") + a.frames) & 0xFFFF
        inject.append("b ($6ab4).w = %d :once :trace :quiet :file %s"
                      % (last, r.cmdfile("end.cmd", ["e #%d" % END])))
        h.dbg_capture("b pc = $%x :once :trace :quiet :file %s"
                      % (VBL, r.cmdfile("inject.cmd", inject)), timeout=30)
        h.fast_forward(True)
        # (h.wait_frames would read the traces' numbers as the VBL counter.)
        deadline = time.time() + 600
        while "#%d (dec)" % END not in open(r.log, errors="replace").read():
            if time.time() > deadline or not h.alive():
                raise RuntimeError("Hatari never reached the last frame; see " + r.log)
            time.sleep(1)
        h.fast_forward(False)
        h.dbg_capture("b all", timeout=30)
        text = open(r.log, "rb").read()[mark:].decode(errors="replace")
    text = text.split("#%d (dec)" % MARK, 1)[1]
    values = [int(v) for v in re.findall(r"#(\d+)(?:/-?\d+)? \(dec\)", text)]
    events, i = [], 0
    while i + 1 < len(values):
        if TAG <= values[i] < TAG + len(PCS):
            events.append((PCS[values[i] - TAG], values[i + 1]))
            i += 2
        else:
            i += 1
    return events


def oracle(a):
    probes = os.path.join(a.work, "o.probe")
    cmd = [a.oracle, *ST, "--seed", a.seed, "--frames", str(a.frames), "--trace", os.devnull,
           "--probe-out", probes]
    for pc in PCS:
        cmd += ["--probe", hex(pc), "0x6ab4", "0x6ab4"]
    done = subprocess.run(cmd, capture_output=True, text=True)
    # The idle match ends, and the oracle stops at the floppy access.
    if done.returncode and "ff8606" not in done.stderr:
        raise SystemExit(done.stderr[-2000:])
    return [(e["pc"], e["cyc"]) for e in map(json.loads, open(probes))]


def iterations(events):
    """[(video frames since the first, work cycles, sound interrupts)] and the
    frames between one iteration's start and the next one's."""
    vbls = [c for pc, c in events if pc == VBL]
    out, start, irqs = [], None, 0
    for pc, c in events:
        if pc == ITER:
            start, irqs = c, 0
        elif pc == SOUND:
            irqs += 1
        elif pc == WAIT and start is not None:
            out.append((bisect.bisect_right(vbls, start), c - start, irqs))
            start = None
    return out


def main():
    ap = hr.arguments(__doc__)
    ap.add_argument("--frames", type=int, default=700)
    a = ap.parse_args()
    os.makedirs(a.work, exist_ok=True)
    a.work, a.seed = os.path.abspath(a.work), os.path.abspath(a.seed)
    o, h = iterations(oracle(a)), iterations(hatari(a))
    n = min(len(o), len(h)) - 1
    differ, work = [], []
    with open(a.out, "w") as out:
        for k in range(n):
            (hv, hw, hi), (ov, ow, oi) = h[k], o[k]
            hs, os_ = h[k + 1][0] - hv, o[k + 1][0] - ov
            if (hv, hs) != (ov, os_):
                differ.append(k)
            work.append(ow - hw)
            out.write(json.dumps({"iteration": k, "frame": hv,
                                  # [video frames, work cycles, Timer A interrupts]
                                  "hatari": [hs, hw, hi], "oracle": [os_, ow, oi]},
                                 separators=(",", ":")) + "\n")
    print("%d iterations (Hatari %d, oracle %d); of 2+ frames: Hatari %d, oracle %d"
          % (n, len(h), len(o), sum(h[k + 1][0] - h[k][0] > 1 for k in range(n)),
             sum(o[k + 1][0] - o[k][0] > 1 for k in range(n))))
    print("iterations whose frame or span differs: %d%s"
          % (len(differ), " (first %d)" % differ[0] if differ else ""))
    print("work cycles, oracle minus Hatari: min %d mean %.0f max %d"
          % (min(work), sum(work) / len(work), max(work)))


if __name__ == "__main__":
    main()
