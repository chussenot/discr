#!/usr/bin/env python3
"""The fire that leaves a versus screen reached from the menus, in the match
(bd discr-1e1.4.1.29), on Hatari, a joystick in each port as
scripts/menu0_hatari.py sets them up.

Each case is one boot: the menus to the versus screen (a one player challenge,
or two players), then the joystick pressed there and let go 8 VBLs later, or
held. Logged: every joystick byte the handler stores and, at the top of each
of the match loop's first 120 iterations (`$969e`), `$6c58`, `$6c59` and
player one's x, y, state and discs out, kept where one of them changes.

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/versus_fire_hatari.py \\
        --work /some/scratch/dir [--only CASE ...]

Two boots a case, up to three cases at once if each is its own process
(`--only CASE`, one `--work`); the fixture is then written with `--reuse`,
which boots nothing. It is written only if both boots of every case agree on
everything but VBL counts.
"""
import argparse, json, os, re, sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect
import menu0_hatari as menu0
import screens_hatari as sh

OUT = os.path.join(sh.ROOT, "tests", "fixtures", "versus_fire.ndjson")
# A bound on each boot: eleven minutes of emulated time.
RUN_VBLS = 33000
# Iterations of the match loop kept.
PASSES = 120

EVENTS = {
    0x93F6: "versus",          # $93fa waits
    0x9410: "versus_leaving",  # fire seen and faded in
    0x9694: "match",           # set up; the loop follows
    0x969E: "pass",            # the top of an iteration
    0x83B8: "report",          # the handler has stored a joystick byte
}

# name: two players, the keys pressed on the versus screen, whether they are
# let go at once.
CASES = {
    "one_tap": (False, ["Fire"], True),
    "one_held": (False, ["Fire"], False),
    "one_held_left": (False, ["Left", "Fire"], False),
    "one_held_joy2": (False, ["Fire0"], False),
    "two_tap": (True, ["Fire"], True),
    "two_held": (True, ["Fire"], False),
    "two_tap_joy2": (True, ["Fire0"], True),
    "two_held_joy2": (True, ["Fire0"], False),
}


def arm(s):
    for pc, name in EVENTS.items():
        path = os.path.join(s.work, "ev_%s.dbg" % name)
        with open(path, "w") as f:
            f.write("evaluate #%d\nevaluate VBL\nm $6c58 2\n" % (5000000 + pc))
            if name == "pass":
                f.write("m $6ca2 6\nm $6cae 1\nm $6d0a 2\n"
                        "m $6d22 6\nm $6d2e 1\nm $6d8a 2\n")
        out = s.h.dbg_capture("b pc = $%x :trace :file %s" % (pc, path))
        if "added" not in out:
            raise ValueError("Hatari refused breakpoint $%x: %s" % (pc, out))


def dumped(part, address, n):
    """The `n` bytes `m` printed from `address`."""
    m = re.search(r"^0*%X:((?: [0-9a-f]{2}){%d})" % (address, n), part, re.M | re.I)
    return bytes.fromhex(m.group(1).replace(" ", "")) if m else None


def parse(path):
    with open(path, errors="replace") as f:
        text = f.read()
    events = []
    for part in re.split(r"(?=#5\d{6} \(dec\))", text):
        m = re.match(r"#(5\d{6}) \(dec\)", part)
        if not m:
            continue
        name = EVENTS[int(m.group(1)) - 5000000]
        vbl = collect.Hatari._DEC.search(part[m.end():])
        joy = dumped(part, 0x6C58, 2)
        if not vbl or joy is None:
            continue
        event = [name, int(vbl.group(1)), joy[0], joy[1]]
        if name == "pass":
            for xy, state, out in ((0x6CA2, 0x6CAE, 0x6D0A), (0x6D22, 0x6D2E, 0x6D8A)):
                at = dumped(part, xy, 6)
                st, discs = dumped(part, state, 1), dumped(part, out, 2)
                if at is None or st is None or discs is None:
                    break
                event.append([int.from_bytes(at[:2], "big"), int.from_bytes(at[4:], "big"),
                              st[0], int.from_bytes(discs, "big")])
            if len(event) != 6:
                continue
        events.append(event)
    return events


def seen(s, name, frames=6000):
    for _ in range(frames // 20):
        events = parse(s.h.logpath)
        if any(e[0] == name for e in events):
            return
        s.h.wait_frames(20)
    raise collect.Timeout("never reached: %s" % name)


def drive(s, case):
    two, keys, tap = CASES[case]
    steps = [{"boot": True}, {"menu": True}]
    if two:
        steps += [{"tap": "Right"}, {"tap": "Fire"}, {"wait": 100},
                  {"tap": "Fire"}, {"wait": 100}, {"tap": "Fire0"}]
    else:
        steps += [{"tap": "Fire"}, {"wait": 100}, {"tap": "Fire"}, {"wait": 100},
                  {"tap": "Right"}, {"tap": "Fire"}, {"wait": 150}]
    for step in steps:
        s.step(step)
    arm(s)
    if not two:
        s.step({"tap": "Fire"})  # the opponent
    seen(s, "versus")
    h = s.h
    h.wait_frames(100)
    h.fast_forward(False)
    for k in keys:
        h.pad.keydown(k)
    if tap:
        h.wait_frames(8)
        for k in keys:
            h.pad.keyup(k)
    h.wait_frames(8)
    h.fast_forward(True)
    seen(s, "match")
    h.wait_frames(500)


def boot(case, work, disk, tos):
    os.makedirs(work, exist_ok=True)
    menu0.config(work)
    s = sh.Session(work, disk, tos, run_vbls=RUN_VBLS)
    root, collect.ROOT = collect.ROOT, work
    try:
        s.h.start()
        collect.ROOT = root
        s.h.cmd("hatari-option --frameskips 0")
        s.h.fast_forward(True)
        drive(s, case)
    finally:
        collect.ROOT = root
        s.h.stop()
    return parse(s.h.logpath)


def run(case, work, disk, tos, reuse):
    kept = os.path.join(work, "events.json")
    if reuse and os.path.exists(kept):
        with open(kept) as f:
            events = json.load(f)
    else:
        events = boot(case, work, disk, tos)
        with open(kept, "w") as f:
            json.dump(events, f)
    # From the versus screen, up to the last iteration kept.
    events = events[next(i for i, e in enumerate(events) if e[0] == "versus"):]
    passes = [i for i, e in enumerate(events) if e[0] == "pass"]
    if len(passes) < PASSES:
        sys.exit("versus_fire_hatari: %s: %d iterations" % (case, len(passes)))
    events = events[:passes[PASSES - 1] + 1]
    t0 = next(e[1] for e in events if e[0] == "match")
    # Iterations are kept where something changes; their numbers, from 1,
    # apart: against the computer they can differ by one between two boots.
    # The second player's record is left out, and the loop is cut before the
    # computer's first disc can reach player one.
    kept, vbls, numbers, n, last = [], [], [], 0, None
    for e in events:
        if e[0] != "pass":
            row = e[:1] + e[2:]
        else:
            n += 1
            row = ["pass", e[2], e[3], e[4]]
            if row == last:
                continue
            last = row
            numbers.append(n)
        kept.append(row)
        vbls.append(e[1] - t0)
    return kept, vbls, numbers


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--work", required=True)
    ap.add_argument("--out", default=OUT)
    ap.add_argument("--only", nargs="+")
    ap.add_argument("--reuse", action="store_true",
                    help="take the boots already in --work instead of booting")
    a = ap.parse_args()
    disk, tos = sh.asset(collect.DEF_DISK), sh.asset(collect.DEF_TOS)
    records, bad = [], []
    for case in a.only or CASES:
        runs = [run(case, os.path.join(os.path.abspath(a.work), case, "run%d" % i),
                    disk, tos, a.reuse) for i in (0, 1)]
        two, keys, tap = CASES[case]
        same = runs[0][0] == runs[1][0]
        print(case, "same" if same else "RUNS DIFFER", flush=True)
        if not same:
            bad.append(case)
        records.append({"case": case, "two": two, "keys": keys, "released": tap,
                        "events": runs[0][0], "vbls": [r[1] for r in runs],
                        "iterations": [r[2] for r in runs]})
    if bad:
        sys.exit("versus_fire_hatari: the runs disagree: %s" % ", ".join(bad))
    if not a.only:
        with open(a.out, "w") as f:
            f.write("".join(json.dumps(r, separators=(",", ":")) + "\n"
                            for r in records))


if __name__ == "__main__":
    main()
