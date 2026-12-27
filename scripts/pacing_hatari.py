#!/usr/bin/env python3
"""Count game passes and loop iterations on Hatari, and compare with the oracle.

openspec main-loop-pacing task 1.3.  Loads a cached CHALLENGE savestate
(scripts/collect.py writes one), captures a seed, then lets non-stopping
breakpoints print $6ab4 at every pass ($a4ea), loop iteration ($96b6) and AI
call entry/return ($d2cc/$10eca), with no input.  The oracle then runs from the
same seed with the same breakpoints as probes, and the counts are compared per
$6ab4 value.

    cp tmp/match_challenge.sav /some/scratch/dir/
    python3 scripts/pacing_hatari.py --state /some/scratch/dir/match_challenge.sav \\
        --workdir /some/scratch/dir --out tests/fixtures/pacing_hatari.ndjson
"""
import argparse, collections, json, os, re, subprocess

import collect
from oracle_timing import LEGACY  # reports/main-loop-pacing.md section 7

PCS = {"pass": 0xA4EA, "iter": 0x96B6, "ai_in": 0xD2CC, "ai_out": 0x10ECA}


def hatari(a, seed_path):
    log = os.path.join(a.workdir, "hatari.log")
    h = collect.Hatari(logpath=log, shotdir=os.path.join(a.workdir, "shots"))
    try:
        h.start()
        h.enter_match(cache=a.state, mode="challenge")
        h.wait_frames(a.settle)
        meta = h.seed(seed_path)
        mark = os.path.getsize(log)
        for name, pc in PCS.items():
            cmds = os.path.join(a.workdir, name + ".cmd")
            with open(cmds, "w") as f:
                f.write("e $%x\ne ($6ab4).w\n" % pc)
            h.dbg_capture("b pc = $%x :trace :quiet :file %s" % (pc, cmds))
        start = h.peek_word(0x6AB4)
        h.fast_forward(True)
        h.wait_frames(a.frames + 20)
        h.fast_forward(False)
        h.dbg_capture("b all", timeout=30)
    finally:
        h.stop()
    text = open(log, "rb").read()[mark:].decode(errors="replace")
    vals = [int(v) for v in re.findall(r"#(\d+) \(dec\)", text)]
    names = {pc: n for n, pc in PCS.items()}
    events, i = [], 0
    while i + 1 < len(vals):
        if vals[i] in names:
            events.append((names[vals[i]], vals[i + 1] & 0xFFFF))
            i += 2
        else:
            i += 1
    return meta, start, events


def oracle(a, seed_path):
    script, trace, probes = (os.path.join(a.workdir, n) for n in ("idle.script", "o.trace", "o.probe"))
    open(script, "w").close()
    cmd = [a.oracle, *LEGACY, "--seed", seed_path, "--script", script, "--frames",
           str(a.frames + 40), "--permissive", "--trace", trace, "--probe-out", probes]
    for pc in PCS.values():
        cmd += ["--probe", hex(pc), "0x6ab4", "0x6ab6"]
    subprocess.run(cmd, check=True, stderr=subprocess.DEVNULL)
    names = {pc: n for n, pc in PCS.items()}
    return [(names[e["pc"]], int(e["mem"], 16)) for e in map(json.loads, open(probes))]


def per_frame(events, lo, hi):
    c = collections.Counter(events)
    return {v: (c["pass", v], c["iter", v]) for v in range(lo, hi)}


def spans(events):
    """(span of each iteration in frames, passes in it)."""
    out, start, n = [], None, 0
    for name, v in events:
        if name == "pass":
            n += 1
        elif name == "iter":
            if start is not None:
                out.append((v - start, n))
            start, n = v, 0
    return out


def summary(label, events, lo, hi):
    ev = [e for e in events if lo <= e[1] < hi]
    rows = per_frame(ev, lo, hi)
    s = spans(ev)
    bad = sum(s[k][1] != s[k - 1][0] for k in range(1, len(s)))
    inside, t = 0, None
    for name, v in ev:
        if name == "ai_in":
            t = v
        elif name == "ai_out" and t is not None:
            inside += v != t
    print("%s: passes %d, iterations %d" % (label, sum(p for p, _ in rows.values()),
                                           sum(i for _, i in rows.values())))
    print("  passes per frame     %s" % sorted(collections.Counter(p for p, _ in rows.values()).items()))
    print("  iteration span       %s" % sorted(collections.Counter(x for x, _ in s).items()))
    print("  passes(k) != span(k-1): %d of %d" % (bad, len(s) - 1))
    print("  AI calls with a VBL inside: %d" % inside)
    return rows


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--state", required=True)
    ap.add_argument("--workdir", required=True)
    ap.add_argument("--oracle", default="./oracle/disc-oracle")
    ap.add_argument("--out", help="write Hatari's per-frame counts, trace columns, here")
    ap.add_argument("--frames", type=int, default=900)
    ap.add_argument("--settle", type=int, default=15)
    a = ap.parse_args()
    a.workdir, a.state = os.path.abspath(a.workdir), os.path.abspath(a.state)
    seed = os.path.join(a.workdir, "hatari.seed")
    meta, start, h = hatari(a, seed)
    o = oracle(a, seed)
    # Whole frames that both sides saw from their first event on.
    lo = meta["vbl_counter_6ab4"] + 16
    assert start < lo, "breakpoints armed late: $6ab4 %d, window from %d" % (start, lo)
    hi = min(max(v for _, v in h), max(v for _, v in o), lo + a.frames)
    print("seed sha256 %s, $6ab4 %d; compared $6ab4 in [%d, %d)" % (meta["sha256"], meta["vbl_counter_6ab4"], lo, hi))
    hr, orow = summary("hatari", h, lo, hi), summary("oracle", o, lo, hi)
    if a.out:
        with open(a.out, "w") as f:
            for v in range(lo, hi):
                f.write('{"vbl_6ab4":%d,"updates":%d,"outer":%d}\n' % ((v,) + hr[v]))
    diff = [v for v in range(lo, hi) if hr[v] != orow[v]]
    print("frames whose (passes, iterations) differ: %d of %d" % (len(diff), hi - lo))
    for v in diff[:10]:
        print("  $6ab4=%d hatari %s oracle %s" % (v, hr[v], orow[v]))


if __name__ == "__main__":
    main()
