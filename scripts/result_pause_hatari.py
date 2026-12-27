#!/usr/bin/env python3
"""How long the screen stays black after a result screen, the floppy read at its
own speed (bd discr-1e1.4.1.25), and what a fire does meanwhile, on Hatari.

Each case is one boot: a match ended by pokes while it runs (or by Escape), the
result screen left with fire, and the program's path logged with the VBL count:
when the screen is black, when the next one starts to fade in, when it first
reads the controls, every joystick byte stored. `hatari-option --fastfdc off` is
given before the match ends (the harness starts with the fast floppy on).

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/result_pause_hatari.py \\
        --work /some/scratch/dir [--only CASE ...]

Three boots a case, up to three cases at once if each is its own process
(`--only CASE`, one `--work`); the fixture is then written with `--reuse`,
which boots nothing. It is written only if the boots of every case agree on the
events and the bytes; the VBL counts are kept, one list a boot.
"""
import argparse, json, os, re, sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect
import menu0_hatari as menu0
import screens_hatari as sh

OUT = os.path.join(sh.ROOT, "tests", "fixtures", "result_pause.ndjson")
# A bound on each boot: twenty minutes of emulated time.
RUN_VBLS = 60000
BOOTS = 3

# Instructions passed once for each screen (or card), never inside a wait.
EVENTS = {
    0x97EA: "match_left",
    0x980E: "wiped",            # the court is wiped and the colours black
    0x9510: "result",           # the winner's screen; $9514 waits
    0x9534: "result_left",      # black
    0x9602: "victory",          # $9606 waits
    0x9626: "victory_left",     # black
    0x91B0: "game_types_fade",  # drawn, its fade in starts
    0x91BE: "game_types",       # its row is read from here
    0x11F94: "credits_fade",    # the logo drawn, its fade in starts
    0x9564: "credits_look",     # a card held: the controls are read from here
    0x93F6: "versus",           # the versus screen's fade in; read at once
    0x83B8: "report",           # the handler has stored a joystick byte
}

# name: the game, how it ends, what the joystick does. "held": fire down on the
# result screen and kept down. "let_go": the same, up 50 VBLs into the black.
# "press": tapped on the result screen, down again 50 VBLs into the black.
CASES = {
    "win": ("challenge", "win", "held"),
    "loss": ("challenge", "loss", "held"),
    "victory": ("championship", "victory", "held"),
    "win_let_go": ("challenge", "win", "let_go"),
    "win_press": ("challenge", "win", "press"),
    "two": ("two", "win", "held"),
    "two_let_go": ("two", "win", "let_go"),
    "escape": ("challenge", "escape", None),
    "training_end": ("training", "last", None),
    "round": ("championship", "win", None),
    "two_round": ("two", "round", None),
}


def arm(s):
    for pc, name in EVENTS.items():
        path = os.path.join(s.work, "ev_%s.dbg" % name)
        with open(path, "w") as f:
            f.write("evaluate #%d\nevaluate VBL\nm $6c58 2\n" % (5000000 + pc))
        out = s.h.dbg_capture("b pc = $%x :trace :file %s" % (pc, path))
        if "added" not in out:
            raise ValueError("Hatari refused breakpoint $%x: %s" % (pc, out))


def parse(path):
    with open(path, errors="replace") as f:
        text = f.read()
    events = []
    for part in re.split(r"(?=#5\d{6} \(dec\))", text):
        m = re.match(r"#(5\d{6}) \(dec\)", part)
        if not m:
            continue
        vbl = collect.Hatari._DEC.search(part[m.end():])
        joy = re.search(r"^0*6C58: ([0-9a-f]{2}) ([0-9a-f]{2})", part, re.M | re.I)
        if vbl and joy:
            events.append([EVENTS[int(m.group(1)) - 5000000], int(vbl.group(1)),
                           int(joy.group(1), 16), int(joy.group(2), 16)])
    return events


def wait(s, name, after=0, frames=8000):
    """Run until the `after`+1th event `name`."""
    for _ in range(frames // 10):
        if sum(e[0] == name for e in parse(s.h.logpath)) > after:
            return
        s.h.wait_frames(10)
    raise collect.Timeout("never reached: %s" % name)


def end_match(h, how, scores=("$5", "$1")):
    if how == "escape":
        h.cmd("hatari-event keydown 0x01")
        h.wait_frames(8)
        h.cmd("hatari-event keyup 0x01")
        return
    if how == "victory":
        h.dbg_capture("w w $6c60 $f")
    if how == "last":
        h.dbg_capture("w w $6c9e $2")
    if how == "loss":
        scores = scores[::-1]
    for command in ("w w $6d12 %s" % scores[0], "w w $6d92 %s" % scores[1],
                    "w l $6c7c 0", "w b $6c81 0"):
        h.dbg_capture(command)


def drive(s, case):
    game, how, stick = CASES[case]
    s.boot()
    s.menu()
    arm(s)
    steps = {"challenge": [("Fire",), ("Fire",), ("Right",), ("Fire",), ("Fire",)],
             "championship": [("Fire",), ("Fire",), ("Right",), ("Right",),
                              ("Right",), ("Fire",)],
             "training": [("Fire",), ("Fire",), ("Fire",)],
             "two": [("Right",), ("Fire",), ("Fire",), ("Fire0",)]}[game]
    for (key,) in steps:
        s.step({"tap": key})
        s.step({"wait": 150})
    h = s.h
    if game != "training":
        wait(s, "versus")
        h.wait_frames(100)
        s.step({"tap": "Fire"})
    h.wait_frames(300)
    h.cmd("hatari-option --fastfdc off")
    if game == "two" and how == "win":
        # The sides are exchanged after a match: the same player wins both.
        end_match(h, "win")
        wait(s, "versus", 1)
        h.wait_frames(100)
        s.step({"tap": "Fire"})
        h.wait_frames(300)
        end_match(h, "win", ("$1", "$5"))
    else:
        end_match(h, "win" if how == "round" else how)
    if stick:
        result = "victory" if how == "victory" else "result"
        wait(s, result)
        h.wait_frames(60)
        h.fast_forward(False)
        h.pad.keydown("Fire")
        if stick == "press":
            h.wait_frames(8)
            h.pad.keyup("Fire")
        if stick != "held":
            wait(s, result + "_left")
            h.wait_frames(50)
            (h.pad.keyup if stick == "let_go" else h.pad.keydown)("Fire")
        h.fast_forward(True)
    h.wait_frames(1500)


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
    """The events from the last match's end to the next screen's first read."""
    kept = os.path.join(work, "events.json")
    if reuse and os.path.exists(kept):
        with open(kept) as f:
            events = json.load(f)
    else:
        events = boot(case, work, disk, tos)
        with open(kept, "w") as f:
            json.dump(events, f)
    start = max(i for i, e in enumerate(events) if e[0] == "match_left")
    if CASES[case][1] == "round":
        start = next(i for i, e in enumerate(events) if e[0] == "match_left")
    events = events[start:]
    reads = ("game_types", "credits_look", "versus")
    end = next(i for i, e in enumerate(events) if e[0] in reads)
    events = events[:end + 1]
    t0 = next(e[1] for e in events
              if e[0] in ("result_left", "victory_left", "wiped")
              and (e[0] != "wiped" or CASES[case][2] is None))
    return [e[:1] + e[2:] for e in events], [e[1] - t0 for e in events]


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
                    disk, tos, a.reuse) for i in range(BOOTS)]
        game, how, stick = CASES[case]
        same = all(r[0] == runs[0][0] for r in runs)
        print(case, "same" if same else "RUNS DIFFER", [r[1] for r in runs],
              [e[0] + ":%02x" % e[1] for e in runs[0][0]], flush=True)
        if not same:
            print(case, [r[0] for r in runs], flush=True)
            bad.append(case)
        records.append({"case": case, "game": game, "ended": how, "stick": stick,
                        "events": runs[0][0], "vbls": [r[1] for r in runs]})
    if bad:
        sys.exit("result_pause_hatari: the runs disagree: %s" % ", ".join(bad))
    if not a.only:
        with open(a.out, "w") as f:
            f.write("".join(json.dumps(r, separators=(",", ":")) + "\n"
                            for r in records))


if __name__ == "__main__":
    main()
