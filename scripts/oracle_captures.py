#!/usr/bin/env python3
"""Many oracle-check differentials, each from its own seed, with the frame
cycle at which every joystick byte reached Hatari.

bd discr-1e1.1.2.17 and discr-1e1.1.2.15; reports/main-loop-pacing.md
section 8.  A measurement, not a gate: `oracle_diff.py` is the gate.

`capture` runs oracle_diff.py's Hatari side once per name (`<programme>_<k>`,
idle or one of its input programmes; `k` picks the settle time, so that the
seeds differ) and also records, at every write of $6c58 by the IKBD handler
($83b2), Hatari's frame cycle.  `report` runs the oracle with `--timing st`
over the captures: how far the two agree with several keyboard delays and with
the measured arrivals, and every byte of the gate's window that differs.

    xvfb-run -a python3 scripts/oracle_captures.py capture idle_1 sweep_1 ...
    python3 scripts/oracle_captures.py report --out arrivals.ndjson

`capture` needs what oracle_diff.py needs, and SDL_AUDIODRIVER=dummy.
"""
import argparse, collections, glob, json, os, re, subprocess, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect
import oracle_diff as od

MARK = 616161
IKBD_JOY1 = 0x83B2      # move.b $fc02.w,$6c58.w
FRAMES = {"leftright": 260}     # past it the round ends (scripts/oracle_check.sh)


def capture(a):
    arrivals = []
    plain = collect.Hatari.frame_trace

    def frame_trace(self, *args, **kw):
        cmd = os.path.abspath(os.path.join(self.shotdir, "ikbd.cmd"))
        with open(cmd, "w") as f:
            f.write("e #%d\ne FrameCycles\ne ($6ab4).w\n" % MARK)
        self.dbg_capture("b pc = $%x :trace :quiet :file %s" % (IKBD_JOY1, cmd))
        mark = os.path.getsize(self.logpath)
        out = plain(self, *args, **kw)       # ends with `b all`
        text = open(self.logpath, errors="replace").read()[mark:]
        v = [int(x) for x in re.findall(r"#(\d+)(?:/-?\d+)? \(dec\)", text)]
        arrivals[:] = [(v[i + 1], v[i + 2]) for i in range(len(v) - 2) if v[i] == MARK]
        return out

    collect.Hatari.frame_trace = frame_trace
    scn = od.load_scenario("scenarios/oracle_seed.yaml")
    os.makedirs(a.work, exist_ok=True)
    for name in a.names:
        programme, k = name.rsplit("_", 1)
        arrivals.clear()
        scn["settle"] = 15 + 11 * (int(k) - 1)
        seed = os.path.join(a.work, name + ".seed")
        meta, snaps = od.hatari_side(scn, seed, FRAMES.get(programme, 400),
                                     programme=od.INPUT_PROGRAMMES.get(programme))
        with open(os.path.join(a.work, name + ".json"), "w") as f:
            json.dump({"meta": meta, "settle": scn["settle"], "ikbd": arrivals,
                       "snaps": [[c, {"%x" % x: v for x, v in m.items()}] for c, m in snaps]}, f)
        print(name, len(snaps), "frames,", len(arrivals), "joystick bytes", flush=True)


def load(work, name):
    c = json.load(open(os.path.join(work, name + ".json")))
    c["snaps"] = [(n, {int(k, 16): v for k, v in m.items()}) for n, m in c["snaps"]]
    return c


def script_of(c, path, measured):
    """oracle_diff.py's script, with each change's arrival if `measured`."""
    meta = c["meta"]
    with open(path, "w") as f:
        f.write("j 0 00 00\n")
    if not c["ikbd"]:
        return []
    changes = od.script_from_trace(c["snaps"], meta["vbl_counter_6ab4"], path)
    if measured:
        # Arrivals in order, one per change: the one whose frame is the
        # change's or next to it.  A press and release inside one frame shows
        # as no change, and its arrivals are passed over.  -300: the oracle
        # counts from the sample point, 120 cycles into the frame, and takes
        # two interrupts to reach $83b2.
        base = meta["vbl_counter_6ab4"] + 1
        left = [(n - base, cyc) for cyc, n in c["ikbd"]]
        at = {}
        for f, _, _ in changes:
            while left and left[0][0] < f - 1:
                left.pop(0)
            if left and left[0][0] <= f + 1:
                at[f] = max(0, left.pop(0)[1] - 300)
        lines = open(path).read().splitlines()
        with open(path, "w") as out:
            for l in lines:
                f = int(l.split()[1]) if l.startswith("j ") else 0
                out.write(l + (" %d\n" % at[f] if f and f in at else "\n"))
    return changes


def differential(a, name, c, delay):
    """(frames compared, [(index, oracle frame, [(address, Hatari, oracle)])])."""
    programme = name.rsplit("_", 1)[0]
    script, out = (os.path.join(a.work, name + e) for e in (".script", ".ndjson"))
    script_of(c, script, delay == "measured")
    cmd = [a.oracle, "--timing", "st", "--seed", os.path.join(a.work, name + ".seed"),
           "--script", script, "--frames", str(FRAMES.get(programme, 400)),
           "--window", hex(od.WIN_LO), hex(od.WIN_HI), "--trace", out]
    if delay not in (None, "measured"):
        cmd += ["--ikbd-delay", str(delay)]
    subprocess.run(cmd, check=True, capture_output=True)
    by = dict(c["snaps"])
    n, diffs = 0, []
    for r in map(json.loads, open(out)):
        hat = by.get(r["vbl_6ab4"])
        if hat is None:
            continue
        mem = bytes.fromhex(r["mem"])
        d = [(x, hat[x], mem[x - od.WIN_LO]) for x in range(od.WIN_LO, od.WIN_HI)
             if x in hat and x not in od.VIDEO_PTRS and hat[x] != mem[x - od.WIN_LO]]
        if d:
            diffs.append((n, r["frame"], d))
        n += 1
    os.unlink(out)
    return n, diffs


def report(a):
    names = sorted((os.path.basename(p)[:-5] for p in glob.glob(os.path.join(a.work, "*_*.json"))
                    if not p.endswith(".seed.json")),
                   key=lambda s: (s.rsplit("_", 1)[0], int(s.rsplit("_", 1)[1])))
    rows = []
    bytes_ = collections.defaultdict(lambda: collections.Counter())
    print("frames agreeing before the first difference (frames that differ) / frames")
    for name in names:
        c = load(a.work, name)
        row = {"run": name, "settle": c["settle"], "seed_sha256": c["meta"]["sha256"],
               # [frame index, frame cycle of the write of $6c58]
               "arrivals": [[n - c["meta"]["vbl_counter_6ab4"] - 1, cyc]
                            for cyc, n in c["ikbd"]],
               "agreement": {}}
        line = [name]
        for label, delay in [("40000", 40000), ("80128", None), ("100000", 100000),
                             ("measured", "measured")]:
            n, diffs = differential(a, name, c, delay)
            first = diffs[0][0] if diffs else n
            row["agreement"][label] = [first, len(diffs), n]
            line.append("%s %d(%d)/%d" % (label, first, len(diffs), n))
            if delay == "measured":
                row["first_difference"] = [["%x" % x, h, o] for x, h, o in diffs[0][2][:16]] \
                    if diffs else []
                # A run that has parted says nothing more byte by byte.
                parted = next((k for k, _, d in diffs if len(d) > 8), None)
                programme = name.rsplit("_", 1)[0]
                for k, _, d in diffs:
                    if parted is None or k < parted:
                        for x, _, _ in d:
                            bytes_[x][programme] += 1
                row["parted_at"] = parted
        print("  " + " | ".join(line), flush=True)
        rows.append(row)
    print("bytes that differ with measured arrivals (frames, by programme; runs "
          "cut where more than 8 bytes differ):")
    for x, by in sorted(bytes_.items()):
        print("  $%04x %s" % (x, dict(by)))
    if a.out:
        with open(a.out, "w") as f:
            for row in rows:
                f.write(json.dumps(row, separators=(",", ":")) + "\n")


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--work", default="tmp/captures")
    ap.add_argument("--oracle", default="oracle/disc-oracle")
    sub = ap.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("capture")
    c.add_argument("names", nargs="+")
    r = sub.add_parser("report")
    r.add_argument("--out")
    a = ap.parse_args()
    (capture if a.cmd == "capture" else report)(a)


if __name__ == "__main__":
    main()
