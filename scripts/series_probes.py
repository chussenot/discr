#!/usr/bin/env python3
"""Every two-player series as the original plays it on, match by match
(game-modes-and-progression 6.1).

`mode_probes.py` runs `$11782` on single states.  Here the states are chained:
the series starts with MACDO's record in `$6d18` and YEYE's in `$6d96`, and
what one call leaves in `$6c96`..`$6d96` is what the next is run on, for each
result of each match, until the series ends or LONGEST matches are played.
That gives, for every order of wins, who stands on which side (`$6d18` is the
near court's record) and which joystick each side follows (`$6c97`,
`$10ed4`), from the original's own routine.  The result screen (`$942c`) is
replaced by a stub that notes it was reached.

    python3 scripts/series_probes.py --seed seeds/match_challenge.seed \\
        --oracle oracle/disc-oracle --out tests/fixtures/series.ndjson
"""
import argparse, os, struct, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from match_probes import RTS, TRAMP, call, jsr, write  # noqa: E402
from mode_probes import MARK, PLAYERS, STATE, long, pl, stub  # noqa: E402

LONGEST = 8
RECORDS = [PLAYERS, PLAYERS + 32]   # MACDO, YEYE
NAMES = ["MACDO", "YEYE"]


def records(a, ram):
    code = jsr(0x11782) + b"\x33\xc0" + struct.pack(">I", MARK + 2) + RTS  # move.w d0

    def patch(c):
        def f(m):
            m.put(TRAMP, code)
            m.put(MARK, bytes(4))
            m.put(0x942C, stub(1))              # the result screen
            m.pb(0x6C96, 0xFF)
            m.pb(0x6CA0, 0)
            pl(RECORDS[NAMES.index(c["side_one"])], m, 0x6D18)
            pl(RECORDS[1 - NAMES.index(c["side_one"])], m, 0x6D96)
            m.pw(0x6C98, c["series"][0])
            m.pw(0x6C9A, c["series"][1])
            m.pb(0x6C97, c["swapped"])
            m.pb(0x6CAD, c["won"])
            m.pb(0x6C5A, c["escaped"])
        return f

    windows = [STATE, (TRAMP, TRAMP + 0x80), (0x942C, 0x9436)]
    states = [{"series": [0, 0], "swapped": 0, "side_one": "MACDO"}]
    for played in range(LONGEST):
        cases = [dict(s, played=played, won=w, escaped=e)
                 for s in states for w in (0, 0xFF) for e in (0, 0xFF)]
        states = []
        results = call(a, ram, TRAMP, windows, [patch(c) for c in cases])
        for c, (_, out) in zip(cases, results):
            m, scratch = out[0], out[1]
            d0 = struct.unpack_from(">H", scratch.m, MARK + 2 - TRAMP)[0]
            assert d0 in (0, 0xFFFF), (c, d0)
            after = {"series": [m.w(0x6C98), m.w(0x6C9A)], "swapped": m.b(0x6C97),
                     "side_one": NAMES[RECORDS.index(long(m, 0x6D18))]}
            side_two = NAMES[RECORDS.index(long(m, 0x6D96))]
            assert side_two != after["side_one"], c
            yield dict(c, next_match=d0 == 0, screen=scratch.b(MARK) == 1,
                       out_won=m.b(0x6CAD), out=after)
            if d0 == 0 and after not in states:
                states.append(after)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", required=True)
    ap.add_argument("--oracle", default="./oracle/disc-oracle")
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    write(a.out, list(records(a, open(a.seed, "rb").read())))


if __name__ == "__main__":
    main()
