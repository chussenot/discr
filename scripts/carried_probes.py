#!/usr/bin/env python3
"""What a match's set-up leaves of the renderer memory the opponent reads
(bd discr-1e1.1.1.15).

The set-up chain of match_probes.py is run with --call on the seed with the
near wall's flash slot 0 address ($7718), its third slot's routine ($7738) and
the fourth tile flash slot's list pointer ($76d6) set as a match leaves them,
or zero; each record holds the three longs before and after.

    python3 scripts/carried_probes.py --seed seeds/match_challenge.seed
"""
import argparse, json, os, sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import match_probes as mp  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# address: the value a match leaves (a screen address, $14e1a, a list entry).
WORDS = {0x7718: "00078000", 0x7738: "00014e1a", 0x76D6: "00005e34"}
CASES = [(mode, opponent, used) for mode in (0, 1, 2)
         for opponent in (1, 15) for used in (False, True)]


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", default=os.path.join(
        ROOT, "seeds", "match_challenge.seed"))
    ap.add_argument("--oracle",
                    default=os.path.join(ROOT, "oracle", "disc-oracle"))
    ap.add_argument("--out", default=os.path.join(
        ROOT, "tests", "fixtures", "carried_renderer.ndjson"))
    a = ap.parse_args()
    with open(a.seed, "rb") as f:
        ram = f.read()
    code = (b"".join(mp.jsr(x) for x in mp.CHAIN)
            + bytes.fromhex("42386c8342786c9c") + mp.RTS)   # as at $9682

    def patch(case):
        mode, opponent, used = case

        def f(m):
            m.put(mp.TRAMP, code)
            mp.dirty(m, mode, opponent, 0)
            m.put(mp.DRAW_FLOORS, b"\x4e\x71" * 3)
            for at, value in WORDS.items():
                m.put(at, bytes.fromhex(value) if used else bytes(4))
        return f

    windows = [mp.STATE, (mp.TRAMP, mp.TRAMP + 0x80),
               (mp.DRAW_FLOORS, mp.DRAW_FLOORS + 6)]
    results = mp.call(a, ram, mp.TRAMP, windows, [patch(c) for c in CASES])
    with open(a.out, "w") as f:
        for (mode, opponent, used), (before, after) in zip(CASES, results):
            longs = lambda m: {"%x" % at: bytes(
                m.m[at - m.base:at - m.base + 4]).hex() for at in WORDS}
            f.write(json.dumps(
                {"mode": mode, "opponent": opponent, "before":
                 longs(before[0]), "after": longs(after[0])},
                separators=(",", ":")) + "\n")
    print("carried_probes: %d records -> %s" % (len(CASES), a.out))


if __name__ == "__main__":
    main()
