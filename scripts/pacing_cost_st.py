#!/usr/bin/env python3
"""What every main-loop iteration of the original costs, on the ST's clock.

openspec main-loop-pacing, bd discr-1e1.1.2.18.  Runs the oracle with
`--timing st` and splits each iteration's cycles by part: the update passes,
each drawing routine, and the interrupts, with the game state that could
predict each part.  `pacing_model.py` reads the same runs call by call.

The cycles of work ("elapsed") are those from the VBL the iteration starts
after to the wait at $9716; an iteration takes a second video frame when they
exceed one frame (160,256).

disc-oracle takes 8 probes and does not report USP (the sample player's
pointer), so this builds a patched copy of oracle/ in a temporary directory.
The patch changes no timing.

    python3 scripts/pacing_cost_st.py \\
        --out tests/fixtures/pacing_cost_st.ndjson
"""
import argparse, hashlib, json, os, shutil, subprocess, tempfile
from concurrent.futures import ProcessPoolExecutor

import match_whole
import sound_log
from match_probes import from_setup
from oracle_timing import ST

FRAME = 160256
VBL_AT = 64             # the VBL is raised this far into a frame (disc-oracle.c)
ENTRY, RTE = 56, 20     # an MFP or VBL exception's entry, and its return
ITER, WAIT = 0x9698, 0x9716
VBL_IN, SOUND_IN = 0x8198, 0x83D2
# handler entries and the rte instructions that end them
HANDLERS = {"vbl": ([0x8198], [0x831E]),
            "timer_a": ([0x83D2], [0x83FC, 0x840E]),
            "timer_b": ([0x8320, 0x8362], [0x8360, 0x836E]),
            "acia": ([0x8370, 0x83B2, 0x83C2],
                     [0x8388, 0x8398, 0x83A8, 0x83B0, 0x83C0, 0x83D0])}
# The main loop's calls, by the address of the first instruction of each
# stretch: (part, what runs there).
SEGMENTS = [
    (0x9698, "start", "clr $6ab6"),
    (0x969E, "restore", "$9e7a: put back the backgrounds under the sprites"),
    (0x96A2, "marks", "$ab98: restore under the wall marks"),
    (0x96A6, "tiles", "$a4a0: restore under the tile effects"),
    (0x96AA, "bonus", "$9c44: restore under the bonus icon"),
    (0x96AE, "tiles", "$a1d4"),
    (0x96B2, "tiles", "$a0f2"),
    (0x96B6, "tiles", "$a4bc: collapse steps"),
    (0x96BA, "passes", "before the first update pass"),
    (0x96BE, "passes", "$a4ea: the discs"),
    (0x96C2, "passes", "$10eac: the players and the opponent's AI"),
    (0x96C6, "passes", "$9c52: the barrier and bonus gate"),
    (0x96CA, "passes", "another pass?"),
    (0x96D0, "passes", "$10f16"),
    (0x96D4, "passes", "$c76c"),
    (0x96D8, "marks", "$ab42: draw the wall marks"),
    (0x96DC, "bonus", "$9c36: draw the bonus icon"),
    (0x96E0, "sprites", "$9d9c: sort and draw, back to front"),
    (0x96E4, "marks", "$ab64: end a mark"),
    (0x96E8, "tiles", "$a484: draw the tile effects"),
    (0x96EC, "status", "$9970..$9a36: scores, clock, bars"),
    (0x9700, "tail", "screen swap"),
]
# Calls inside a stretch: entry pc -> (return pc, memory window probed at both)
PLAYER = (0x6CA0, 0x6E40)     # the barrier's bytes too
DISCS = (0x6E3E, 0x722E)
MARKS = (0x722E, 0x731E)
EFFECTS = (0x770E, 0x775E)
COLLAPSE = (0x779E, 0x77DE)
BONUS = (0x6E00, 0x6E3E)
CALLS = {
    0x9E74: (0x9E76, PLAYER, "draw"),       # jsr (A0): one entry of the sorted list
    0x9E88: (0x9E8A, PLAYER, "restore"),    # jsr (A1): its restore
    0xAAA8: (0xAAAC, DISCS, "shadow_a"),    # inside $aa98
    0xAAB6: (0xAABA, DISCS, "shadow_b"),
    0xAABC: (0xAAC0, DISCS, "disc"),
    0xAACE: (0xAAD2, DISCS, "shadow_r"),    # inside $aac2
    0xAADC: (0xAAE0, DISCS, "shadow_r"),
    0xAAE2: (0xAAE6, DISCS, "disc_r"),
    0xA4C6: (0xA4CC, COLLAPSE, "collapse"),
    0xA4AC: (0xA4B2, EFFECTS, "effect_r"),
    0xA494: (0xA496, EFFECTS, "effect"),
    0xABA4: (0xABA8, MARKS, "mark_r"),
    0xAB54: (0xAB5A, MARKS, "mark"),
    0xAB76: (0xAB7A, MARKS, "mark_end"),
    0x10EC6: (0x10ECA, BONUS, "ai"),        # bsr $d2cc
    0x9C3C: (0x9C42, BONUS, "bonus_draw"),  # jsr $1490c
    0x9C4A: (0x9C50, BONUS, "bonus_r"),     # jsr $148c2
    0x99EE: (0x99F4, BONUS, "icon"),        # jsr $150ae: a won round, or none
    0x9A0A: (0x9A10, BONUS, "icon"),
    0x9A3E: (0x9A44, BONUS, "power"),       # jsr $150f0: player one's held power
    0x9A4C: (0x9700, BONUS, "power"),       # jmp $15158: player two's
}
# read at both a restore and a draw of a disc record
COLLAPSE_SIZE = 0x14C3E     # D4 = columns - 1, D3 = rows - 1
STATE = (0x6AB4, 0x77E0)


def build(oracle, tmp):
    """A copy of oracle/ with room for every probe, and USP after A7."""
    d = os.path.join(tmp, "oracle")
    shutil.copytree(oracle, d, ignore=shutil.ignore_patterns("disc-oracle", "*.o"))
    path = os.path.join(d, "disc-oracle.c")
    src = open(path).read()
    for old, new in [("#define PROBE_MAX 8", "#define PROBE_MAX 96"),
                     ('    fprintf(probe_out, "],\\"lo\\":%u,\\"mem\\":\\"", lo);',
                      '    fprintf(probe_out, ",%u],\\"lo\\":%u,\\"mem\\":\\"",\n'
                      '            m68k_get_reg(NULL, M68K_REG_USP), lo);')]:
        assert src.count(old) == 1, "disc-oracle.c changed: " + old
        src = src.replace(old, new)
    open(path, "w").write(src)
    subprocess.run(["make", "-C", d], check=True, stdout=subprocess.DEVNULL,
                   stderr=subprocess.DEVNULL)
    return os.path.join(d, "disc-oracle")


def probes():
    """{pc: window} of everything collect() probes."""
    w = {}
    for pc in (s[0] for s in SEGMENTS):
        w[pc] = STATE if pc in (ITER, 0x96D0) else (0x6C00, 0x6D80)
    w[WAIT] = (0x6C00, 0x6D80)
    for ins, outs in HANDLERS.values():
        for pc in ins + outs:
            w[pc] = (0x6C00, 0x6D80) if pc == VBL_IN else (0x6AB4, 0x6AB6)
    for pc, (ret, window, _) in CALLS.items():
        w[pc] = w[ret] = window
    w[COLLAPSE_SIZE] = (0x6AB4, 0x6AB6)
    return w


# ---- the runs --------------------------------------------------------------
def patched(meta, ram, out):
    """Write `ram` as a seed with `meta`, the registers of the seed it is from."""
    open(out, "wb").write(ram)
    json.dump(dict(meta, sha256=hashlib.sha256(ram).hexdigest()),
              open(out + ".json", "w"))


def runs(challenge, training):
    """(name, seed to start from, ram patch or None, script, frames)."""
    programme = {p[0]: p for p in sound_log.programmes()}

    def setup(seed, ram):
        return from_setup(ram, json.load(open(seed + ".json")), match_whole.OPPONENT, True)

    out = [("idle", challenge, None, "", 700),
           ("training", training, None, "", 700)]
    out += [("whole%d" % k, challenge, setup, match_whole.script(k), 900)
            for k in (10, 376)]
    out += [(n, challenge, None, programme[n][2], 600)
            for n in ("leftright", "hold_right", "rand9")]
    return out


# ---- collecting ------------------------------------------------------------
def be(m, lo, a, n):
    return int.from_bytes(m[a - lo:a - lo + n], "big")


def collect(exe, run, ram_of, tmp):
    """The iterations of one run, each with its stretches and calls, net of the
    interrupts inside them."""
    name, seed, patch, script, frames = run
    d = os.path.join(tmp, name)
    os.makedirs(d)
    ram = open(seed, "rb").read()
    meta, extra = json.load(open(seed + ".json")), []
    if patch:
        ram, meta, extra = patch(seed, ram)
    sp = os.path.join(d, "seed")
    patched(meta, ram, sp)
    open(os.path.join(d, "script"), "w").write(script)
    cmd = [exe, *ST, *extra, "--seed", sp, "--script", os.path.join(d, "script"),
           "--frames", str(frames), "--trace", os.devnull,
           "--probe-out", "/dev/stdout"]
    if patch:
        cmd.append("--permissive")      # as match_whole.py resumes at set-up
    for pc, (lo, hi) in probes().items():
        cmd += ["--probe", hex(pc), hex(lo), hex(hi)]
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
    events = (json.loads(l) for l in p.stdout if l.startswith('{"pc"'))
    out = list(iterations(events, ram))
    p.stdout.close()
    p.wait()
    shutil.rmtree(d)
    return name, out


def iterations(events, ram):
    ins = {pc: k for k, (i, _) in HANDLERS.items() for pc in i}
    outs = {pc: k for k, (_, o) in HANDLERS.items() for pc in o}
    segment = {s[0]: s for s in SEGMENTS}
    stack = []          # open interrupts: [kind, start, cost of nested ones]
    irq_total = 0       # cycles of all finished interrupts
    it = None
    seg = None          # (pc, start, irq_total at start)
    opened = {}         # return pc -> [kind, stretch, event, irq_total, inside]
    vbl_path = []       # per VBL handler of the iteration, what it has to do
    size = None
    early = {}          # interrupts since the last VBL, before $9698
    for e in events:
        pc, cyc = e["pc"], e["cyc"]
        if pc == VBL_IN:
            if it is None:
                early, vbl_path = {}, []
            vbl_path.append(vbl_key(bytes.fromhex(e["mem"]), e["lo"]))
        if pc in ins:
            stack.append([ins[pc], cyc - ENTRY, 0])
            continue
        if pc in outs:
            if not stack:
                continue
            kind, start, nested = stack.pop()
            whole = cyc + RTE - start
            if stack:
                stack[-1][2] += whole
            else:
                irq_total += whole
            into = early if it is None else it["irq"]
            if it is not None or cyc >= 0:
                c = into.setdefault(kind, [0, 0])
                c[0] += whole - nested
                c[1] += 1
            continue
        if pc == ITER:
            if it is not None:
                it = None       # the previous one never reached its wait
            f = int((cyc - VBL_AT) // FRAME)
            start = f * FRAME + VBL_AT
            m = bytes.fromhex(e["mem"])
            it = {"frame": f, "start": start, "irq": early, "seg": {}, "calls": [],
                  "vbl_path": vbl_path,
                  "state": state(m, e["regs"][16], ram)}
            # the way from the VBL to here outside the handlers
            it["prologue"] = int(cyc - start) - sum(c for c, _ in early.values())
            early, opened = {}, {}
            seg = (pc, cyc, irq_total)
            continue
        if it is None:
            continue
        if pc in segment or pc == WAIT:
            spc, t0, i0 = seg
            it["seg"][spc] = it["seg"].get(spc, 0) + int(cyc - t0) - (irq_total - i0)
            seg = (pc, cyc, irq_total)
            if pc == 0x96D0:
                it["sample_after_passes"] = sample_left(
                    bytes.fromhex(e["mem"]), e["lo"], e["regs"][16], ram)
        if pc == WAIT:
            it["elapsed"] = int(cyc - it["start"])
            yield it
            it = None
            continue
        if pc == COLLAPSE_SIZE:
            size = (e["regs"][3] & 0xFFFF, e["regs"][4] & 0xFFFF)
            continue
        if pc in CALLS:
            ret, _, kind = CALLS[pc]
            opened[ret] = [kind, seg[0], e, irq_total, 0]
            size = None
        elif pc in opened:
            kind, spc, a, i0, inside = opened.pop(pc)
            key, n, s = feature(kind, a, e, size)
            net = int(cyc - a["cyc"]) - (irq_total - i0)
            for o in opened.values():       # the call this one is inside
                o[4] += net
            it["calls"].append((spc, kind, key, n, s, net - inside))


def sample_left(m, lo, usp, ram):
    """Bytes of the playing sample still to be sent; 0 if none."""
    if not m[0x6C5B - lo]:
        return 0
    end = ram.find(b"\0", usp)
    return end - usp if end >= 0 else 0


def vbl_key(m, lo):
    """What one VBL handler has to do, from the machine at its entry."""
    byte = lambda a: m[a - lo]
    wait = be(m, lo, 0x6C52, 2) == 0
    fade = (1 if byte(0x6C4C) and wait else 0) + (2 if byte(0x6C4D) and wait else 0)
    clock = 0
    if byte(0x6C80):
        clock = 2 if byte(0x6C81) == 0 else 1
    return "b%d:c%d:f%d" % (byte(0x6C4A) != 0, clock, fade)


def state(m, usp, ram):
    lo = STATE[0]
    byte = lambda a: m[a - lo]
    live = [i for i in range(8) if byte(0x6E3E + 0x42 * i + 0x10)]
    drawn_trail = sum(byte(0x704E + 0x1E * k + 4) >= 0x80 for i in live for k in (2 * i, 2 * i + 1))
    return {
        "passes": be(m, lo, 0x6AB8, 2) + 1,
        "discs": len(live),
        "trails": drawn_trail,
        "p1_rows": be(m, lo, 0x6CF4, 2) + 1,
        "p2_rows": be(m, lo, 0x6D74, 2) + 1,
        "collapsing": sum(byte(0x779E + 0x10 * i) != 0 for i in range(4)),
        "effects": sum(byte(0x770E + 0x14 * i + 0x12) != 0 for i in range(4)),
        "marks": sum(byte(0x722E + 0x28 * i + 0x0A) != 0 for i in range(6)),
        "sample": sample_left(m, lo, usp, ram),
        "barrier": byte(0x6E17),
        "bonus": byte(0x6E16),
    }


def feature(kind, a, b, size):
    """(variant, loop count, shift) of one call, from the machine at its entry
    `a` and its return `b`: what a model of the routine's cost may use."""
    lo = a["lo"]
    m0, m1 = bytes.fromhex(a["mem"]), bytes.fromhex(b["mem"])
    reg = a["regs"]
    byte = lambda m, x: m[x - lo]
    word = lambda m, x: be(m, lo, x, 2)
    if kind in ("ai", "bonus_r"):
        return "%d" % (kind == "bonus_r" and word(m0, 0x6E34) != 0), 0, 0
    if kind in ("icon", "power"):
        return "%x:%d" % (a["pc"], reg[1] & 0xFF != 0), 0, 0
    if kind == "bonus_draw":
        return "%d" % (byte(m0, 0x6E16) >= 0x80), 0, 0
    if kind == "draw":
        r = reg[8] & 0xFFFFFF
        if r == 0xAA98:
            return "%x" % r, 0, 0
        if r == 0x12438:        # the barrier: a fixed 38 rows while it is out
            return "%x:%d" % (r, byte(m0, 0x6E17) >= 0x80), 0, 0
        rec = 0x6D20 if r == 0x14072 else 0x6CA0
        hidden = byte(m0, rec + 0x0B) < 0x80
        if hidden:
            return "%x:hidden" % r, 0, 0
        rows = word(m1, rec + 0x54) + 1
        width, flip = byte(m1, rec + 0x14), byte(m1, rec + 0x15) != 0
        return ("%x:w%d:f%d" % (r, width, flip), rows, b["regs"][5] & 15)
    if kind == "restore":
        r = reg[9] & 0xFFFFFF
        if r == 0xAAC2:
            return "%x" % r, 0, 0
        if r == 0x123EE:
            return "%x:%d" % (r, word(m0, 0x6E34) != 0), 0, 0
        rec = 0x6D20 if r == 0x13FF4 else 0x6CA0
        rows, mode = word(m0, rec + 0x56), byte(m0, rec + 0x59)
        shadow = word(m0, rec + 0x68) != 0
        kindw = "none" if not rows else "w" if mode >= 0x80 else "z" if not mode else "p"
        return "%x:%s:s%d" % (r, kindw, shadow), rows + 1 if rows else 0, 0
    a5 = reg[13] & 0xFFFFFF
    if kind in ("shadow_a", "shadow_b"):
        if byte(m0, a5 + 4) < 0x80:
            return "off", 0, 0
        rows = word(m1, a5 + 0x1A) + 1
        flags = "%d" % (byte(m0, a5 + 8) != 0)
        return "on:%s" % flags, rows, word(m0, a5) & 15
    if kind == "shadow_r":
        return "%d" % (word(m0, a5 + 0x1C) != 0), 0, 0
    if kind == "disc_r":
        return "%d%d" % (word(m0, a5 + 0x3C) != 0, word(m0, a5 + 0x2C) != 0), \
            0, 0
    if kind == "disc":
        if byte(m0, a5 + 0x10) < 0x80:
            return "retiring", 0, 0
        rows = word(m1, a5 + 0x2A) + 1
        return ("%d:%d" % (byte(m0, a5 + 0x11) != 0, word(m1, a5 + 0x3A) + 1),
                rows, word(m0, a5 + 0x0C) & 15)
    if kind == "collapse":
        a6 = reg[14] & 0xFFFFFF
        first = byte(m0, a6)
        phase = "steady" if word(m0, a6 + 2) else "start" if first < 0x80 else "cont"
        rows, cols = (size[0] + 1, size[1] + 1) if size else (0, 0)
        return phase, rows, cols
    if kind == "effect_r":
        rec = a5
        return "%d" % (be(m0, lo, rec + 0x0E, 4) != 0), 0, 0
    if kind == "effect":
        h = reg[8] & 0xFFFFFF
        return "%x:%d" % (h, byte(m0, a5 + 0x12) >= 0x80), 0, 0
    if kind == "mark_r":
        rows = word(m0, a5 + 0x26)
        return "%d" % (rows != 0), rows + 1 if rows else 0, 0
    if kind in ("mark", "mark_end"):
        if byte(m0, a5 + 0x0A) < 0x80:
            return "off", 0, 0
        rows = word(m1, a5 + 0x24)
        shift = (word(m0, a5) + word(m0, a5 + 6)) & 15
        return "on:%d" % (byte(m0, a5 + 0x0B) != 0), rows + 1 if rows else 0, shift
    raise AssertionError(kind)


# ---- the fixture -----------------------------------------------------------
PARTS = ["passes", "restore", "tiles", "discs", "players", "barrier", "marks",
         "bonus", "status", "other"]
STATE_KEYS = ["passes", "discs", "trails", "p1_rows", "p2_rows", "collapsing",
              "effects", "marks", "sample", "barrier", "bonus"]
IRQS = ["vbl", "timer_a", "timer_b", "acia"]


def part_of(call, spc):
    """The part one call's cycles belong to."""
    spcs = {s[0]: s[1] for s in SEGMENTS}
    kind, key = call[1], call[2]
    if kind in ("draw", "restore"):
        if key.startswith(("aa98", "aac2")):
            return "discs"
        if key.startswith(("12438", "123ee")):
            return "barrier"
        return "players"
    if kind in ("shadow_a", "shadow_b", "shadow_r", "disc", "disc_r"):
        return "discs"
    return spcs[spc]


def parts(it):
    """{part: cycles} of one iteration, interrupts apart."""
    name = {s[0]: s[1] for s in SEGMENTS}
    out = dict.fromkeys(PARTS, 0)
    for spc, cyc in it["seg"].items():
        for c in it["calls"]:
            if c[0] == spc:
                out[part_of(c, spc)] += c[5]
                cyc -= c[5]
        seg = name[spc]
        if seg in ("start", "tail", "sprites", "restore"):
            seg = "other"
        out[seg] += cyc
    return out


def row(name, k, it, span):
    p = parts(it)
    # What is left is the way from the VBL to $9698 outside the handlers: the
    # end of the wait loop and the code up to the top of the loop.
    p["other"] += it["elapsed"] - sum(p.values()) - sum(c for c, _ in it["irq"].values())
    return [name, k, it["frame"], span, it["elapsed"],
            [p[x] for x in PARTS],
            [it["irq"].get(x, [0, 0])[0] for x in IRQS],
            it["irq"].get("timer_a", [0, 0])[1],
            [it["state"][x] for x in STATE_KEYS]]


def arguments(ap):
    ap.add_argument("--challenge", default="seeds/match_challenge.seed")
    ap.add_argument("--training", default="seeds/match_training.seed")
    ap.add_argument("--oracle-dir", default="oracle")
    ap.add_argument("--jobs", type=int, default=2)
    return ap


def gather(a, only=None):
    """{run: [iteration]} of every run (or those named in `only`)."""
    todo = [r for r in runs(a.challenge, a.training) if not only or r[0] in only]
    with tempfile.TemporaryDirectory() as tmp:
        exe = build(a.oracle_dir, tmp)
        with ProcessPoolExecutor(a.jobs) as pool:
            done = pool.map(_collect, [(exe, r[0], a.challenge, a.training, tmp) for r in todo])
            return dict(done)


def _collect(job):
    exe, name, challenge, training, tmp = job      # (ram patches do not pickle)
    run = next(r for r in runs(challenge, training) if r[0] == name)
    return collect(exe, run, None, tmp)


def main():
    ap = arguments(argparse.ArgumentParser(description=__doc__.splitlines()[0]))
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    got = gather(a)
    lines = [json.dumps({"columns": ["run", "iteration", "frame", "frames", "elapsed",
                                     PARTS, IRQS, "timer_a_irqs", STATE_KEYS],
                         "frame_cycles": FRAME}, separators=(",", ":"))]
    for name, its in got.items():
        for k in range(len(its) - 1):       # the last one's span is not known
            lines.append(json.dumps(row(name, k, its[k], its[k + 1]["frame"] - its[k]["frame"]),
                                    separators=(",", ":")))
    open(a.out, "w").write("\n".join(lines) + "\n")
    for name, its in got.items():
        n = len(its) - 1
        long = sum(its[k + 1]["frame"] - its[k]["frame"] > 1 for k in range(n))
        wrong = [k for k in range(n)
                 if (its[k + 1]["frame"] - its[k]["frame"] > 1) != (its[k]["elapsed"] > FRAME)]
        print("%-10s %4d iterations, %3d of 2+ frames; elapsed > a frame disagrees: %s"
              % (name, n, long, wrong[:5] or "never"))


if __name__ == "__main__":
    main()
