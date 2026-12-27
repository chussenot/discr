#!/usr/bin/env python3
"""Record the PRNG stride every opponent-AI draw reads, call by call.

openspec main-loop-pacing task 1.2.  $d2cc runs once per game pass and adds the
stride $6ab5 (low byte of the VBL counter $6ab4) to the PRNG $6c5d each time it
draws.  This probes every draw site, the call's entry and return, every pass
($a4ea) and every loop iteration ($96b6), in whole matches, and writes one
record per AI call.

    python3 scripts/pacing_probe.py --seed seeds/match_challenge.seed \\
        --out tests/fixtures/ai_stride.ndjson

A record: run, row (the trace row the pass is counted in), vbl ($6ab4 as that
row samples it), updates/outer of the row, pass (index within the row),
vbl_in/vbl_out ($6ab4 at entry and return) and draws, a run-length list of
[draw site, $6ab4 at the draw, count].
"""
import argparse, collections, hashlib, json, os, random, subprocess, tempfile

import ai_calls
from oracle_timing import LEGACY  # reports/main-loop-pacing.md section 7

DRAWS = (0xD07E, 0xD2FE, 0xDA12, 0xDF90)    # the four add.b $6ab5.w in $d2cc
ENTRY, RET, PASS, ITER = 0xD2CC, 0x10ECA, 0xA4EA, 0x96B6
MATCH_FRAMES, TABLE_FRAMES = 3000, 900


def run(a, ram, meta, script, frames, tmp):
    """One oracle run -> (rows, calls).  Raises if the two disagree."""
    seed, sc, trace, probes = (os.path.join(tmp, n) for n in ("seed", "script", "trace", "probe"))
    open(seed, "wb").write(ram)
    json.dump(dict(meta, sha256=hashlib.sha256(ram).hexdigest()), open(seed + ".json", "w"))
    open(sc, "w").write(script)
    cmd = [a.oracle, *LEGACY, "--seed", seed, "--script", sc, "--frames", str(frames),
           "--permissive", "--trace", trace, "--probe-out", probes]
    for pc in DRAWS + (ENTRY, RET, PASS, ITER):
        cmd += ["--probe", hex(pc), "0x6ab4", "0x6ab6"]
    subprocess.run(cmd, check=True, stderr=subprocess.DEVNULL)
    rows = {r["frame"]: r for r in map(json.loads, open(trace))}
    npass, niter = collections.Counter(), collections.Counter()
    calls, call = [], None
    for e in map(json.loads, open(probes)):
        # What happens after sample f is counted in row f + 1.
        row, pc, vbl = e["frame"] + 1, e["pc"], int(e["mem"], 16)
        if row not in rows:
            continue
        assert call is not None or vbl == rows[row]["vbl_6ab4"] or pc not in (PASS, ITER)
        if pc == ITER:
            niter[row] += 1
        elif pc == PASS:
            npass[row] += 1
            passrow = row
        elif pc == ENTRY:
            call = {"row": passrow, "pass": npass[passrow] - 1, "vbl_in": vbl, "draws": []}
        elif pc == RET:
            call["vbl_out"] = vbl
            calls.append(call)
            call = None
        elif call["draws"] and call["draws"][-1][:2] == [pc, vbl]:
            call["draws"][-1][2] += 1
        else:
            call["draws"].append([pc, vbl, 1])
    for f, r in rows.items():
        assert (npass[f], niter[f]) == (r["updates"], r["outer"]), "row %d" % f
    for c in calls:
        r = rows[c["row"]]
        c.update(vbl=r["vbl_6ab4"], updates=r["updates"], outer=r["outer"])
    return rows, calls


def scripted(k):
    """Random joystick for player 1, the same programme every time."""
    rng, t, ev = random.Random(k), 1, []
    while t < MATCH_FRAMES:
        ev.append("j %d %02x 00" % (t, rng.choice([0, 1, 2, 4, 8, 5, 9, 6, 10, 0x80, 0x84, 0x88, 0x81])))
        t += rng.randrange(2, 40)
    return "\n".join(ev) + "\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", required=True)
    ap.add_argument("--oracle", default="./oracle/disc-oracle")
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    base = open(a.seed, "rb").read()
    meta = json.load(open(a.seed + ".json"))
    stats, keep, sites = collections.Counter(), [], collections.Counter()

    def tally(name, calls, whole):
        for c in calls:
            draws = sum(n for _, _, n in c["draws"])
            late = sum(n for _, v, n in c["draws"] if v != c["vbl"])
            stats["calls"] += 1
            stats["calls in %d-pass rows" % c["updates"]] += 1
            stats["draws"] += draws
            stats["draws with stride != row's VBL"] += late
            stats["calls with a VBL inside"] += c["vbl_in"] != c["vbl_out"]
            new = False
            for pc, _, n in c["draws"]:
                stats["draws at $%x" % pc] += n
                new |= sites[pc] < 20
            for pc in {d[0] for d in c["draws"]}:
                sites[pc] += 1
            # The two matches whole; from the table runs, only what they lack.
            if whole or new or late or c["vbl_in"] != c["vbl_out"]:
                keep.append(dict(run=name, **c))

    with tempfile.TemporaryDirectory() as tmp:
        for name, script in (("idle", ""), ("rand3", scripted(3))):
            tally(name, run(a, base, meta, script, MATCH_FRAMES, tmp)[1], True)
        # Every rule table, with the floor, bonus and PRNG patched (ai_calls.py),
        # to reach the draw sites the seed's own opponent does not.
        rng = random.Random(1)
        for t in range(1, ai_calls.N_TABLES + 1):
            for k in range(3):
                ram, script = ai_calls.scenario(rng, base, t)
                tally("table%d.%d" % (t, k), run(a, ram, meta, script, TABLE_FRAMES, tmp)[1], False)
    with open(a.out, "w") as f:
        for c in keep:
            f.write(json.dumps(c, separators=(",", ":")) + "\n")
    for k, v in sorted(stats.items()):
        print("%8d  %s" % (v, k))
    print("%8d  records written" % len(keep))


if __name__ == "__main__":
    main()
