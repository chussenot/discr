#!/usr/bin/env python3
"""What the game holds when it enters a match set-up, on Hatari
(bd discr-1e1.1.2.26).

Boots the game from the floppy and plays three CHALLENGE matches against DOUGH
in one session: the first is left with Escape, the second is lost on time (the
score and clock poked, `results_hatari`'s poke), the third left with Escape.
At each set-up ($963e) and each exit of the match loop ($980e, after the
colours are cleared) it records the bytes the match scripts care about, the
sixteen colour registers and Timer A/B's control registers, and at each set-up
the cycles from $963e to $9658, $969e and the first VBL after $969e.

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/setup_state_hatari.py \\
        --work /some/scratch/dir --out tests/fixtures/setup_state_hatari.ndjson

The RAM dumps stay in --work: never commit them.
"""
import argparse, json, os, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect
import results_hatari as results
import screens_hatari as screens

SETUP, RAISED, LOOP, EXIT = 0x963E, 0x9658, 0x969E, 0x980E
ENDINGS = ["escape", "time", "escape"]
# name: (address, length)
FIELDS = {"6c4a": (0x6C4A, 14), "6c5a": (0x6C5A, 4), "clock_6c7c": (0x6C7C, 6),
          "ended_6c83": (0x6C83, 1), "opp_6c60": (0x6C60, 4),
          "p2_cell_6d30": (0x6D30, 2), "p2_record_6d96": (0x6D96, 4),
          "ai_6da1": (0x6DA1, 1)}
# Far more than three matches and the menus take.
RUN_VBLS = 400000


def bounded():
    popen = collect.subprocess.Popen

    def run(args, *a, **k):
        if "hatari" in args:
            args = args + ["--run-vbls", str(RUN_VBLS)]
        return popen(args, *a, **k)
    collect.subprocess.Popen = run


def arm(s, tag, pc):
    ram = os.path.join(s.work, tag + ".ram")
    if os.path.exists(ram):
        os.unlink(ram)
    marker = 720000 + s.n
    lines = ["e #%d" % marker, "e CycleCounter",
             "savebin %s.pal $ff8240 $20" % ram, "savebin %s.mfp $fffa00 $30" % ram,
             "savebin %s $0 $100000" % ram]
    return s.arm("pc = $%x" % pc, lines), ram, marker


def cycles_after(s, marker):
    with open(s.h.logpath, errors="replace") as f:
        text = f.read().split("#%d (dec)" % marker, 1)[1]
    return int(collect.Hatari._DEC.search(text).group(1))


def record(s, tag, at, armed):
    done, ram, marker = armed
    s.wait_file(done, 0x100, tag)
    time.sleep(0.2)
    m = open(ram, "rb").read()
    mfp = open(ram + ".mfp", "rb").read()
    return {"tag": tag, "pc": "$%x" % at,
            "bytes": {k: m[a:a + n].hex() for k, (a, n) in FIELDS.items()},
            "colours": open(ram + ".pal", "rb").read().hex(),
            "tacr": mfp[0x19], "tbcr": mfp[0x1B]}, cycles_after(s, marker)


def run(work, disk, tos):
    bounded()
    s = screens.Session(work, disk, tos)
    records = []
    with s.h.start():
        s.h.cmd("hatari-option --frameskips 0")
        s.h.fast_forward(True)
        for step in ({"boot": True}, {"menu": True}, {"tap": "Fire"}, {"wait": 100},
                     {"tap": "Fire"}, {"wait": 100}):
            s.step(step)
        for n, how in enumerate(ENDINGS):
            for step in ({"tap": "Right", "times": results.CHALLENGE}, {"tap": "Fire"},
                         {"wait": 100}, {"tap": "Right", "times": 8}, {"tap": "Fire"},
                         {"capture": "versus%d" % n, "at": "versus"}):
                s.step(step)
            setup = arm(s, "setup%d" % n, SETUP)
            marks = []
            for pc in (RAISED, LOOP):
                marker = 730000 + 10 * n + len(marks)
                s.arm("pc = $%x" % pc, ["e #%d" % marker, "e CycleCounter"])
                marks.append(marker)
            playing = s.arm("pc = $%x" % LOOP, [])
            if how == "time":
                s.arm("pc = $%x" % LOOP, results.pokes(1, "time", 0))
            s.step({"tap": "Fire"})
            rec, start = record(s, "setup%d" % n, SETUP, setup)
            s.wait_file(playing, 0x100, "the loop")
            out = arm(s, "exit%d" % n, EXIT)
            time.sleep(0.2)
            rec["cycles_to_9658"], rec["cycles_to_969e"] = (
                cycles_after(s, k) - start for k in marks)
            records.append(rec)
            if how == "escape":
                s.h.wait_frames(200)
                s.key(1)
            rec, _ = record(s, "exit%d" % n, EXIT, out)
            rec["ended"] = how
            records.append(rec)
            if how != "escape":
                s.step({"wait": 200})
                s.step({"tap": "Fire"})
            s.step({"wait": 250})
    return records


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--work", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--disk", default=screens.asset(collect.DEF_DISK))
    ap.add_argument("--tos", default=screens.asset(collect.DEF_TOS))
    a = ap.parse_args()
    records = run(os.path.abspath(a.work), a.disk, a.tos)
    with open(a.out, "w") as f:
        f.write("".join(json.dumps(r, separators=(",", ":")) + "\n" for r in records))
    for r in records:
        print(r)


if __name__ == "__main__":
    main()
