#!/usr/bin/env python3
"""Record which backdrop the original loads for each opponent number.

For every value of $6c60 this runs the game's own loader ($154dc) in Hatari,
from a savestate of a running match, and hashes the 32032 bytes it leaves at
$156fc: the backdrop picture's sixteen colours and 32000 screen bytes, before
$115d4 moves colour 15 and before the floor and wall tiles are drawn into it.

Per opponent: load the savestate, stop at the top of the main loop ($969e), set
$6c60, forget what was loaded ($6c62, $6c64), call the loader (PC = $9632) and
save memory when it returns ($9638).

Needs hatari, Xvfb, python-xlib, the disk image and a TOS ROM. No picture is
written to the fixture.

    python3 scripts/backdrop_hatari.py --state tmp/match_challenge.sav
"""
import argparse, hashlib, json, os, shutil, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# $6c60: 0 is loaded for the front screens, 1-15 the roster, 16-18 training.
OPPONENTS = range(19)
BACKDROP, BACKDROP_END = 0x156FC, 0x156FC + 32 + 32000


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--state", required=True,
                    help="savestate of a match; copied, never written")
    ap.add_argument("--disk", default=collect.DEF_DISK)
    ap.add_argument("--tos", default=collect.DEF_TOS)
    ap.add_argument("--work", default=os.path.join(ROOT, "tmp", "backdrop-hatari"))
    ap.add_argument("--out", default=os.path.join(ROOT, "tests", "fixtures",
                                                  "backdrops.ndjson"))
    a = ap.parse_args()
    w = os.path.abspath(a.work)
    os.makedirs(w, exist_ok=True)
    state = os.path.join(w, "match.sav")
    disk = os.path.join(w, "disc.st")
    shutil.copyfile(a.state, state)
    shutil.copyfile(a.disk, disk)

    records = []
    h = collect.Hatari(disk=disk, tos=a.tos, logpath=os.path.join(w, "hatari.log"),
                       shotdir=os.path.join(w, "shots"))
    with h.start():
        for opponent in OPPONENTS:
            ready = os.path.join(w, "ready%d.ram" % opponent)
            done = os.path.join(w, "loaded%d.ram" % opponent)
            for path in (ready, done):
                if os.path.exists(path):
                    os.unlink(path)
            h.stateload(state)
            h.wait_frames(2)
            h.cmd("hatari-stop")
            # At the breakpoint: set up the call, then arm the return.
            back = os.path.join(w, "back.dbg")
            with open(back, "w") as f:
                f.write("savebin %s $%x $%x\n" % (done, BACKDROP,
                                                  BACKDROP_END - BACKDROP))
            call = os.path.join(w, "call.dbg")
            with open(call, "w") as f:
                f.write("w w $6c60 $%x\n" % opponent)
                f.write("w w $6c62 $ffff\n")
                f.write("w l $6c64 0\n")
                f.write("r pc=$9632\n")
                f.write("b pc = $9638 :once :trace :file %s\n" % back)
                f.write("savebin %s $6a00 $1000\n" % ready)
            h.dbg_capture("b pc = $969e :once :trace :file %s" % call)
            h.cmd("hatari-cont")
            deadline = time.time() + 120
            while not (os.path.exists(done)
                       and os.path.getsize(done) == BACKDROP_END - BACKDROP):
                if time.time() > deadline:
                    sys.exit("backdrop_hatari: opponent %d never loaded" % opponent)
                time.sleep(0.2)
            h.cmd("hatari-stop")
            with open(done, "rb") as f:
                data = f.read()
            records.append({"opponent_6c60": opponent,
                            "sha256": hashlib.sha256(data).hexdigest()})
            print("opponent %2d %s" % (opponent, records[-1]["sha256"][:16]),
                  flush=True)
            h.cmd("hatari-cont")

    with open(a.out, "w") as f:
        f.write("".join(json.dumps(r, separators=(",", ":")) + "\n"
                        for r in records))


if __name__ == "__main__":
    main()
