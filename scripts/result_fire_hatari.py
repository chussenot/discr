#!/usr/bin/env python3
"""Fire held from the end of a one player match into what follows (bd
discr-1e1.4.1.27), on Hatari, a joystick in each port as
scripts/menu0_hatari.py sets them up.

Each case is one boot. The match is ended by pokes while it runs: the clock
run out with the scores written, or Escape. Then the joystick is held or
tapped, on the result screen or already in the match, and the program's own
path is logged: an instruction before each waiting loop and after each look
that takes a fire, every joystick byte its handler stores (`$83b8`), each
with the VBL count, `$6c58`, `$6c59` and `$6ca0`.

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/result_fire_hatari.py \\
        --work /some/scratch/dir [--only CASE ...]

Two boots a case (`--only` cases may be booted apart, and the fixture then
written from them with `--reuse`); the fixture is written only if both agree on the events and
the bytes. VBL counts are the first run's, from the last event of the list
`ENDS` (`t0`); a second list holds the other run's.
"""
import argparse, json, os, re, sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect
import menu0_hatari as menu0
import screens_hatari as sh

OUT = os.path.join(sh.ROOT, "tests", "fixtures", "result_fire.ndjson")
# A bound on each boot: eleven minutes of emulated time.
RUN_VBLS = 33000

# Instructions passed once for each screen, never inside a waiting loop.
EVENTS = {
    0x97EA: "match_left",
    0x9510: "result",         # the winner's screen is drawn; $9514 waits
    0x952A: "result_leaving", # ... has seen fire and is faded in
    0x9534: "result_left",    # black
    0x9602: "victory",        # $9606 waits
    0x961C: "victory_leaving",
    0x91BE: "game_types",     # $916c's row, about to be read
    0x91C2: "game_types_chosen",
    0x8D06: "opponents",      # the opponent grid, about to be read
    0x93F6: "versus",         # $93fa waits
    0x9410: "versus_leaving",
    0x9694: "match",          # set up; the loop follows
    0x83B8: "report",         # the handler stores a joystick byte
}
CHALLENGE, TOURNAMENT, CHAMPIONSHIP, TRAINING = 1, 2, 3, 0

# name: game type (taps right from TRAINING), how the match ends, when the
# joystick goes down ("result": once the result screen waits; "match": while
# the match runs), what is pressed, whether it is let go at once (8 VBLs).
CASES = {
    "win_tap": (CHALLENGE, "win", "result", ["Fire"], True),
    "win_held": (CHALLENGE, "win", "result", ["Fire"], False),
    "loss_tap": (CHALLENGE, "loss", "result", ["Fire"], True),
    "loss_held": (CHALLENGE, "loss", "result", ["Fire"], False),
    "win_held_joy2": (CHALLENGE, "win", "result", ["Fire0"], False),
    "win_held_right": (CHALLENGE, "win", "result", ["Right", "Fire"], False),
    "win_held_from_match": (CHALLENGE, "win", "match", ["Fire"], False),
    "victory_tap": (CHAMPIONSHIP, "victory", "result", ["Fire"], True),
    "victory_held": (CHAMPIONSHIP, "victory", "result", ["Fire"], False),
    "round_tap": (CHAMPIONSHIP, "win", "match", ["Fire"], True),
    "round_held": (CHAMPIONSHIP, "win", "match", ["Fire"], False),
    "escape_tap": (CHALLENGE, "escape", "match", ["Fire"], True),
    "escape_held": (CHALLENGE, "escape", "match", ["Fire"], False),
    "training_stage_held": (TRAINING, "win", "match", ["Fire"], False),
    "training_end_tap": (TRAINING, "last", "match", ["Fire"], True),
    "training_end_held": (TRAINING, "last", "match", ["Fire"], False),
}


class Log:
    def __init__(self, s):
        self.s = s
        for pc, name in EVENTS.items():
            path = os.path.join(s.work, "ev_%s.dbg" % name)
            with open(path, "w") as f:
                f.write("evaluate #%d\nevaluate VBL\nm $6c58 2\nm $6ca0 1\n"
                        % (5000000 + pc))
            out = s.h.dbg_capture("b pc = $%x :trace :file %s" % (pc, path))
            if "added" not in out:
                raise ValueError("Hatari refused breakpoint $%x: %s" % (pc, out))
        self.start = os.path.getsize(s.h.logpath)

    def events(self):
        with open(self.s.h.logpath, errors="replace") as f:
            f.seek(self.start)
            text = f.read()
        found = []
        for part in re.split(r"(?=#5\d{6} \(dec\))", text):
            m = re.match(r"#(5\d{6}) \(dec\)", part)
            if not m:
                continue
            vbl = collect.Hatari._DEC.search(part[m.end():])
            joy = re.search(r"^0*6C58: ([0-9a-f]{2}) ([0-9a-f]{2})", part, re.M | re.I)
            mode = re.search(r"^0*6CA0: ([0-9a-f]{2})", part, re.M | re.I)
            if vbl and joy and mode:
                found.append([EVENTS[int(m.group(1)) - 5000000], int(vbl.group(1)),
                              int(joy.group(1), 16), int(joy.group(2), 16),
                              int(mode.group(1), 16)])
        return found

    def wait(self, name, after=0, frames=6000):
        """Run until the `after`+1th event `name`; its index."""
        for _ in range(frames // 20):
            seen = [i for i, e in enumerate(self.events()) if e[0] == name]
            if len(seen) > after:
                return seen[after]
            self.s.h.wait_frames(20)
        raise collect.Timeout("never reached: %s" % name)


def drive(s, case):
    kind, how, when, keys, tap = CASES[case]
    for step in ({"boot": True}, {"menu": True}, {"tap": "Fire"}, {"wait": 100},
                 {"tap": "Fire"}, {"wait": 100}):
        s.step(step)
    log = Log(s)
    if kind:
        s.step({"tap": "Right", "times": kind})
    s.step({"tap": "Fire"})
    s.step({"wait": 150})
    if kind == CHALLENGE:
        s.step({"tap": "Fire"})
    if kind != TRAINING:
        log.wait("versus")
        s.step({"wait": 100})
        s.step({"tap": "Fire"})
    log.wait("match")
    h = s.h
    h.wait_frames(60)
    h.fast_forward(False)

    def press():
        for k in keys:
            h.pad.keydown(k)
        if tap:
            h.wait_frames(8)
            for k in keys:
                h.pad.keyup(k)
        h.wait_frames(8)

    mark = len(log.events())
    if when == "match":
        press()
        h.wait_frames(30)
    if how == "escape":
        h.cmd("hatari-event keydown 0x01")
        h.wait_frames(8)
        h.cmd("hatari-event keyup 0x01")
    else:
        if how == "victory":
            h.dbg_capture("w w $6c60 $f")
        if how == "last":
            h.dbg_capture("w w $6c9e $2")
        score = ("$1", "$5") if how == "loss" else ("$5", "$1")
        for command in ("w w $6d12 %s" % score[0], "w w $6d92 %s" % score[1],
                        "w l $6c7c 0", "w b $6c81 0"):
            h.dbg_capture(command)
    log.wait("match_left")
    if when == "result":
        log.wait("victory" if how == "victory" else "result")
        h.wait_frames(60)
        press()
    # The floppy is read before the next screen: up to 300 VBLs, and the
    # screen after that fades in and out in under 100.
    h.fast_forward(True)
    h.wait_frames(1200)
    return mark, log.events()


# What `t0` is counted from: the first of these after the joystick is set up.
ENDS = ("result_leaving", "victory_leaving", "match_left")


def run(case, work, disk, tos, reuse=False):
    kept = os.path.join(work, "events.json")
    if reuse and os.path.exists(kept):
        with open(kept) as f:
            return counted(*json.load(f))
    os.makedirs(work, exist_ok=True)
    menu0.config(work)
    s = sh.Session(work, disk, tos, run_vbls=RUN_VBLS)
    root, collect.ROOT = collect.ROOT, work
    try:
        s.h.start()
        collect.ROOT = root
        s.h.cmd("hatari-option --frameskips 0")
        s.h.fast_forward(True)
        mark, events = drive(s, case)
    finally:
        collect.ROOT = root
        s.h.stop()
    with open(kept, "w") as f:
        json.dump([mark, events], f)
    return counted(mark, events)


def counted(mark, events):
    events = events[mark:]
    t0 = next(e[1] for e in events if e[0] in ENDS)
    return [[e[0], e[1] - t0] + e[2:] for e in events]


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--work", required=True)
    ap.add_argument("--out", default=OUT)
    ap.add_argument("--only", nargs="+")
    ap.add_argument("--runs", type=int, default=2)
    ap.add_argument("--reuse", action="store_true",
                    help="take the boots already in --work instead of booting")
    a = ap.parse_args()
    disk, tos = sh.asset(collect.DEF_DISK), sh.asset(collect.DEF_TOS)
    records, bad = [], []
    for case in a.only or CASES:
        runs = [run(case, os.path.join(os.path.abspath(a.work), case, "run%d" % i),
                    disk, tos, a.reuse) for i in range(a.runs)]
        kind, how, when, keys, tap = CASES[case]
        rec = {"case": case, "type": kind, "ended": how, "pressed_on": when,
               "keys": keys, "released": tap,
               "events": [e[:1] + e[2:] for e in runs[0]],
               "vbls": [[e[1] for e in r] for r in runs]}
        same = all([e[:1] + e[2:] for e in r] == rec["events"] for r in runs)
        print(case, "same" if same else "RUNS DIFFER",
              [[e[0], e[1]] + e[2:] for e in runs[0]], flush=True)
        if not same:
            print(case, "other", runs[1:], flush=True)
            bad.append(case)
        records.append(rec)
    if bad:
        sys.exit("result_fire_hatari: the runs disagree: %s" % ", ".join(bad))
    if not a.only:
        with open(a.out, "w") as f:
            f.write("".join(json.dumps(r, separators=(",", ":")) + "\n"
                            for r in records))


if __name__ == "__main__":
    main()
