#!/usr/bin/env python3
"""The simplest cycle-budget model of a main-loop iteration, and how often it
is wrong.

openspec main-loop-pacing, bd discr-1e1.1.2.14.  A measurement for a decision,
not a part of the simulation.  Runs `pacing_cost_st.py`'s runs and fits, with
least squares:

* every drawing and restoring call, per routine and code path, as
  a + b*rows + c*rows*shift + d*shift (rows: the routine's loop count; shift:
  the pixel position in a 16-pixel word, which the unaligned blits rotate by);
* every stretch of the main loop outside those calls on a few counts from the
  game state (passes, live discs, ...);
* the interrupts: a constant for each VBL, Timer B and IKBD one, and one for a
  sample interrupt, their number computed from the bytes the playing sample
  still has and the time the iteration takes.

An iteration is long when the predicted cycles exceed a frame.  Each run is
predicted by a model fitted on all the others (and, for comparison, on all).

    python3 scripts/pacing_model.py
"""
import argparse, collections

import numpy as np

import pacing_cost_st as cost

FRAME = cost.FRAME
# MFP 2.4576 MHz / 4 / 124 (the sample player's setting), in CPU cycles
SAMPLE_PERIOD = 4 * 124 * 8021247.0 / 2457600.0


def samples(it):
    """[(key, features, cycles)] of everything in one iteration that is not a
    sample interrupt."""
    out = []
    s = it["state"]
    for spc, kind, key, n, shift, cyc in it["calls"]:
        # ror.l by the shift costs 8 + 2*shift, rounded up to 4 by the bus;
        # both halves of the shift, since a mirrored blit rotates the other way.
        out.append(((kind, key), (1, n, n * ((shift + 1) // 2), n * (shift // 2)), cyc))
    entries = sum(1 for c in it["calls"] if c[1] == "draw")
    for spc, cyc in it["seg"].items():
        rest = cyc - sum(c[5] for c in it["calls"] if c[0] == spc)
        if spc in (0x96BA, 0x96BE, 0x96C2, 0x96C6, 0x96CA, 0x96D0, 0x96D4):
            x = (1, s["passes"], s["passes"] * s["discs"], s["passes"] * s["collapsing"])
        elif spc in (0x96E0, 0x969E):
            x = (1, entries, entries * entries, 0)
        else:
            x = (1, s["marks"], s["collapsing"], s["effects"])
        out.append((("stretch", "%x" % spc), x, rest))
    out.append((("prologue", ""), (1, 0, 0, 0), it["prologue"]))
    vbls = it["irq"].get("vbl", (0, 0))
    if vbls[1]:
        # one entry per handler, the cycles shared: a second one is rare
        for path in it["vbl_path"][:vbls[1]]:
            out.append((("irq", "vbl:" + path), (1, 0, 0, 0), vbls[0] / vbls[1]))
    for kind, (cyc, count) in it["irq"].items():
        if kind not in ("timer_a", "vbl"):
            out.append((("irq", kind), (count, 0, 0, 0), cyc))
    return out


def fit(runs):
    """{key: coefficients}, {key: mean} and the sample interrupt's mean cost."""
    data = collections.defaultdict(lambda: ([], []))
    irq = [0, 0]
    for its in runs:
        for it in its:
            for key, x, y in samples(it):
                data[key][0].append(x)
                data[key][1].append(y)
            c, n = it["irq"].get("timer_a", (0, 0))
            irq[0] += c
            irq[1] += n
    coeff, exact = {}, {}
    data.pop(None, None)
    for key, (x, y) in data.items():
        x, y = np.array(x, float), np.array(y, float)
        c = np.linalg.lstsq(x, y, rcond=None)[0]
        coeff[key] = c
        err = np.abs(x @ c - y)
        exact[key] = (len(y), float(err.max()), float(err.mean()), float(y.mean()))
    return coeff, exact, irq[0] / max(1, irq[1])


def predict(it, coeff, means, per_irq, real=()):
    """(predicted cycles from the VBL to the wait, calls of a kind the fit
    never saw)."""
    unseen = 0
    vbl_seen = False
    total = 0.0
    before_passes_end = 0.0     # for a sample that starts in the passes
    for key, x, y in samples(it):
        if key[0] == "irq" and key[1].startswith("vbl"):
            # one VBL: whether a second falls inside is the question
            if vbl_seen:
                continue
            vbl_seen = True
        elif key[0] == "irq" and key[1] == "timer_b":
            x = (2, 0, 0, 0)    # two a frame
        c = coeff.get(key)
        if group(key) in real:
            v = y
        elif c is None:
            unseen += 1
            v = means.get(key[0], 0.0)
        else:
            v = float(np.dot(c, x))
        total += v
        if key[0] == "prologue" or key[1].startswith("vbl") \
                or (key[0] == "stretch" and int(key[1], 16) <= 0x96CA):
            before_passes_end += v
    if "sample irqs" in real:
        return total + it["irq"].get("timer_a", (0, 0))[0], unseen, None
    left = it["state"]["sample"]
    after = it.get("sample_after_passes", 0)
    share = per_irq / SAMPLE_PERIOD
    # Interrupts until the passes end, at the rate the sample sends them.
    t1 = before_passes_end / (1 - share) if left else before_passes_end
    first = min(left, t1 / SAMPLE_PERIOD)
    restarted = after > max(0.0, left - first) + 3
    if not restarted:
        n = min(left, total / SAMPLE_PERIOD / (1 - share))
    else:
        # A new sample: it plays from the end of the passes on.
        rest = total - before_passes_end
        n = first + min(after, max(0.0, rest) / SAMPLE_PERIOD / (1 - share))
    return total + int(n) * per_irq, unseen, int(n) - it["irq"].get("timer_a", (0, 0))[1]


GROUPS = ["game logic", "drawing", "handlers", "sample irqs", "other code"]


def group(key):
    if key[0] == "ai" or (key[0] == "stretch" and 0x96BA <= int(key[1], 16) <= 0x96D4):
        return "game logic"
    if key[0] == "irq":
        return "handlers"
    if key[0] in ("stretch", "prologue"):
        return "other code"
    return "drawing"


def by_group(runs, model):
    """Mean and worst absolute error of each group's cycles per iteration,
    with the sample interrupts counted from the sample's length."""
    coeff, _, per_irq = model
    err = collections.defaultdict(list)
    for its in runs:
        for it in its[1:]:
            e = collections.Counter()
            for key, x, y in samples(it):
                g = float(np.dot(coeff[key], x)) - y
                e[group(key)] += g
            cyc, n = it["irq"].get("timer_a", (0, 0))
            e["sample irqs"] = n * per_irq - cyc
            for g in GROUPS:
                err[g].append(abs(e[g]))
    return {g: (float(np.mean(v)), float(np.percentile(v, 99)), float(np.max(v)))
            for g, v in err.items()}


def evaluate(name, its, model, real=()):
    coeff, exact, per_irq = model
    by_kind = collections.defaultdict(list)
    for key, c in exact.items():
        by_kind[key[0]].append((c[0], c[3]))
    means = {k: sum(n * m for n, m in v) / sum(n for n, _ in v) for k, v in by_kind.items()}
    res = {"n": 0, "long": 0, "missed": 0, "false": 0, "first": None, "unseen": 0, "err": [],
           "nerr": []}
    for k in range(len(its) - 1):
        it = its[k]
        if k == 0:
            continue        # a run resumes inside an iteration
        truth = its[k + 1]["frame"] - it["frame"] > 1
        e, unseen, nerr = predict(it, coeff, means, per_irq, real)
        if nerr is not None:
            res["nerr"].append(abs(nerr))
        actual = it["elapsed"]
        second = it["irq"].get("vbl", (0, 1))
        if second[1] > 1:       # the VBL inside a long iteration is not work
            actual -= second[0] // second[1] * (second[1] - 1)
        res["n"] += 1
        res["long"] += truth
        res["unseen"] += unseen
        res["err"].append(e - actual)
        guess = e > FRAME
        if guess != truth:
            res["missed" if truth else "false"] += 1
            if res["first"] is None:
                res["first"] = k
    return res


def show(label, name, r):
    a = np.abs(np.array(r["err"]))
    print("  %-14s %-10s %4d it, %3d long | wrong %3d (missed %d, false %d), first %s | "
          "|err| mean %5.0f p50 %5.0f p95 %5.0f p99 %6.0f max %6.0f | bias %+5.0f | unseen %d"
          % (label, name, r["n"], r["long"], r["missed"] + r["false"], r["missed"], r["false"],
             r["first"], a.mean(), np.median(a), np.percentile(a, 95), np.percentile(a, 99),
             a.max(), np.mean(r["err"]), r["unseen"]))


def main():
    ap = cost.arguments(argparse.ArgumentParser(description=__doc__.splitlines()[0]))
    a = ap.parse_args()
    got = cost.gather(a)
    total = {}
    everything = fit(got.values())
    print("per routine and path (fit on all runs): calls, worst and mean absolute error, mean cost")
    for key, (n, worst, mean, m) in sorted(everything[1].items(), key=lambda kv: str(kv[0])):
        print("  %-9s %-22s n %6d  max %7.0f  mean %7.1f  cost %8.0f  coeff %s"
              % (key[0], key[1], n, worst, mean, m,
                 " ".join("%.2f" % c for c in everything[0][key])))
    print("sample interrupt: %.1f cycles; period %.1f" % (everything[2], SAMPLE_PERIOD))
    # "measured X": X's cycles taken from the oracle, to see what it decides.
    for label, real in (("held-out", ()), ("in-sample", ()),
                        ("measured irqs", ("sample irqs",)),
                        ("measured logic", ("game logic",)),
                        ("measured both", ("game logic", "sample irqs"))):
        sums = collections.Counter()
        errs, nerrs = [], []
        print(label)
        for name, its in got.items():
            model = everything if label == "in-sample" else \
                fit([v for k, v in got.items() if k != name])
            r = evaluate(name, its, model, real)
            show(label, name, r)
            for f in ("n", "long", "missed", "false", "unseen"):
                sums[f] += r[f]
            errs += r["err"]
            nerrs += r["nerr"]
        show(label, "ALL", dict(sums, first="-", err=errs))
        if nerrs:
            n = np.array(nerrs)
            print("  sample interrupts predicted per iteration: exact %d of %d, off by "
                  "more than 1 in %d, worst %d" % ((n == 0).sum(), len(n), (n > 1).sum(), n.max()))
    print("error per iteration by group (fit on all runs): mean, p99, max cycles")
    for g, (mean, p99, worst) in by_group(got.values(), everything).items():
        print("  %-12s %6.0f %7.0f %7.0f" % (g, mean, p99, worst))


if __name__ == "__main__":
    main()
