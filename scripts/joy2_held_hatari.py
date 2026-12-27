#!/usr/bin/env python3
"""Joystick 2's fire held past the title and past the credits (bd
discr-1e1.4.1.26), on Hatari, with a real joystick in each port as
scripts/menu0_hatari.py sets them up.

Case `title`: joystick 2's fire goes down on the title and stays.  Recorded:
whether that leaves the title; then Space leaves it, and whether card 0 of the
credits is left, and by what bytes.  Case `hold`: it goes down while card 0 is
held and stays; joystick 1 then chooses TWO PLAYERS and the first character.
Recorded: the screen after the credits, and whether the second player's grid
takes the fire that is still held.  Cases `result_joy1` and `result_joy2`: a
two player game is played to its result screen (matches ended by the clock),
and the fire that leaves that screen stays down: whether card 0 of the credits
that follow is left, and which screen comes.

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/joy2_held_hatari.py \
        --work /some/scratch/dir

Two boots a case; the fixture is written only if both agree.
"""
import argparse, json, os, sys, time

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect
import menu0_hatari as menu0
import screens_hatari as sh

OUT = os.path.join(sh.ROOT, "tests", "fixtures", "joy2_held.ndjson")
import results_hatari as results

# A bound on each boot: eleven minutes of emulated time.
RUN_VBLS = 33000
CARD = "pc = $9568"
ROW = "pc = $922c && d3 & $ffff = 5 && a5 = $6064"
GRID1 = "pc = $8e12 && a2 = $6c58"
GRID2 = "pc = $8e12 && a2 = $6c59"
TAKEN2 = "pc = $8f0a && a2 = $6c59"


def seen(s, path, seconds):
    deadline = time.time() + seconds
    while time.time() < deadline:
        if os.path.exists(path) and os.path.getsize(path) == 0x100:
            return True
        time.sleep(0.05)
    return False


def byte(s, address):
    ram = os.path.join(s.work, "byte.bin")
    s.h.dump(ram, address, address + 1)
    with open(ram, "rb") as f:
        return f.read()[0]


def tap(s, key):
    s.h.pad.keydown(key)
    s.h.wait_frames(8)
    s.h.pad.keyup(key)
    s.h.wait_frames(100)


def two_player_game(s):
    """TWO PLAYERS, both characters, two matches to the clock, to the result."""
    for step in ({"menu": True}, {"tap": "Right"}, {"tap": "Fire"}, {"wait": 100},
                 {"tap": "Fire"}, {"wait": 100}, {"tap": "Fire0"}, {"wait": 100}):
        s.step(step)
    for match in (1, 2):
        s.step({"capture": "versus%d" % match, "at": "versus"})
        # The sides are exchanged after a match, so the same player wins both.
        s.arm("pc = $969e", results.pokes(match, "time", 0)[1:])
        s.step({"tap": "Fire"})
    done = s.arm(sh.AT["result"], [])
    s.wait_file(done, 0x100, "the result screen")
    s.h.wait_frames(50)


def after_result(s, rec, key):
    s.h.fast_forward(False)
    card = s.arm(CARD, [])
    left = s.arm("pc = $95a0", [])
    row = s.arm(ROW, [])
    grid1 = s.arm(GRID1, [])
    s.h.pad.keydown(key)
    s.wait_file(card, 0x100, "the credits")
    rec["card0_left"] = seen(s, left, 12)
    # The floppy is read before the menu: give it 600 VBLs.
    s.h.wait_frames(600)
    rec["then"] = ("characters" if os.path.exists(grid1) else
                   "player_count" if os.path.exists(row) else None)
    return rec


def run(case, work, disk, tos):
    os.makedirs(work, exist_ok=True)
    menu0.config(work)
    s = sh.Session(work, disk, tos, run_vbls=RUN_VBLS)
    root, collect.ROOT = collect.ROOT, work
    rec = {"case": case}
    try:
        s.h.start()
        collect.ROOT = root
        s.h.cmd("hatari-option --frameskips 0")
        s.h.fast_forward(True)
        s.boot()
        if case.startswith("result"):
            two_player_game(s)
            return after_result(s, rec, "Fire" if case == "result_joy1" else "Fire0")
        title = s.arm("pc = $2e32 && d0 & $ffff = 5", [])
        s.wait_file(title, 0x100, "the title")
        card = s.arm(CARD, [])
        left = s.arm("pc = $95a0", [])
        row = s.arm(ROW, [])
        grid1 = s.arm(GRID1, [])
        s.h.fast_forward(False)
        if case == "title":
            s.h.pad.keydown("Fire0")
            # Two turns of the title take 600 VBLs.
            s.h.wait_frames(700)
            rec["title_left_by_joy2"] = os.path.exists(card)
            while not os.path.exists(card):
                s.key(57, 8)
                s.h.fast_forward(False)
            rec["card0_left"] = seen(s, left, 12)
            s.h.wait_frames(150)
            rec["then"] = ("characters" if os.path.exists(grid1) else
                           "player_count" if os.path.exists(row) else None)
            rec["6c58"], rec["6c59"] = byte(s, 0x6C58), byte(s, 0x6C59)
            return rec
        while not os.path.exists(card):
            s.key(57, 8)
            s.h.fast_forward(False)
        s.h.wait_frames(20)
        s.h.pad.keydown("Fire0")
        rec["card0_left"] = seen(s, left, 12)
        s.h.wait_frames(150)
        rec["then"] = ("characters" if os.path.exists(grid1) else
                       "player_count" if os.path.exists(row) else None)
        rec["6c59_at_row"] = byte(s, 0x6C59)
        taken = s.arm(TAKEN2, [])
        grid2 = s.arm(GRID2, [])
        tap(s, "Right")
        tap(s, "Fire")
        s.wait_file(grid1, 0x100, "the first grid")
        s.h.wait_frames(50)
        tap(s, "Fire")
        rec["second_grid"] = seen(s, grid2, 12)
        rec["second_grid_takes_the_held_fire"] = seen(s, taken, 6)
        return rec
    finally:
        collect.ROOT = root
        s.h.stop()


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--work", required=True)
    ap.add_argument("--out", default=OUT)
    ap.add_argument("--only")
    a = ap.parse_args()
    disk, tos = sh.asset(collect.DEF_DISK), sh.asset(collect.DEF_TOS)
    records = []
    for case in ("title", "hold", "result_joy1", "result_joy2"):
        if a.only and case != a.only:
            continue
        runs = [run(case, os.path.join(os.path.abspath(a.work), case, "run%d" % i),
                    disk, tos) for i in (0, 1)]
        print(runs, flush=True)
        if runs[0] != runs[1]:
            sys.exit("joy2_held_hatari: %s: the runs disagree" % case)
        records.append(runs[0])
    if not a.only:
        with open(a.out, "w") as f:
            f.write("".join(json.dumps(r, separators=(",", ":")) + "\n"
                            for r in records))


if __name__ == "__main__":
    main()
