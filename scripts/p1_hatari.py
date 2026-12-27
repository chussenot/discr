#!/usr/bin/env python3
"""The second opinion on p1_catch.ndjson and p1_run.ndjson (bd
discr-1e1.2.1.11): every one of their twelve runs, from the kept seed with the
joystick scripts of their provenance files, on the oracle and on Hatari, pass
by pass.  See scripts/hatari_replay.py.

    cp tmp/match_challenge.sav "$W"/
    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/p1_hatari.py \
        --state "$W"/match_challenge.sav --work "$W" \
        --disk DISK --tos TOS --out tests/fixtures/p1_hatari.ndjson
"""
import json, os, shlex

import hatari_replay as hr

BASE = ("'40 06' '80 00' '87 0a' '105 00' '159 06' '173 00' '222 09' '230 00' "
        "'800 84' '804 04' '818 00' '840 88' '844 08' '858 00' '880 81' '884 01' '898 00'")
LEFT = ("'905 88' '908 08' '930 81' '935 08' '940 84' '970 04' '980 05' '995 01' "
        "'1018 08' '1043 01' '1076 01' '1085 04' '1110 85'")
RIGHT = "'905 02' '932 85' '942 05' '974 08' '1001 84'"

# (name, events after BASE, frames), in the order of the fixtures' runs; a run's
# rows are the frames its provenance file keeps.
CATCH = [
    ("catch1", "'905 04' '921 06' '939 80' '960 80' '984 00'", 987),
    ("catch2", "'905 01' '915 00' '937 89' '945 00' '971 88' '999 00' '1009 08' '1013 84' "
               "'1035 02' '1055 85' '1080 00' '1101 00' '1122 08' '1134 85'", 1142),
    ("catch3", "'905 01' '926 00' '937 00' '955 89' '973 81'", 989),
    ("catch4", "'905 04' '916 81' '919 04' '929 81' '955 00' '978 08' '1002 88' '1027 02' "
               "'1056 00' '1068 00' '1082 00' '1088 85' '1102 85' '1130 00' '1160 81' "
               "'1179 08' '1190 00' '1207 85' '1218 84' '1239 00' '1265 00' '1288 04'", 1299),
]
RUN = [
    ("run_left_right", LEFT + " '1135 08'", 1148),
    ("run_left_upleft", LEFT + " '1126 05'", 1144),
    ("run_left_none", LEFT + " '1126 00'", 1144),
    ("run_right_right", RIGHT + " '1024 08' '1038 08'", 1043),
    ("run_right_up", RIGHT + " '1015 01'", 1035),
    ("run_right_left", RIGHT + " '1015 04'", 1035),
    ("run_left_noroom", "'905 04' '921 85' '956 89' '962 08' '984 08' '1001 04' '1007 84'", 1013),
    ("run_right_noroom",
     "'905 81' '941 08' '952 00' '986 04' '1013 08' '1047 08' '1079 00' "
     "'1088 84' '1124 08' '1146 04' '1165 88' '1190 08' '1215 04' '1251 88' "
     "'1272 84' '1307 88' '1313 04' '1341 08' '1359 04' '1368 08' '1377 84' "
     "'1394 08' '1417 85' '1432 08'", 1439),
]


# The provenance files' `keep` filters.
KEEP = {
    "catch1": [(943, 986)], "catch2": [(975, 1012), (1108, 1141)], "catch3": [(968, 988)],
    "catch4": [(949, 975), (1135, 1170), (1276, 1298)],
    "run_left_right": [(1106, 1147)], "run_left_upleft": [(1106, 1143)],
    "run_left_none": [(1106, 1143)], "run_right_right": [(994, 1042)],
    "run_right_up": [(994, 1034)], "run_right_left": [(994, 1034)],
    "run_left_noroom": [(1006, 1012)], "run_right_noroom": [(1406, 1438)],
}


def split(path, names):
    """The fixture's rows, run by run: each run's kept frames, in order."""
    rows = [json.loads(l) for l in open(path)]
    out = []
    for name in names:
        want = [f for lo, hi in KEEP[name] for f in range(lo, hi + 1)]
        mine, rows = rows[: len(want)], rows[len(want):]
        assert [r["frame"] for r in mine] == want, (path, name)
        out.append(mine)
    assert not rows, path
    return out


def main():
    a = hr.arguments(__doc__).parse_args()
    runs = []
    for path, table in (("tests/fixtures/p1_catch.ndjson", CATCH),
                        ("tests/fixtures/p1_run.ndjson", RUN)):
        recorded = split(path, [r[0] for r in table])
        runs += [(*r, f) for r, f in zip(table, recorded)]
    with hr.Replayer(a.work, a.state, a.disk, a.tos) as replayer, open(a.out, "w") as out:
        for name, events, frames, fixture in runs:
            if a.names and name not in a.names:
                continue
            script = "".join("j %s 00\n" % e for e in shlex.split(BASE + " " + events))
            covered = {r["frame"] for r in fixture}
            rows, passes, hats = hr.both(replayer, a, name, a.seed, script, frames, out, fixture,
                                         keep=covered)
            # Player 1 and the discs it owns, at every pass the fixture covers:
            # what p1_catch.rs and p1_run.rs compute.
            for mode, hat in hats.items():
                seen, bad, framed = 0, [], 0
                for k, ((frame, o), h) in enumerate(zip(passes, hat)):
                    if frame not in covered:
                        continue
                    seen += 1
                    want, got = hr.decode(o), hr.decode(h)
                    mine = [i for i, d in enumerate(want["disc"]) if d["act"] and d["own"] != 0]
                    w = (want["player"][0], [want["disc"][i] for i in mine])
                    g = (got["player"][0], [got["disc"][i] for i in mine])
                    if hr.per_video_frame(*w) != hr.per_video_frame(*g):
                        bad.append((k, frame))
                    elif w != g:
                        framed += 1
                total = sum(1 for f, _ in passes if f in covered)
                print("  %s %s: player 1 and its discs equal at %d of %d covered passes "
                      "(%d with a cell or countdown byte apart, %d not reached)%s"
                      % (name, mode, seen - len(bad), seen, framed, total - seen,
                                            "; first difference %s" % (bad[0],) if bad else ""))
                hr.write(out, {"run": name, "mode": mode, "covered": total,
                               "reached": seen, "cell_or_countdown_apart": framed,
                               "p1_differs": len(bad),
                               "p1_differs_at": bad[:8]})


if __name__ == "__main__":
    main()
