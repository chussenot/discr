#!/usr/bin/env python3
"""Knock-out, fall and lost-match endings on Hatari (bd discr-1e1.4.1.11).

Boots the game from the floppy, plays one player matches and records, for each,
the match record where the loop is left ($97ea) and the player's points once
`$11782` has run (the result screen, $9514).  No input plays a match: MACDO
stands idle and each case is set up by pokes at the first loop iteration
($969e):

  fall   the floor under one side removed, or under both at once
  energy that side's energy word set to 0, so that the next hit takes it below
  time   the two score words written and the clock run out
  knockout  the far side's down flag ($6d2c) set with its energy at 0, as
         $111c4 would leave them after a hit: MACDO idle never throws

and `rating` is MACDO's points word, written there too: after the match has set
its strengths, before `$11782` reads it.  The case runs twice, in two Hatari
processes, and the fixture is written only if both agree on what it records.

    python3 scripts/results_hatari.py --work /some/scratch/dir \\
        --out tests/fixtures/results_hatari.ndjson
"""
import argparse, json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect
import screens_hatari as screens

P1, P2 = 0x6CA0, 0x6D20
# MACDO's record: the name, and at +8 its points.
RECORD = 0x79BE
# The floor each side stands on, the walk copies of its eight 8-byte tiles
# (`$75d6`, `$7656`).
FLOOR = {1: (0x7656,), 2: (0x75D6,), "both": (0x75D6, 0x7656)}
CHALLENGE, TOURNAMENT, CHAMPIONSHIP = 1, 2, 3

# tag, game type (taps right from TRAINING), the side that ends, how, MACDO's
# points.  The challenge opponent is DOUGH, rated 1024.
CASES = [
    ("fall_win", CHALLENGE, 2, "fall", 0),
    ("energy_loss", CHALLENGE, 1, "energy", 2000),
    ("fall_loss", CHALLENGE, 1, "fall", 2000),
    ("time_loss", CHALLENGE, 1, "time", 2000),
    ("both_fall", CHALLENGE, "both", "fall", 500),
    ("fall_win_over_weaker", CHALLENGE, 2, "fall", 2000),
    ("championship_loss", CHAMPIONSHIP, 1, "fall", 2000),
    ("energy_win", CHALLENGE, 2, "knockout", 0),
    ("tournament_loss", TOURNAMENT, 1, "fall", 2000),
]


def pokes(side, how, rating):
    out = ["w w $%x $%x" % (RECORD + 8, rating)]
    if how == "fall":
        out += ["w l $%x %s" % (at, " ".join(["0"] * 16)) for at in FLOOR[side]]
    elif how == "knockout":
        out += ["w w $%x 0" % (P2 + 0x74), "w b $6d2c $ff"]
    elif how == "energy":
        out.append("w w $%x 0" % (P1 + 0x76 if side == 1 else P2 + 0x74))
    else:
        score = ("$1", "$5") if side == 1 else ("$5", "$1")
        out += ["w w $6d12 %s" % score[0], "w w $6d92 %s" % score[1],
                "w l $6c7c 0", "w b $6c81 0"]
    return out


def match_record(ram):
    """The match as the loop left it."""
    side = lambda base, energy: {
        "state": ram[base + 0x0E], "lost": ram[base + 0x0C], "won": ram[base + 0x0D],
        "energy": screens.be(ram, base + energy, 2), "score": screens.be(ram, base + 0x72, 2)}
    return {"time_up_6c82": ram[0x6C82], "finished_6c83": ram[0x6C83],
            "clock_6c7c": ram[0x6C7C:0x6C80].hex(),
            "p1": side(P1, 0x76), "p2": side(P2, 0x74)}


def ram_at(s, armed, what):
    path = armed[0]
    s.wait_file(path, screens.RAM, what, timeout=900)
    with open(path, "rb") as f:
        return f.read()


def run(work, disk, tos, only=None):
    s = screens.Session(work, disk, tos)
    records = []
    with s.h.start():
        s.h.cmd("hatari-option --frameskips 0")
        s.h.fast_forward(True)
        for step in ({"boot": True}, {"menu": True}, {"tap": "Fire"}, {"wait": 100},
                     {"tap": "Fire"}, {"wait": 100}):
            s.step(step)
        for tag, kind, side, how, rating in CASES:
            if only and tag not in only:
                continue
            print("results_hatari: %s" % tag, file=sys.stderr)
            s.step({"tap": "Right", "times": kind})
            s.step({"tap": "Fire"})
            s.step({"wait": 100})
            if kind == CHALLENGE:
                s.step({"tap": "Right", "times": 8})
                s.step({"tap": "Fire"})
            s.step({"capture": tag + "_versus", "at": "versus"})
            s.arm("pc = $969e", pokes(side, how, rating))
            exit_at = s.arm_capture(tag + "_exit", "pc = $97ea")
            result_at = s.arm_capture(tag, screens.AT["result"])
            s.step({"tap": "Fire"})
            left = ram_at(s, exit_at, tag + " exit")
            shown = ram_at(s, result_at, tag + " result")
            state = screens.game_state(shown)
            records.append({
                "tag": tag, "type_6ca0": state["mode_6ca0"], "opp_6c60": state["opp_6c60"],
                "side": side, "how": how, "points_before": rating,
                "points_after": screens.be(shown, RECORD + 8, 2),
                "exit": match_record(left)})
            print(records[-1], file=sys.stderr)
            s.step({"tap": "Fire"})
            s.step({"wait": 150})
    return records


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--work", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--runs", type=int, default=2)
    ap.add_argument("--disk", default=screens.asset(collect.DEF_DISK))
    ap.add_argument("--tos", default=screens.asset(collect.DEF_TOS))
    ap.add_argument("--only", nargs="+", help="these cases alone, added to --out")
    a = ap.parse_args()
    runs = [run(os.path.join(os.path.abspath(a.work), "run%d" % i), a.disk, a.tos, a.only)
            for i in range(a.runs)]
    # How long a CPU opponent takes is not the same in two boots: what the
    # endings turn on must be.
    # A tournament's opponent is drawn by chance.
    key = lambda r: (r["tag"], r["type_6ca0"],
                     r["opp_6c60"] if r["type_6ca0"] != 3 else None, r["points_after"],
                     r["exit"]["time_up_6c82"], r["exit"]["p1"]["lost"],
                     r["exit"]["p2"]["lost"])
    for other in runs[1:]:
        if list(map(key, other)) != list(map(key, runs[0])):
            sys.exit("results_hatari: the runs differ:\n%r\n%r" % (runs[0], other))
    with open(a.out, "a" if a.only else "w") as f:
        f.write("".join(json.dumps(r, separators=(",", ":")) + "\n" for r in runs[0]))


if __name__ == "__main__":
    main()
