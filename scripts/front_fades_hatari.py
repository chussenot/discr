#!/usr/bin/env python3
"""The fades between the front screens, VBL by VBL (bd discr-1e1.4.1.21).

One Hatari boot walks through the front screens with the joystick. From the
credits' entry on, every pass of the VBL handler's tail (`$82f4`, after the
fade step at `$8250`) prints the video chip's sixteen colours (`$ff8240`) and
the two fade flags (`$6c4c`, `$6c4d`). A record is one change of screen: every
VBL, relative to the first that has the fade-out flag, at which the colours or
the flags change, up to the end of the fade in (`out` and `in` VBLs below).

    xvfb-run -a python3 scripts/front_fades_hatari.py --work DIR [--runs 2]

Writes tests/fixtures/front_fades.ndjson. `--fastfdc` prints each change's
length with Hatari's fast floppy and writes nothing: a change that gets shorter
holds a floppy load.
"""
import argparse, json, os, re, sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect
import screens_hatari as sh

ROOT = sh.ROOT
SPACE = 57
# Each step: the change of screen it makes, then what to do. A change that
# needs no input is reached by waiting.
WALK = [
    ("credits>player_count", [("tap", "Fire")]),
    ("player_count>characters", [("tap", "Fire")]),
    # A character with points, so that CONTINUE / RESET comes up.
    ("characters>keep_rating", [("points",), ("tap", "Fire")]),
    ("keep_rating>game_types", [("tap", "Fire")]),
    ("game_types>opponents", [("tap", "Right"), ("tap", "Fire")]),
    ("opponents>versus", [("tap", "Fire")]),
    ("versus>match", [("tap", "Fire")]),
    # The idle match ends by itself; the winner's screen fades in (after the
    # wipe: no fade out, so no record).
    (None, [("until", "pc = $942c")]),
    ("result>game_types", [("tap", "Fire")]),
    ("game_types>credits", [("key", 1)]),
    ("credits>player_count", [("tap", "Fire")]),
    ("player_count>characters_first", [("tap", "Right"), ("tap", "Fire")]),
    ("characters_first>keep_rating_first", [("tap", "Fire")]),
    ("keep_rating_first>characters_second", [("tap", "Fire")]),
    ("characters_second>keep_rating_second", [("joy2", 0x80)]),
    ("keep_rating_second>versus", [("joy2", 0x80)]),
    ("versus>match_two", [("tap", "Fire")]),
    (None, [("wait", 200), ("key", 1)]),
    ("result_two>credits", [("tap", "Fire")]),
]
# A second boot, with no character rated, so no CONTINUE / RESET comes up.
# Only its changes that the first walk has not are kept.
UNRATED = [
    ("credits>player_count", [("tap", "Fire")]),
    ("player_count>characters", [("tap", "Fire")]),
    ("characters>game_types", [("tap", "Fire")]),
    ("game_types>credits", [("key", 1)]),
    ("credits>player_count", [("tap", "Fire")]),
    ("player_count>characters_first", [("tap", "Right"), ("tap", "Fire")]),
    ("characters_first>characters_second", [("tap", "Fire")]),
]


def walk(steps_of, work, disk, tos, fastfdc=False, pictures=False):
    s = sh.Session(work, disk, tos)
    h = s.h
    trace = os.path.join(work, "trace.dbg")
    with open(trace, "w") as f:
        f.write("echo @F\nevaluate VBL\nm w $ff8240 16\nm w $6c4c 1\n")
    start = os.path.join(work, "start.dbg")
    with open(start, "w") as f:
        f.write("b pc = $82f4 :trace :file %s\n" % trace)
    with h.start():
        h.cmd("hatari-option --frameskips 0")
        h.fast_forward(True)
        s.boot()
        done = s.arm("pc = $2e32 && d0 & $ffff = 5", [])
        s.wait_file(done, 0x100, "title")
        # The floppy at its own speed: a change of screen may load files.
        if not fastfdc:
            h.cmd("hatari-option --fastfdc off")
        out = h.dbg_capture("b pc = $9536 :once :trace :file %s" % start)
        if "added" not in out:
            raise ValueError("refused: %s" % out)
        held = s.arm("pc = $9568", [])
        s.key(SPACE, 0)
        s.wait_file(held, 0x100, "credits")
        h.wait_frames(60)
        for n, (name, steps) in enumerate(steps_of):
            print("front_fades_hatari: %s" % (name or "the match ends"),
                  file=sys.stderr)
            # Where the walk can tell what it left behind, it waits for it.
            for step in steps:
                if step[0] == "tap":
                    s.tap(step[1], wait=30)
                elif step[0] == "key":
                    s.key(step[1], 30)
                elif step[0] == "joy2":
                    s.step({"joy2": step[1]})
                elif step[0] == "wait":
                    h.wait_frames(step[1])
                elif step[0] == "until":
                    done = s.arm(step[1], [])
                    s.wait_file(done, 0x100, step[1], timeout=900)
                elif step[0] == "points":
                    for i in range(8):
                        h.dbg_capture("w w $%x $64" % (0x79C6 + 32 * i))
            h.wait_frames(400)
            if pictures:
                h.screen("after%02d.bmp" % n)
        h.dbg_capture("b all")
        with open(h.logpath, errors="replace") as f:
            return f.read()


def frames(text):
    """[(vbl, palette hex, fade in flag, fade out flag)] of the trace."""
    out = []
    for part in text.split("@F")[1:]:
        vbl = collect.Hatari._DEC.search(part)
        words = re.findall(r"^00FF82[45]0: ((?:[0-9a-fA-F]{4} ){8})", part, re.M)
        flags = re.search(r"^00006C4C: ([0-9a-fA-F]{2})([0-9a-fA-F]{2})", part, re.M)
        if vbl and len(words) == 2 and flags:
            palette = "".join("".join(w.split()) for w in words).lower()
            out.append((int(vbl.group(1)), palette,
                        int(flags.group(1), 16) != 0,
                        int(flags.group(2), 16) != 0))
    return out


def transitions(seen):
    """Each change of screen: from the VBL the fade out is first seen to the
    VBL the next fade in has ended."""
    out, at = [], None
    for i, (vbl, palette, fade_in, fade_out) in enumerate(seen):
        if at is None:
            if fade_out and not (i and seen[i - 1][3]):
                at = i
                came_in = False
        else:
            came_in |= fade_in
            if came_in and not fade_in:
                base = seen[at][0]
                steps, last = [], None
                for j in range(at, i + 1):
                    key = seen[j][1:]
                    if key != last:
                        steps.append([seen[j][0] - base, key[0],
                                      int(key[1]), int(key[2])])
                        last = key
                out.append({"from_palette": seen[at - 1][1], "steps": steps,
                            "vbls": seen[i][0] - base})
                at = None
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--work", required=True)
    ap.add_argument("--runs", type=int, default=2)
    ap.add_argument("--out", default=os.path.join(
        ROOT, "tests", "fixtures", "front_fades.ndjson"))
    ap.add_argument("--fastfdc", action="store_true",
                    help="leave Hatari's fast floppy on, to see which black "
                    "gaps are loads; writes nothing")
    ap.add_argument("--pictures", action="store_true",
                    help="a picture of each screen under --work, to check the "
                    "walk (do not commit them)")
    ap.add_argument("--parse", help="parse an existing log, write nothing")
    a = ap.parse_args()
    if a.parse:
        for t in transitions(frames(open(a.parse, errors="replace").read())):
            print(t["vbls"], [(s[0], s[1][4:8], s[2], s[3]) for s in t["steps"]])
        return
    disk, tos = sh.asset(collect.DEF_DISK), sh.asset(collect.DEF_TOS)
    kept = {n for n, _ in WALK}
    records = []
    for label, steps_of in (("rated", WALK), ("unrated", UNRATED)):
        names = [n for n, _ in steps_of if n]
        runs = []
        for i in range(1 if a.fastfdc else a.runs):
            work = os.path.join(os.path.abspath(a.work), label, "run%d" % i)
            os.makedirs(work, exist_ok=True)
            runs.append(transitions(frames(
                walk(steps_of, work, disk, tos, a.fastfdc, a.pictures))))
            if len(runs[-1]) != len(names):
                sys.exit("front_fades_hatari: %d changes, %d expected"
                         % (len(runs[-1]), len(names)))
        for i, t in enumerate(runs[0]):
            if label == "unrated" and names[i] in kept:
                continue
            records.append(dict({"change": names[i]}, **t,
                                vbls_runs=[r[i]["vbls"] for r in runs]))
    if a.fastfdc:
        for r in records:
            print(r["change"], r["vbls"])
        return
    with open(a.out, "w") as f:
        f.write("".join(json.dumps(r, separators=(",", ":")) + "\n"
                        for r in records))
    print("front_fades_hatari: %d records -> %s" % (len(records), a.out))


if __name__ == "__main__":
    main()
