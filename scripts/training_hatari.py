#!/usr/bin/env python3
"""The three training stages on Hatari: the reference of
game-modes-and-progression 5.1.

Boots the game, picks TRAINING and the first character, and plays all three
stages, twice: with no input (each runs its minute out) and with random
joystick input. Non-stopping breakpoints log what the
original holds at each stage's set-up and at each event training treats in its
own way; only those values are written, no screen, sound or memory image.

    xvfb-run -a python3 scripts/training_hatari.py --workdir /some/scratch/dir \
        --out tests/fixtures/training_hatari.ndjson

Records are {run, event, <value>...}; see VALUES for the addresses.
"""
import argparse, json, os, random, re, time

import collect

# The first instruction after the named thing.
EVENTS = {
    0x9694: "setup",        # all of $9628's set-up done, the loop about to start
    0xA8CC: "serve_p1",
    0xA9AA: "serve_p2",
    0x9AEA: "mark",         # a target mark goes out
    0x9FB6: "claim",        # player 1's disc on it
    0x9938: "point_p1",
    0x9956: "point_p2",     # a disc on player 1, before the energy
    0x110D6: "racket",      # the third stage's racket point
    0x97EA: "exit",         # the match loop left
    0x11782: "progress",
}

VALUES = [("counter", 0x6AB4, "w"), ("mode", 0x6CA0, "b"), ("opp", 0x6C60, "w"),
          ("stage", 0x6C9E, "w"), ("clock", 0x6C7C, "l"), ("time_up", 0x6C82, "b"),
          ("score_p1", 0x6D12, "w"), ("score_p2", 0x6D92, "w"),
          ("energy_p1", 0x6D16, "w"), ("code_p1", 0x6D1C, "w"),
          ("frames_p1", 0x6D1E, "w"), ("code_p2", 0x6D9A, "w"),
          ("frames_p2", 0x6D9C, "w"), ("discs_p1", 0x6D0A, "w"),
          ("cap_p1", 0x6D0C, "w"), ("discs_p2", 0x6D8A, "w"),
          ("cap_p2", 0x6D8C, "w"), ("p2_in_play", 0x6D2B, "b"),
          ("points", 0x6D14, "w"), ("rating", 0x79C6, "w")]
# [type, hp] of the eight cells of the far bank, then of the near one.
TILES = [("far", 0x759E), ("near", 0x761E)]

# Keys held together: nothing, fire, a direction, or both.
STICK = [(), (), ("Fire",), ("Fire",), ("Up",), ("Down",), ("Left",), ("Right",),
         ("Up", "Fire"), ("Down", "Fire"), ("Left", "Fire"), ("Right", "Fire")]


def commands(pc):
    lines = ["e $%x" % pc]
    lines += ["e ($%x).%s" % (a, s) for _, a, s in VALUES]
    if pc == 0x9694:
        for _, base in TILES:
            for c in range(8):
                lines += ["e ($%x).w" % (base + 8 * c), "e ($%x).w" % (base + 8 * c + 2)]
    return "\n".join(lines) + "\n"


def parse(text):
    vals = [int(v) for v in re.findall(r"#(\d+) \(dec\)", text)]
    i = 0
    while i < len(vals):
        event = EVENTS.get(vals[i])
        n = len(VALUES) + (32 if event == "setup" else 0)
        if event is None or i + n >= len(vals):
            i += 1
            continue
        r = {"event": event}
        for (name, _, size), v in zip(VALUES, vals[i + 1:]):
            r[name] = v & {"b": 0xFF, "w": 0xFFFF, "l": 0xFFFFFFFF}[size]
        r["clock"] = [r["clock"] >> s & 0xFF for s in (24, 16, 8, 0)]
        if event == "setup":
            t = vals[i + 1 + len(VALUES):i + 1 + n]
            r["far"] = [[t[2 * c], t[2 * c + 1]] for c in range(8)]
            r["near"] = [[t[16 + 2 * c], t[17 + 2 * c]] for c in range(8)]
        # Code of another screen can pass these addresses.
        if r["mode"] == 1 and 16 <= r["opp"] <= 18:
            yield r
        i += 1 + n


def run(a, name):
    """One boot and one session of three stages."""
    log = os.path.join(a.workdir, name + ".log")
    h = collect.Hatari(logpath=log, shotdir=os.path.join(a.workdir, "shots"))
    rng = random.Random(a.seed)
    try:
        h.start()
        for pc in EVENTS:
            path = os.path.join(a.workdir, "%x.cmd" % pc)
            with open(path, "w") as f:
                f.write(commands(pc))
            h.dbg_capture("b pc = $%x :trace :quiet :file %s" % (pc, path))
        h.navigate_to_match(mode="training")
        deadline = time.time() + 900
        while time.time() < deadline:
            if name == "random":
                for k in rng.choice(STICK):
                    h.pad.keydown(k)
                h.wait_frames(rng.randint(3, 25))
                h.release()
            else:
                h.wait_frames(250)
            with open(log, errors="replace") as f:
                if sum(r["event"] == "progress" for r in parse(f.read())) >= 3:
                    break
        h.wait_frames(100)
        h.dbg_capture("b all", timeout=30)
    finally:
        h.stop()
    with open(log, errors="replace") as f:
        for r in parse(f.read()):
            yield dict({"run": name}, **r)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--workdir", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--seed", type=int, default=3, help="of the joystick input")
    a = ap.parse_args()
    os.makedirs(a.workdir, exist_ok=True)
    with open(a.out, "w") as out:
        for name in ("idle", "random"):
            for r in run(a, name):
                out.write(json.dumps(r, separators=(",", ":")) + "\n")


if __name__ == "__main__":
    main()
