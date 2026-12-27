#!/usr/bin/env python3
"""When the credit cards look for a key or fire (bd discr-1e1.4.1.20).

One Hatari boot per case: space leaves the title, and the case's input is given
during card 0 (`$9536`), synchronised on the program's own instructions. Every
time the game's keyboard handler (`$8370`) stores or clears the key byte
`$6c56`, or the joystick byte `$6c58` is stored (`$83b2`), the VBL is noted, as
is every pass of the card's sampling loop (`$9568`) with its counter D1 and the
exit (`$95a0`). The record of a case says, in VBLs from card 0's first dissolve
step (`$12000`, D5 = 7): when the input went down and up, the first and last
sample, and whether card 0 was left (`left`) or card 1 began (`missed`).

    python3 scripts/credits_sampling_hatari.py --work DIR [--runs 2]

Writes tests/fixtures/credits_sampling.ndjson. No picture and no memory image
is kept.
"""
import argparse, json, os, re, sys, time

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect
import screens_hatari as sh

ROOT = sh.ROOT
SPACE = 57
STEP = "pc = $12000 && d5 & $ffff = %d && a5 & $ffff = $%x"
CARD0, CARD1 = 0x5F10, 0x5F1A
# name: (device, when pressed, when released); a time is ("step", d5) for a
# dissolve step of card 0 or ("sample", d1) for a pass of its hold, D1 counting
# down from 199. A release of None never comes.
CASES = {
    "key_tap_in_dissolve": ("key", ("step", 7), ("step", 2)),
    "key_held_into_hold": ("key", ("step", 7), None),
    "key_in_hold": ("key", ("sample", 150), None),
    "fire_tap_in_dissolve": ("fire", ("step", 7), ("step", 2)),
    "fire_held_into_hold": ("fire", ("step", 7), None),
    "fire_in_hold": ("fire", ("sample", 150), None),
}
# What a key or fire still down is worth, from the title on and from the
# credits to the menu after them (bd discr-1e1.4.1.24), written to a fixture of
# its own.  name: (device, when pressed: "title", which it leaves, or "hold",
# card 0 being held; how long: None for good, else VBLs).
HELD = {
    "space_held_from_title": ("key", "title", None),
    "fire_held_from_title": ("fire", "title", None),
    "fire_tapped_at_title": ("fire", "title", 8),
    "space_held_from_hold": ("key", "hold", None),
    "fire_held_from_hold": ("fire", "hold", None),
    "fire_tapped_in_hold": ("fire", "hold", 4),
}
# What is noted: (tag, condition).
NOTED = (("key", "pc = $837c"), ("key_up", "pc = $83b0"),
         ("joy", "pc = $83b8"), ("sample", "pc = $9568"),
         ("leave", "pc = $95a0"))


def condition(at):
    kind, n = at
    if kind == "step":
        return STEP % (n, CARD0)
    return "pc = $9568 && d1 & $ffff = %d" % n


class Case:
    def __init__(self, work, disk, tos):
        self.s = sh.Session(work, disk, tos)
        self.work = work

    def note(self, tag, cond):
        """Print the tag and the VBL at every hit of `cond`."""
        script = os.path.join(self.work, "note_%s.dbg" % tag)
        with open(script, "w") as f:
            f.write('echo @%s\nevaluate VBL\nevaluate D1\n' % tag)
        out = self.s.h.dbg_capture("b %s :trace :file %s"
                                   % (cond, script))
        if "added" not in out:
            raise ValueError("Hatari refused %r: %s" % (cond, out))

    def send(self, device, down):
        h = self.s.h
        if device == "key":
            h.cmd("hatari-event %s 0x%02x"
                  % ("keydown" if down else "keyup", SPACE))
        elif down:
            h.pad.keydown("Fire")
        else:
            h.pad.keyup("Fire")

    def held(self, device, when, length):
        """(log, whether the character grid came) for one of HELD."""
        s = self.s
        with s.h.start():
            s.h.cmd("hatari-option --frameskips 0")
            s.h.fast_forward(True)
            s.boot()
            done = s.arm("pc = $2e32 && d0 & $ffff = 5", [])
            s.wait_file(done, 0x100, "title")
            s.arm(STEP % (7, CARD0), ["evaluate #500007", "evaluate VBL"])
            s.arm(STEP % (7, CARD1), ["evaluate #500100", "evaluate VBL"])
            hold = s.arm("pc = $9568 && d1 & $ffff = 150", [])
            # The loop of a grid of faces: reached only if ONE PLAYER or TWO
            # PLAYERS has been chosen.
            grid = s.arm("pc = $8e12", [])
            for tag, cond in NOTED:
                self.note(tag, cond)
            if when == "hold":
                s.key(SPACE, 0)
                s.wait_file(hold, 0x100, "the hold")
            # Real speed, so that the input lands where it is meant.
            s.h.fast_forward(False)
            if when == "title":
                s.h.wait_frames(20)
            self.send(device, True)
            if length is not None:
                s.h.wait_frames(length)
                self.send(device, False)
            s.h.fast_forward(True)
            deadline = time.time() + 180
            while True:
                text = open(s.h.logpath, errors="replace").read()
                if "@leave" in text or "#500100 (dec)" in text:
                    break
                if time.time() > deadline:
                    raise collect.Timeout("neither exit nor card 1")
                time.sleep(0.05)
            s.h.wait_frames(600)
            return (open(s.h.logpath, errors="replace").read(),
                    os.path.exists(grid))

    def run(self, device, press, release):
        s = self.s
        with s.h.start():
            s.h.cmd("hatari-option --frameskips 0")
            s.h.fast_forward(True)
            s.boot()
            done = s.arm("pc = $2e32 && d0 & $ffff = 5", [])
            s.wait_file(done, 0x100, "title")
            steps = {d5: s.arm(STEP % (d5, CARD0), ["evaluate #%d" % (
                500000 + d5), "evaluate VBL"]) for d5 in (7, 2)}
            nxt = s.arm(STEP % (7, CARD1), ["evaluate #500100",
                                           "evaluate VBL"])
            for tag, cond in NOTED:
                self.note(tag, cond)
            marks = {}
            for name, at in (("press", press), ("release", release)):
                if at is None:
                    continue
                if at[0] == "step":
                    marks[name] = steps[at[1]]
                else:
                    marks[name] = s.arm(condition(at), [])
            s.key(SPACE, 0)   # leaves the title
            while not os.path.exists(steps[7]):
                time.sleep(0.002)
                if not s.h.alive():
                    raise collect.Timeout("Hatari died before card 0")
            # Real speed from here, so that an input lands where it is meant.
            s.h.fast_forward(False)
            for name, down in (("press", True), ("release", False)):
                if name not in marks:
                    continue
                s.wait_file(marks[name], 0x100, name)
                self.send(device, down)
            s.h.fast_forward(True)
            deadline = time.time() + 120
            while True:
                text = open(s.h.logpath, errors="replace").read()
                if "@leave" in text or "#500100 (dec)" in text:
                    break
                if time.time() > deadline:
                    raise collect.Timeout("neither exit nor card 1")
                time.sleep(0.05)
            s.h.wait_frames(5)
            return open(s.h.logpath, errors="replace").read()


def first_step(text):
    after = text.split("#500007 (dec)", 1)[1]
    return int(collect.Hatari._DEC.search(after).group(1))


def read(text):
    """(card 0's first step's VBL, [(tag, VBLs since, D1)] of the hits)."""
    dec = collect.Hatari._DEC
    start = first_step(text)
    hits = []
    for part in re.split(r"@", text)[1:]:
        tag = re.match(r"\w+", part)
        values = dec.findall(part)[:2]
        if tag and len(values) == 2:
            hits.append((tag.group(0), int(values[0]) - start,
                         int(values[1]) & 0xFFFF))
    return start, hits


def record(name, device, text):
    start, hits = read(text)
    of = lambda tag: [h for h in hits if h[0] == tag and h[1] >= 0]
    down = of("key" if device == "key" else "joy")
    up = of("key_up") if device == "key" else down[1:]
    nxt = text.split("#500100 (dec)", 1)
    nxt = (int(collect.Hatari._DEC.search(nxt[1]).group(1)) - start
           if len(nxt) == 2 else None)
    # Card 0's passes: card 1's own are after its first step.
    samples = [h for h in of("sample") if nxt is None or h[1] < nxt]
    leave = of("leave")
    rec = {"case": name, "device": device,
           "down": down[0][1] if down else None,
           "up": up[0][1] if up else None,
           "first_sample": samples[0][1], "first_d1": samples[0][2],
           "last_sample": samples[-1][1], "last_d1": samples[-1][2],
           "samples": len(samples),
           "card1": nxt,
           "result": "left" if leave else "missed"}
    if leave:
        rec["left_at"] = leave[0][1]
    return rec


def held(a, disk, tos):
    out = os.path.join(ROOT, "tests", "fixtures", "credits_held.ndjson")
    records = []
    for name, (device, when, length) in HELD.items():
        runs = []
        for i in range(a.runs):
            work = os.path.join(os.path.abspath(a.work), name, "run%d" % i)
            text, grid = Case(work, disk, tos).held(device, when, length)
            _, hits = read(text)
            left = [h for h in hits if h[0] == "leave"]
            then = None
            if left:
                then = "characters" if grid else "player_count"
            runs.append({"case": name, "device": device, "pressed": when,
                         "held_vbls": length,
                         "result": "left" if left else "missed",
                         "left_at": left[0][1] if left else None,
                         "then": then})
            print(json.dumps(runs[-1]), flush=True)
        key = lambda r: (r["result"], r["then"])
        if len({key(r) for r in runs}) != 1:
            sys.exit("credits_sampling_hatari: %s: the runs disagree" % name)
        records.append(runs[0])
    with open(out, "w") as f:
        f.write("".join(json.dumps(r, separators=(",", ":")) + "\n"
                        for r in records))


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--work", required=True)
    ap.add_argument("--runs", type=int, default=2)
    ap.add_argument("--only")
    ap.add_argument("--out", default=os.path.join(
        ROOT, "tests", "fixtures", "credits_sampling.ndjson"))
    ap.add_argument("--held", action="store_true",
                    help="the HELD cases, into credits_held.ndjson")
    a = ap.parse_args()
    disk, tos = sh.asset(collect.DEF_DISK), sh.asset(collect.DEF_TOS)
    if a.held:
        return held(a, disk, tos)
    records = []
    for name, (device, press, release) in CASES.items():
        if a.only and name != a.only:
            continue
        runs = []
        for i in range(a.runs):
            work = os.path.join(os.path.abspath(a.work), name, "run%d" % i)
            text = Case(work, disk, tos).run(device, press, release)
            runs.append(record(name, device, text))
            print(json.dumps(runs[-1]))
        if len({r["result"] for r in runs}) != 1:
            sys.exit("credits_sampling_hatari: %s: the runs disagree" % name)
        records.append(runs[0])
    if not a.only:
        with open(a.out, "w") as f:
            f.write("".join(json.dumps(r, separators=(",", ":")) + "\n"
                            for r in records))


if __name__ == "__main__":
    main()
