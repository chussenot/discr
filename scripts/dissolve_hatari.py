#!/usr/bin/env python3
"""When the colours of a match's opening dissolve step (bd discr-1e1.4.1.23).

Boots the game from the floppy, chooses CHALLENGE against DOUGH and, from the
fade in flag being set ($12142) to the match loop's seeding ($968a), traces
every pass of the VBL handler's tail ($82f4, after the fade step) with the video
chip's colour 1 word, and every screen swap of the dissolve ($121aa, just
after it).  Events, in VBLs since the flag: `colour` (a new value of $ff8240
words 1 to 15), `swap` (dissolve step k is on screen from the next VBL) and
`seed`.

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/dissolve_hatari.py \\
        --work /some/scratch/dir --out tests/fixtures/dissolve_hatari.ndjson
"""
import argparse, json, os, re, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect
import screens_hatari as screens

FLAG, TAIL, SWAP, SEED = 0x12142, 0x82F4, 0x121AA, 0x968A
TRACED = (TAIL, SWAP, SEED)
TAG = 710000


def run(work, disk, tos):
    s = screens.Session(work, disk, tos)

    def file(name, lines):
        path = os.path.join(s.work, name)
        with open(path, "w") as f:
            f.write("".join(x + "\n" for x in lines))
        return path

    with s.h.start():
        s.h.cmd("hatari-option --frameskips 0")
        s.h.fast_forward(True)
        for step in ({"boot": True}, {"menu": True}, {"tap": "Fire"}, {"wait": 100},
                     {"tap": "Fire"}, {"wait": 100}, {"tap": "Right"}, {"tap": "Fire"},
                     {"wait": 100}, {"tap": "Right", "times": 8}, {"tap": "Fire"},
                     {"capture": "versus", "at": "versus"}):
            s.step(step)
        arm = []
        for i, pc in enumerate(TRACED):
            lines = ["evaluate #%d" % (TAG + i), "evaluate VBL", "evaluate ($ff8240+14).w"]
            if pc == SEED:
                lines += ["evaluate #%d" % (TAG + 9), "b all"]
            arm.append("b pc = $%x :trace :quiet :file %s"
                       % (pc, file("t%d.dbg" % i, lines)))
        arm = ["evaluate #%d" % (TAG + 8), "evaluate VBL"] + arm
        out = s.h.dbg_capture("b pc = $%x :once :trace :file %s"
                              % (FLAG, file("flag.dbg", arm)))
        if "added" not in out:
            raise ValueError(out)
        s.step({"tap": "Fire"})
        deadline = time.time() + 300
        while True:
            with open(s.h.logpath, errors="replace") as f:
                text = f.read()
            if "#%d (dec)" % (TAG + 9) in text:
                break
            if not s.h.alive() or time.time() > deadline or len(text) > 20 << 20:
                raise collect.Timeout("the match never began")
            time.sleep(0.2)
    text = text.split("#%d (dec)" % (TAG + 8), 1)[1].split("#%d (dec)" % (TAG + 9))[0]
    values = [int(v) for v in re.findall(r"#(\d+)(?:/-?\d+)? \(dec\)", text)]
    start, i = values[0], 1
    events, colour, swaps = [], 0, 0
    while i + 2 < len(values):
        if TAG <= values[i] < TAG + len(TRACED):
            pc, vbl, word = TRACED[values[i] - TAG], values[i + 1] - start, values[i + 2]
            i += 3
            if pc == TAIL and word != colour:
                colour = word
                events.append({"vbl": vbl, "colour7": "%04x" % word})
            elif pc == SWAP:
                events.append({"vbl": vbl, "swap": swaps})
                swaps += 1
            elif pc == SEED:
                events.append({"vbl": vbl, "seed": True})
        else:
            i += 1
    if swaps != 8:
        raise ValueError("%d swaps, not 8" % swaps)
    return events


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--work", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--runs", type=int, default=3)
    ap.add_argument("--disk", default=screens.asset(collect.DEF_DISK))
    ap.add_argument("--tos", default=screens.asset(collect.DEF_TOS))
    a = ap.parse_args()
    with open(a.out, "w") as f:
        for i in range(a.runs):
            events = run(os.path.join(os.path.abspath(a.work), "run%d" % i), a.disk, a.tos)
            f.write(json.dumps({"run": i, "events": events}, separators=(",", ":")) + "\n")
            f.flush()


if __name__ == "__main__":
    main()
