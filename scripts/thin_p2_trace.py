#!/usr/bin/env python3
"""Thin an oracle trace to what a replay of player 2's handlers reads.

    thin_p2_trace.py full.ndjson thin.ndjson

One line per frame, every frame kept:
  f frame, u update passes, o outer iterations, j / a the input byte of each pass,
  p  both players: x y facing state cell anim x_delta box[4] energy discs_out
     disc_cap reach throw_dk throw_mag
  d  the slots with a non-zero activity byte: slot wx wy wz vx vy flag act own
     hook dmg (an absent slot is empty)
  h  the opponent's held power `$6d9a`, only on frames where it is not zero
  g / b  the two tile banks, only on frames where they differ from the last line
"""
import json
import sys

PLAYER = ("x", "y", "facing", "state", "cell", "anim", "x_delta")
TAIL = ("energy", "discs_out", "disc_cap", "reach", "throw_dk", "throw_mag")
DISC = ("wx", "wy", "wz", "vx", "vy", "flag", "act", "own", "hook", "dmg")


def main(src, dst):
    last = {}
    with open(src) as inp, open(dst, "w") as out:
        for line in inp:
            r = json.loads(line)
            row = {
                "f": r["frame"],
                "u": r["updates"],
                "o": r["outer"],
                "j": r["pass_joy"],
                "a": r["pass_ai"],
                "p": [[p[k] for k in PLAYER] + p["box"] + [p[k] for k in TAIL] for p in r["player"]],
                "d": [[i] + [d[k] for k in DISC] for i, d in enumerate(r["disc"]) if d["act"]],
            }
            if r["bonus_6d9a"]:
                row["h"] = r["bonus_6d9a"]
            for short, key in (("g", "grid"), ("b", "banks")):
                if r[key] != last.get(key):
                    row[short] = last[key] = r[key]
            out.write(json.dumps(row, separators=(",", ":")) + "\n")


if __name__ == "__main__":
    main(*sys.argv[1:])
