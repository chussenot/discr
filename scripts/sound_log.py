#!/usr/bin/env python3
"""Record what the original starts on the sound chip, and when.

openspec original-audio, task group 1.  Runs the oracle with --probe on every
instruction that starts a sample (`move.l A0,usp`, 29 of them), on the priority
test in front of each, on the streamer's end path, and on the four disc bounds
of $a4ea.  Writes two NDJSON files:

  --out           one record per time a start site's priority test is reached
                  (started or dropped), with the game's own events that frame
  --rebounds-out  disc passes that met a bound, grouped by surface and outcome

`frame` is the trace row the instruction's effects first show in (the probe's
frame + 1, as scripts/pacing_probe.py counts).  The oracle is deterministic and
at most 8 probes fit on a command line, so each programme is run several times.

    python3 scripts/sound_log.py --seed seeds/match_challenge.seed \\
        --out tests/fixtures/sound_starts.ndjson \\
        --rebounds-out tests/fixtures/sound_rebounds.ndjson
"""
import argparse, collections, hashlib, json, os, random, re, shutil, subprocess, tempfile
from concurrent.futures import ProcessPoolExecutor
import oracle_timing  # reports/main-loop-pacing.md section 7

# Load addresses, crates/disc-assets/src/resident.rs.
SAMPLES = {0x63312: "CHUTE", 0x64D08: "DESDALLE", 0x6664C: "IMPACT",
           0x66F16: "LAUNCH", 0x68272: "PARADE", 0x689CA: "VICTOIRE",
           0x80000: "MORT", 0x82710: "GONG", 0x861A8: "TOUCHDEF",
           0x87530: "DIC13", 0x89C40: "VITRE15K"}

# What each start site is, read from the code around it.  Code-read, not
# measured: the recorded events are the measurement.
SITES = {
    0x9792: "time up", 0x9BAA: "barrier turns (deeper)", 0x9C1C: "barrier turns (back)",
    0xA0A4: "far tile destroyed", 0xA0DE: "far tile hit",
    0xA372: "near tile destroyed", 0xA3D8: "near tile hit",
    0xA6E8: "disc rebound", 0xA8AE: "launch ($a894)", 0xA98C: "launch ($a972)",
    0xABF0: "opponent wins", 0xBEBE: "opponent fall $bebe",
    0xBF5E: "opponent fall $bf5e", 0xC01A: "opponent fall $c01a",
    0xC42A: "opponent fall $c42a", 0xC4DE: "opponent fall $c4de",
    0xC7E0: "opponent floor gone", 0xC8D4: "opponent parry",
    0xC996: "opponent struck", 0xF144: "player one wins",
    0xF190: "player one dies", 0x105C2: "player one fall $105c2",
    0x10664: "player one fall $10664", 0x10722: "player one fall $10722",
    0x10B2C: "player one fall $10b2c", 0x10BEA: "player one fall $10bea",
    0x10F92: "player one floor gone", 0x11086: "player one parry",
    0x1115E: "player one struck",
}
TILE_SITES = (0xA0A4, 0xA0DE, 0xA372, 0xA3D8)
BOUNDS = {0xA594: "x=155", 0xA5AA: "x=0", 0xA5C0: "z=79", 0xA602: "z=0"}
DISC_END, REBOUND_GATE, STREAM_END = 0xA6BA, 0xA6C2, 0x83FE
TACR = 0xFFFA19             # Timer A control: written to start and to stop it
STACK = (0x7C00, 0x7E40)
DISCS = (0x6E3E, 0x704E)     # eight slots of $42 bytes
MOVE_USP, LATCH = 0x4E60, bytes.fromhex("6c5c")
EXAMPLES = 3            # rebound examples kept per class and run


def find_sites(ram):
    """{site: (gate address, priority)} from the seed's own code."""
    found = {}
    for a in range(0x8400, 0x20000, 2):
        if ram[a] == 0x4E and ram[a + 1] == 0x60:
            for g in range(a - 2, a - 64, -2):
                if ram[g:g + 2] == b"\x0c\x38" and ram[g + 4:g + 6] == LATCH:
                    found[a] = (g, ram[g + 3])
                    break
    assert set(found) == set(SITES), "start sites moved: %s" % sorted(map(hex, found))
    return found


def joystick(seed, frames):
    """pacing_probe.py's random programme for player one."""
    rng, t, ev = random.Random(seed), 1, []
    while t < frames:
        ev.append("j %d %02x 00" % (t, rng.choice([0, 1, 2, 4, 8, 5, 9, 6, 10, 0x80, 0x84, 0x88, 0x81])))
        t += rng.randrange(2, 40)
    return "\n".join(ev) + "\n"


def held(bits):
    return "j 5 %02x 00\n" % bits


def floor_patch(base, cells):
    """Clear floor words, as if those cells were destroyed (ai_calls.py)."""
    return [(base + 8 * c, "00000000") for c in cells]


def holds(seed, frames):
    """Directions held long enough for player one's wind-ups to complete."""
    rng, t, ev = random.Random(seed), 1, []
    while t < frames:
        ev.append("j %d %02x 00" % (t, rng.choice([0, 0, 1, 2, 4, 8, 0x81, 0x82, 0x84, 0x88, 0x80])))
        t += rng.randrange(8, 90)
    return "\n".join(ev) + "\n"


def repeat(joy1, joy0, on, off, frames=1500):
    t, ev = 2, []
    while t < frames:
        ev.append("j %d %02x %02x" % (t, joy1, joy0))
        ev.append("j %d 00 00" % (t + on))
        t += on + off
    return "\n".join(ev) + "\n"


def two_players(seed, frames):
    """Both joysticks at random, for the two-player patch."""
    rng, t, ev = random.Random(seed), 1, []
    choices = [0, 0, 1, 2, 4, 8, 0x81, 0x82, 0x84, 0x88, 0x80]
    while t < frames:
        ev.append("j %d %02x %02x" % (t, rng.choice(choices), rng.choice(choices)))
        t += rng.randrange(8, 90)
    return "\n".join(ev) + "\n"


def programmes():
    """(name, frames, script, patches, extra oracle arguments)."""
    out = [("idle", 3000, "", [], []),
           ("walkleft", 1200, "j 5 04 00\nj 30 00 00\n", [], []),
           ("leftright", 600, "j 9 04 00\nj 28 00 00\nj 102 08 00\n", [], []),
           ("autopilot", 1100, None, [], ["--autopilot", "11", "4", "10"])]
    out += [("rand%d" % k, 3000, joystick(k, 3000), [], []) for k in range(1, 13)]
    # Player one holds a direction, with and without fire.
    for name, bits in (("up", 1), ("down", 2), ("left", 4), ("right", 8),
                       ("fireup", 0x81), ("firedown", 0x82), ("fireleft", 0x84),
                       ("fireright", 0x88)):
        out.append(("hold_" + name, 600, held(bits), [], []))
    out += [("holds%d" % k, 3000, holds(k, 3000), [], []) for k in (4, 37)]
    out.append(("down_taps", 1500, repeat(2, 0, 30, 2), [], []))
    # PATCHED RAM from here on: states play did not wander into.
    out += [("patch_clock", 600, "", [(0x6C82, "01")], []),
            ("patch_p1_dies", 600, "", [(0x6CAC, "ff")], []),
            ("patch_p1_wins", 600, "", [(0x6CAD, "ff")], []),
            ("patch_p2_wins", 600, "", [(0x6D2D, "ff")], []),
            ("patch_p1_floor", 900, joystick(1, 900), floor_patch(0x761E, range(8)), []),
            # With the route masks ($1556) cleared as $a07a clears them when
            # a cell breaks: without that the state cannot be reached.
            ("patch_p2_floor", 900, "",
             floor_patch(0x759E, range(8)) + [(0x1556, "00" * 8)], [])]
    # $88 = 0 is the small-memory machine: no extra samples.
    out.append(("patch_small_memory", 3000, joystick(3, 3000), [(0x88, "0000")], []))
    # $6da0 = 0 gives player two to the second joystick ($10eac) instead of
    # the AI, whose rules rarely take the moves that reach the fall sites.
    human = [(0x6DA0, "00")]
    out += [("patch_two%d" % k, 3000, two_players(k, 3000), human, []) for k in (10, 15)]
    out += [("patch_two_down", 1500, repeat(0, 2, 30, 2), human, []),
            ("patch_two_fireup", 1500, repeat(0, 0x81, 60, 2), human, []),
            ("patch_two_firedown", 1500, repeat(0, 0x82, 60, 17), human, [])]
    return out


def st_programmes():
    """Run beside `programmes()` under ST timing, where those no longer reach
    player one's throw ($a8ae) or its falls $10664 and $10722 (bd
    discr-1e1.1.2.21; found by trying joystick seeds 13..612)."""
    return [("holds392", 1500, holds(392, 1500), [], []),
            ("rand141", 1500, joystick(141, 1500), [], []),
            ("rand292", 1500, joystick(292, 1500), [], [])]


def oracle(a, tmp, script, frames, probes, extra, trace, window=STACK):
    probe = os.path.join(tmp, "probe")
    cmd = [a.oracle, *oracle_timing.flags(a.timing), "--seed", os.path.join(tmp, "seed"), "--frames", str(frames),
           "--permissive", "--trace", trace, "--probe-out", probe]
    if script is not None:
        cmd += ["--script", os.path.join(tmp, "script")]
    cmd += extra
    for pc in probes:
        cmd += ["--probe", hex(pc), hex(window[0]), hex(window[1])]
    subprocess.run(cmd, check=True, stderr=subprocess.DEVNULL)
    return [json.loads(line) for line in open(probe)]


def timer_log(a, tmp, script, frames, extra):
    """(frame, pc) of every write to Timer A's control register, in order."""
    cmd = [a.oracle, *oracle_timing.flags(a.timing), "--seed", os.path.join(tmp, "seed"), "--frames", str(frames),
           "--permissive", "--trace", os.devnull, "--watch", hex(TACR), hex(TACR + 1)]
    if script is not None:
        cmd += ["--script", os.path.join(tmp, "script")]
    err = subprocess.run(cmd + extra, check=True, stderr=subprocess.PIPE, text=True).stderr
    assert "report cap" not in err
    return [(int(f) + 1, int(pc, 16)) for f, pc in
            re.findall(r"watch frame\s+(\d+)\s+pc \$([0-9a-f]+)", err)]


def events(prev, row):
    """What the game's state says changed between two trace rows."""
    out = []
    for i, (p, q) in enumerate(zip(prev["player"], row["player"])):
        for key in ("state", "energy"):
            if p[key] != q[key]:
                out.append("p%d %s %d>%d" % (i + 1, key, p[key], q[key]))
    for i, (p, q) in enumerate(zip(prev["disc"], row["disc"])):
        if not p["act"] and q["act"]:
            out.append("disc%d thrown" % i)
        elif p["act"] and not q["act"]:
            out.append("disc%d gone" % i)
        elif p["act"]:
            for v in ("vx", "dk"):
                if p[v] * q[v] < 0:
                    out.append("disc%d %s %d>%d" % (i, v, p[v], q[v]))
    for i, (p, q) in enumerate(zip(prev["banks"][:32], row["banks"][:32])):
        if p != q:
            out.append("%s tile %d %d,%d>%d,%d" % (("far", "near")[i // 16], i % 16, *p, *q))
    return out


def record(a, ram, meta, sites, prog, tmp):
    name, frames, script, patches, extra = prog
    ram = bytearray(ram)
    for addr, hexbytes in patches:
        data = bytes.fromhex(hexbytes)
        ram[addr:addr + len(data)] = data
    open(os.path.join(tmp, "seed"), "wb").write(ram)
    json.dump(dict(meta, sha256=hashlib.sha256(ram).hexdigest()),
              open(os.path.join(tmp, "seed.json"), "w"))
    if script is not None:
        open(os.path.join(tmp, "script"), "w").write(script)
    trace = os.path.join(tmp, "trace")
    # Order within a frame is lost across runs, so a site's test and its start
    # are always probed in the same run.
    order = sorted(sites)
    hits, ends = [], []
    for i in range(0, len(order), 4):
        pcs = [p for s in order[i:i + 4] for p in (sites[s][0], s)]
        got = oracle(a, tmp, script, frames, pcs, extra, trace)
        gate_of = {sites[s][0]: s for s in order[i:i + 4]}
        for n, e in enumerate(got):
            if e["pc"] not in gate_of:
                continue
            site = gate_of[e["pc"]]
            nxt = got[n + 1] if n + 1 < len(got) else None
            started = bool(nxt and nxt["pc"] == site and nxt["frame"] - e["frame"] <= 1)
            hits.append((e, site, nxt if started else None))
    timer = timer_log(a, tmp, script, frames, extra)
    bounds = oracle(a, tmp, script, frames, sorted(BOUNDS) + [DISC_END, REBOUND_GATE], extra, trace, DISCS)
    rows = {r["frame"]: r for r in map(json.loads, open(trace))}
    return hits, timer, bounds, rows


def starts(name, sites, hits, timer, rows):
    recs = []
    for gate, site, start in hits:
        e = start or gate
        frame = e["frame"] + 1
        if frame not in rows:
            continue
        rec = {"run": name, "frame": frame, "site": "%x" % site, "what": SITES[site],
               "priority": sites[site][1], "started": start is not None}
        if start:
            rec["sample"] = SAMPLES[start["regs"][8]]
            rec["addr"] = "%x" % start["regs"][8]
            # A0 was pushed, so the enclosing routine's return address is next.
            sp = start["regs"][15] - STACK[0]
            rec["ret"] = "%x" % int(start["mem"][2 * sp + 8:2 * sp + 16], 16)
        rec["events"] = events(rows[frame - 1], rows[frame]) if frame - 1 in rows else []
        recs.append(rec)
    # The probes of one run cannot order two starts of the same frame; the
    # timer's control writes can.  Each start writes it 8 bytes after the site.
    by_start = collections.defaultdict(list)
    for r in recs:
        if r["started"]:
            by_start[(r["frame"], int(r["site"], 16) + 8)].append(r)
    last, order = None, {}
    for n, (frame, pc) in enumerate(timer):
        if pc == STREAM_END:
            if last:
                last["ended"] = frame
            last = None
        elif by_start.get((frame, pc)):
            if last:
                last["replaced"] = frame
            last = by_start[(frame, pc)].pop(0)
            order[id(last)] = n
        else:       # a write no start accounts for
            raise AssertionError("%s: timer write at $%x, frame %d" % (name, pc, frame))
    left = [r for v in by_start.values() for r in v]
    assert not left, "%s: starts without a timer write: %r" % (name, left)
    recs.sort(key=lambda r: (r["frame"], order.get(id(r), -1), r["site"]))
    return recs


def rebounds(name, bounds, stats, tile_frames):
    recs, kept, met, gate = [], collections.Counter(), {}, set()
    pending = None
    for e in bounds:
        slot = (e["regs"][13] - 0x6E3E) // 0x42
        if e["pc"] in BOUNDS:
            # disc+$11 as the bound is entered, before the wall rewrites it
            owner = int(e["mem"][2 * (0x42 * slot + 0x11):][:2], 16)
            met.setdefault(slot, []).append((BOUNDS[e["pc"]], owner))
        elif e["pc"] == DISC_END:
            met_now = met.pop(slot, [])
            surfaces = [b for b, _ in met_now]
            d4 = e["regs"][4] & 0xFFFF
            rings = d4 < 0x8000
            if surfaces:
                pending = {"run": name, "frame": e["frame"] + 1, "disc": slot,
                           "surfaces": surfaces, "d4": d4 - 0x10000 if d4 >= 0x8000 else d4,
                           "x": e["regs"][0] & 0xFFFF, "y": e["regs"][1] & 0xFFFF,
                           "z": e["regs"][2] & 0xFFFF,
                           "owner_in": met_now[0][1],
                           "reaches_a6c2": False}
                recs.append(pending)
            elif rings:
                stats[("no bound", "reaches $a6c2")] += 1
                pending = None
        elif e["pc"] == REBOUND_GATE and pending:
            pending["reaches_a6c2"] = True
    keep = []
    for r in recs:
        key = ("+".join(r["surfaces"]), "owner $%02x" % r["owner_in"],
               "rings" if r["reaches_a6c2"] else "silent",
               "with a tile test" if (r["frame"], True) in tile_frames else "no tile test")
        stats[key] += 1
        kept[key] += 1
        if kept[key] <= EXAMPLES:
            keep.append(r)
    return keep


def one(job):
    """One programme, in its own directory -> (starts, rebounds, stats)."""
    a, ram, meta, sites, prog = job
    stats = collections.Counter()
    with tempfile.TemporaryDirectory() as tmp:
        hits, timer, bounds, rows = record(a, ram, meta, sites, prog, tmp)
        if a.traces:
            shutil.copyfile(os.path.join(tmp, "trace"),
                            os.path.join(a.traces, prog[0] + ".ndjson"))
    tile_frames = {(e["frame"] + 1, True) for e, site, _ in hits if site in TILE_SITES}
    return (starts(prog[0], sites, hits, timer, rows),
            rebounds(prog[0], bounds, stats, tile_frames), stats)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", required=True)
    ap.add_argument("--oracle", default="./oracle/disc-oracle")
    ap.add_argument("--out", required=True)
    ap.add_argument("--rebounds-out")
    ap.add_argument("--runs", help="comma-separated programme names; default all")
    ap.add_argument("--full", action="store_true", help="do not thin --out")
    ap.add_argument("--traces", help="directory to keep each programme's trace in, "
                    "for tracecheck --sounds")
    oracle_timing.add_argument(ap)
    a = ap.parse_args()
    ram = open(a.seed, "rb").read()
    meta = json.load(open(a.seed + ".json"))
    sites = find_sites(ram)
    allstarts, allrebounds, stats, reached = [], [], collections.Counter(), collections.Counter()
    wanted = a.runs.split(",") if a.runs else None
    progs = programmes() + (st_programmes() if a.timing == "st" else [])
    jobs = [(a, ram, meta, sites, prog) for prog in progs
            if wanted is None or prog[0] in wanted]
    with ProcessPoolExecutor() as pool:
        for recs, bounced, st in pool.map(one, jobs):
            stats.update(st)
            for r in recs:
                reached[(r["site"], r["what"], r.get("sample", "(dropped)"))] += 1
            allstarts += recs
            allrebounds += bounced
    # Keep the fixture small: per run, site and outcome, the first few.
    kept, thin = collections.Counter(), []
    for r in allstarts:
        key = (r["run"], r["site"], r["started"])
        kept[key] += 1
        if a.full or kept[key] <= 8:
            thin.append(r)
    for path, recs in ((a.out, thin), (a.rebounds_out, allrebounds)):
        if not path:
            continue
        with open(path, "w") as f:
            for r in recs:
                f.write(json.dumps(r, separators=(",", ":")) + "\n")
        print("%s: %d records" % (path, len(recs)))
    print("\nstart sites reached (all runs, before thinning):")
    for k, v in sorted(reached.items(), key=lambda kv: int(kv[0][0], 16)):
        print("%6d  $%-6s %-28s %s" % (v, *k))
    print("never reached: %s" % ", ".join(
        "$%x %s" % (s, SITES[s]) for s in sorted(SITES) if "%x" % s not in {k[0] for k in reached}))
    print("\ndisc passes that met a bound:")
    for k, v in sorted(stats.items()):
        print("%6d  %s" % (v, ", ".join(k)))


if __name__ == "__main__":
    main()
