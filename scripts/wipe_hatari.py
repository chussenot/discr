#!/usr/bin/env python3
"""The length of the screen wipe after a match, on Hatari (bd discr-1e1.4.1.22).

Boots the game from the floppy and plays CHALLENGE matches against DOUGH with
MACDO idle, one for each ending of CASES.  From the match loop's exit ($97ea)
to `$11782` it traces every VBL ($8198), every sample interrupt ($83d2), the
end of each of the wipe's eight steps ($12100, just after the screens are
swapped) and the colours being cleared ($9802).  Each case records, in video
frames since the exit: the frame each step is swapped in, the frame the
colours are cleared, and the sample interrupts served in each interval.

The frames depend on where in a frame the loop was left, which is chance, so
each case is played several times (--runs, and --repeats in each).

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/wipe_hatari.py \\
        --work /some/scratch/dir --out tests/fixtures/wipe_hatari.ndjson
"""
import argparse, json, os, re, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect
import results_hatari as results
import screens_hatari as screens

EXIT, VBL, SAMPLE, STEP, CLEAR, NEXT = 0x97EA, 0x8198, 0x83D2, 0x12100, 0x9802, 0x11782
TRACED = (VBL, SAMPLE, STEP, CLEAR, NEXT)
TAG, START, END = 710000, 720000, 730000

# tag, how the match ends.  `time`, `fall` and `knockout` are results_hatari's
# pokes at the first loop iteration; `escape` is the key, a few seconds in;
# `escape_in_a_sound` writes what the key writes ($6c56 = 1) as a sample starts
# ($a6e4), so that the wipe runs with the sample's interrupts in it.
CASES = [("time_up", "time", 1), ("knock_out_win", "knockout", 2),
         ("fall_win", "fall", 2), ("fall_loss", "fall", 1),
         ("escape", "escape", 1), ("escape_in_a_sound", "sound", 1)]
SOUND_START = 0xA6E4
# A runaway trace would fill the disk.
LOG_LIMIT = 50 << 20


class Wipe:
    def __init__(self, s):
        self.s, self.n = s, 0

    def file(self, name, lines):
        path = os.path.join(self.s.work, name)
        with open(path, "w") as f:
            f.write("".join(x + "\n" for x in lines))
        return path

    def arm(self):
        """Trace from the exit to what follows; returns the case's number."""
        self.n += 1
        arm = ["e #%d" % (START + self.n), "e CycleCounter"]
        for i, pc in enumerate(TRACED):
            lines = ["e #%d" % (TAG + i), "e CycleCounter"]
            if pc == NEXT:
                lines += ["e #%d" % (END + self.n), "b all"]
            arm.append("b pc = $%x :trace :quiet :file %s"
                       % (pc, self.file("t%d_%d.dbg" % (self.n, i), lines)))
        out = self.s.h.dbg_capture(
            "b pc = $%x :once :trace :file %s"
            % (EXIT, self.file("x%d.dbg" % self.n, arm)))
        if "added" not in out:
            raise ValueError(out)
        return self.n

    def result(self, n, timeout=900):
        deadline = time.time() + timeout
        while True:
            if os.path.getsize(self.s.h.logpath) > LOG_LIMIT:
                self.s.h.stop()
                raise RuntimeError("the trace passed %d bytes" % LOG_LIMIT)
            with open(self.s.h.logpath, errors="replace") as f:
                text = f.read()
            if "#%d (dec)" % (END + n) in text:
                break
            if not self.s.h.alive() or time.time() > deadline:
                raise collect.Timeout("the match never ended (case %d)" % n)
            time.sleep(0.5)
        text = text.split("#%d (dec)" % (START + n), 1)[1].split("#%d (dec)" % (END + n))[0]
        values = [int(v) for v in re.findall(r"#(\d+)(?:/-?\d+)? \(dec\)", text)]
        start, events, i = values[0], [], 1
        while i + 1 < len(values):
            if TAG <= values[i] < TAG + len(TRACED):
                events.append((TRACED[values[i] - TAG], values[i + 1]))
                i += 2
            else:
                i += 1
        frame, samples, marks, work = 0, 0, [], []
        last = start
        for pc, cyc in events:
            if pc == VBL:
                frame += 1
            elif pc == SAMPLE:
                samples += 1
            else:
                # The VBL the swap is made in, as screens_transitions counts:
                # the step is on screen from the next one.
                marks.append([frame, samples])
                work.append(cyc - last)
                last, samples = cyc, 0
        if len(marks) != 10:
            raise ValueError("case %d: %d marks, not 10" % (n, len(marks)))
        return {"steps": [m[0] for m in marks[:8]], "clear": marks[8][0],
                "next": marks[9][0], "samples": [m[1] for m in marks[:9]],
                "cycles": work[:8]}


def run(work, disk, tos, repeats, only, out, number):
    s = screens.Session(work, disk, tos)
    w = Wipe(s)
    records = []
    with s.h.start():
        s.h.cmd("hatari-option --frameskips 0")
        s.h.fast_forward(True)
        for step in ({"boot": True}, {"menu": True}, {"tap": "Fire"}, {"wait": 100},
                     {"tap": "Fire"}, {"wait": 100}):
            s.step(step)
        for repeat in range(repeats):
            for tag, how, side in CASES:
                if only and tag not in only:
                    continue
                print("wipe_hatari: %s #%d" % (tag, repeat), file=sys.stderr)
                s.step({"tap": "Right", "times": results.CHALLENGE})
                s.step({"tap": "Fire"})
                s.step({"wait": 100})
                s.step({"tap": "Right", "times": 8})
                s.step({"tap": "Fire"})
                s.step({"capture": "%s%d_versus" % (tag, repeat), "at": "versus"})
                if how not in ("escape", "sound"):
                    s.arm("pc = $969e", results.pokes(side, how, 0))
                n = w.arm()
                playing = s.arm("pc = $969e", [])
                s.step({"tap": "Fire"})
                if how == "escape":
                    s.wait_file(playing, 0x100, "the loop")
                    # A different number of frames each time.
                    s.h.wait_frames(150 + 37 * repeat)
                    s.key(1)
                elif how == "sound":
                    s.wait_file(playing, 0x100, "the loop")
                    s.h.wait_frames(100 + 41 * repeat)
                    s.arm("pc = $%x" % SOUND_START, ["w b $6c56 $1"])
                    # No key goes up to clear it: the mode row would read it.
                    s.arm("pc = $97ee", ["w b $6c56 $0"])
                rec = dict(tag=tag, run=number, repeat=repeat, **w.result(n))
                records.append(rec)
                print(rec, file=sys.stderr)
                if how not in ("escape", "sound"):
                    # The result screen, then the mode row.
                    s.step({"wait": 200})
                    s.step({"tap": "Fire"})
                s.step({"wait": 250})
                out.write(json.dumps(rec, separators=(",", ":")) + "\n")
                out.flush()
    return records


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--work", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--runs", type=int, default=2)
    ap.add_argument("--repeats", type=int, default=3)
    ap.add_argument("--only", nargs="+")
    ap.add_argument("--disk", default=screens.asset(collect.DEF_DISK))
    ap.add_argument("--tos", default=screens.asset(collect.DEF_TOS))
    a = ap.parse_args()
    with open(a.out, "w") as out:
        for i in range(a.runs):
            run(os.path.join(os.path.abspath(a.work), "run%d" % i),
                a.disk, a.tos, a.repeats, a.only, out, i)


if __name__ == "__main__":
    main()
