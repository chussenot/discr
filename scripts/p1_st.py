#!/usr/bin/env python3
"""Player 1's throws, catches and running throws under ST timing (bd
discr-1e1.1.2.20): `p1_throw_st`, `p1_catch_st` and `p1_run_st`.

The legacy scripts (`p1_*.provenance.md`) earn player 1 nothing under this
timing: it is out of the match by frame 282.  Every run here starts with the
same programme (PREFIX), found by evolving random ones until player 1 held a
cap of three discs, and continues with a random one that does what the run is
kept for.  A window is the frames kept of a run; it starts with player 1 idle,
which the replay needs.  Oracle only, not compared with Hatari.

    python3 scripts/p1_st.py --seed seeds/match_challenge.seed \\
        --oracle oracle/disc-oracle --out tests/fixtures
"""
import argparse, hashlib, json, pathlib, subprocess, tempfile

from oracle_timing import ST  # reports/main-loop-pacing.md section 7

PREFIX = (
    "1:88 30:84 37:00 49:08 66:80 81:81 97:04 115:06 119:04 137:00 159:80 191:81 "
    "211:82 230:82 239:81 250:88 260:88")

# fixture: runs of (continuation, windows of (first, last) frame).  As in
# p1_run.provenance.md, the running throws are one left and one right walk
# whose stick is replaced between the press and the release.
RUNS = {
    "p1_throw_st": [
        ("266:00 297:02 319:08 338:84 354:04 357:04 368:81",
         [(275, 370)]),
        ("275:00 278:85 310:88 322:88 325:80 333:04 359:82",
         [(275, 340)]),
        ("284:05 288:08 296:81 312:81 335:02 359:02",
         [(275, 335)]),
    ],
    "p1_catch_st": [
        ("265:00 291:84 296:88 311:81 323:00 337:88 357:0a 364:06 369:89 385:09 "
         "402:04 421:84 441:02 460:08 470:02 480:00 507:88 534:08",
         [(275, 400), (510, 535)]),
        ("268:0a 278:88 299:00 316:88 326:81 352:88 372:81 388:04 391:88",
         [(263, 390)]),
        ("281:84 288:04 292:02 302:81 308:08 326:84 330:82 360:80 367:84 390:00 "
         "399:05 414:02 445:00 454:06",
         [(399, 460)]),
    ],
    "p1_run_st": [
        ("277:08 286:84 317:84 330:04 341:89 353:08",
         [(275, 375)]),
        ("277:08 286:84 317:84 330:04 341:89 353:05",
         [(275, 375)]),
        ("277:08 286:84 317:84 330:04 341:89 353:00",
         [(275, 375)]),
        ("281:85 306:04 311:08 342:85 354:08",
         [(275, 376)]),
        ("281:85 306:04 311:08 342:85 354:01",
         [(275, 376)]),
        ("281:85 306:04 311:08 342:85 354:04",
         [(275, 376)]),
        ("275:05 280:00 286:82 308:08 311:04 335:84 345:05",
         [(275, 341)]),
        ("274:06 284:89 305:84 316:82 325:08 331:88 344:05",
         [(269, 345)]),
    ],
}

# The columns each legacy recording keeps (p1_*.provenance.md).
ROW = ("frame", "joy_6c58", "updates", "outer", "pass_joy", "pass_ai",
       "pass_read", "player", "disc", "grid", "banks")
PLAYER = ("x", "y", "facing", "state", "cell", "anim", "throw_dk",
          "throw_mag", "box", "energy", "reach", "discs_out", "disc_cap",
          "x_delta")
DISC = ("wx", "wy", "wz", "vx", "vy", "dk", "act", "own", "hook", "dmg")


def record(oracle, seed, events, frames, work):
    script, trace = work / "p1.script", work / "p1.ndjson"
    script.write_text("".join("j %s %s 00\n" % tuple(e.split(":"))
                              for e in events.split()))
    subprocess.run([oracle, *ST, "--seed", seed, "--script", script,
                    "--frames", str(frames), "--trace", trace],
                   check=True, capture_output=True)
    return [json.loads(x) for x in trace.read_text().splitlines()]


def keep(row):
    out = {k: row[k] for k in ROW if k in row}
    out["player"] = [{k: p[k] for k in PLAYER} for p in row["player"]]
    out["disc"] = [{k: d[k] for k in DISC} for d in row["disc"]]
    return json.dumps(out, separators=(",", ":")) + "\n"


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--seed", required=True)
    ap.add_argument("--oracle", required=True)
    ap.add_argument("--out", type=pathlib.Path, required=True)
    a = ap.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        for name, runs in RUNS.items():
            out = []
            for tail, windows in runs:
                rows = record(a.oracle, a.seed, PREFIX + " " + tail,
                              windows[-1][1] + 1, pathlib.Path(tmp))
                for lo, hi in windows:
                    out += [keep(r) for r in rows if lo <= r["frame"] <= hi]
            data = "".join(out)
            (a.out / f"{name}.ndjson").write_text(data)
            print(f"{name}: {len(out)} rows, sha256",
                  hashlib.sha256(data.encode()).hexdigest())


if __name__ == "__main__":
    main()
