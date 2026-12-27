#!/usr/bin/env python3
"""What each main-loop iteration of the original costs in CPU cycles.

openspec main-loop-pacing, bd discr-1e1.1.2.9.  An iteration that does not
finish before the next VBL makes the following one run two passes.  This runs a
seed in the oracle and records, per iteration, the cycles its work took, the
sound interrupts (Timer A, $83d2) inside it, and the cycles of every draw and
background-restore call net of those interrupts.

disc-oracle's probe records carry no cycle count and it takes only 8 probes, so
this builds a patched copy of oracle/ in a temporary directory.  The counts are
Musashi's: no ST bus rounding, so the real machine is slower (see the report).

    python3 scripts/pacing_cost.py --seed seeds/match_challenge.seed \\
        --frames 929 --out tests/fixtures/pacing_cost.ndjson
"""
import argparse, bisect, json, os, shutil, subprocess, tempfile

ITER, WAIT, VBL = 0x9698, 0x9716, 0x8198
SOUND_IN, SOUND_RTE = 0x83D2, 0x83FC
# A 68000 autovector/MFP exception costs 44 cycles before the first instruction.
EXCEPTION = 44
# name: (address of the jsr, address it returns to, register naming the routine)
CALLS = {
    "restore": (0x9E88, 0x9E8A, 9),     # $9e7a: put back last frame's backgrounds
    "draw": (0x9E74, 0x9E76, 8),        # $9d9c: sprites, back to front
    "collapse": (0xA4C6, 0xA4CC, None),  # $14ba4, one per collapsing tile
    "effect_restore": (0xA4AC, 0xA4B2, None),  # $14d38
    "effect": (0xA494, 0xA496, 8),      # $770e handlers
    "mark_restore": (0xABA4, 0xABA8, None),    # $129cc, records at $722e
    "mark": (0xAB54, 0xAB5A, None),     # $12b2a
    "mark_end": (0xAB76, 0xAB7A, None),  # $12a0c
}


def build(oracle, tmp):
    d = os.path.join(tmp, "oracle")
    shutil.copytree(oracle, d, ignore=shutil.ignore_patterns("disc-oracle"))
    path = os.path.join(d, "disc-oracle.c")
    src = open(path).read()
    for old, new in (
        ('\\"frame\\":%ld,\\"regs\\":[", pc, cur_frame);',
         '\\"frame\\":%ld,\\"cyc\\":%.0f,\\"regs\\":[", pc, cur_frame,\n'
         '            cycles_now + m68k_cycles_run());'),
        ("#define PROBE_MAX 8", "#define PROBE_MAX 32"),
    ):
        assert src.count(old) == 1, "disc-oracle.c changed: " + old
        src = src.replace(old, new)
    open(path, "w").write(src)
    subprocess.run(["make", "-C", d], check=True, stdout=subprocess.DEVNULL,
                   stderr=subprocess.DEVNULL)
    return os.path.join(d, "disc-oracle")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", required=True)
    ap.add_argument("--frames", type=int, required=True)
    ap.add_argument("--oracle-dir", default="oracle")
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        trace, probes = os.path.join(tmp, "t"), os.path.join(tmp, "p")
        cmd = [build(a.oracle_dir, tmp), "--seed", a.seed, "--frames", str(a.frames),
               "--trace", trace, "--probe-out", probes]
        pcs = [ITER, WAIT, VBL, SOUND_IN, SOUND_RTE]
        pcs += [p for c in CALLS.values() for p in c[:2]]
        for pc in pcs:
            cmd += ["--probe", hex(pc), "0x6ab4", "0x6ab6"]
        subprocess.run(cmd, check=True, stderr=subprocess.DEVNULL)
        events = [json.loads(l) for l in open(probes)]

    vbls = [e["cyc"] for e in events if e["pc"] == VBL]
    sound, entered = [], None          # (entry cycle, cost) of each interrupt
    for e in events:
        if e["pc"] == SOUND_IN:
            entered = e["cyc"]
        elif e["pc"] == SOUND_RTE and entered is not None:
            # the rte itself is 20 cycles
            sound.append((entered, int(e["cyc"] - entered) + 20 + EXCEPTION))
            entered = None
    at = [s[0] for s in sound]

    def interrupts(t0, t1):
        return sound[bisect.bisect_left(at, t0):bisect.bisect_left(at, t1)]

    opens = {c[0]: (name, c[1], c[2]) for name, c in CALLS.items()}
    out, it = [], None
    for i, e in enumerate(events):
        pc = e["pc"]
        if pc == ITER:
            # What happens after sample f is counted in trace row f + 1.
            start = vbls[bisect.bisect_right(vbls, e["cyc"]) - 1]
            it = {"row": e["frame"] + 1, "t0": start, "calls": []}
        elif it is None:
            continue
        elif pc == WAIT and "elapsed" not in it:
            it["elapsed"] = int(e["cyc"] - it["t0"])
            inside = interrupts(it["t0"], e["cyc"])
            it["sound_irqs"] = len(inside)
            it["sound_cycles"] = sum(c for _, c in inside)
            del it["t0"]
            it["calls"] = it.pop("calls")
            out.append(it)
        elif pc in opens:
            name, ret, reg = opens[pc]
            r = next(x for x in events[i + 1:] if x["pc"] == ret)
            net = int(r["cyc"] - e["cyc"]) - sum(c for _, c in interrupts(e["cyc"], r["cyc"]))
            it["calls"].append([name, "%x" % e["regs"][reg] if reg is not None else "", net])

    with open(a.out, "w") as f:
        for it in out:
            f.write(json.dumps(it, separators=(",", ":")) + "\n")
    print("%d iterations" % len(out))


if __name__ == "__main__":
    main()
