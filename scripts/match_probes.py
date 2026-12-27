#!/usr/bin/env python3
"""Ground truth for how a match is set up, timed and ended (round-rules 1).

Everything here is the original 68000 code run by disc-oracle; nothing comes
from disc-core.  Twelve files are written to --out:

match_setup.ndjson  the setup chain run once per (mode, opponent, strength
                    value of player 1), plus one "entrance" record per opponent
match_clock.ndjson  the clock in the VBL handler ($81dc) on chosen states
match_end.ndjson    the end block ($9746-$97e2) on chosen states, and whole
                    runs of the match loop from patched copies of the seed
match_tiles.ndjson  the two wall routines on one cell (round-rules 2.4)
match_hits.ndjson   the body hit of each side on chosen energies (round-rules
                    3.2) and the owner transfer at each wall in each mode
match_score.ndjson  an oracle trace of a match with bonus tiles patched out, in
                    which player 2 scores by a hit and by destroyed tiles
match_timeup_*.ndjson  oracle traces from time-up to the exit: each side ahead,
                    a tie, and training (round-rules 4)
match_keys.ndjson   an oracle trace with a pause and then escape (round-rules 4)
match_entrance.ndjson  an oracle trace from match setup to player control,
                    with player 1 holding right from frame 40

The setup chain and the clock are reached with --call through a few bytes of
code placed in free RAM.  Where a routine does not return by itself, an RTS is
written at its exit; the code under test is otherwise untouched.

    python3 scripts/match_probes.py --seed seeds/match_challenge.seed \\
        --oracle oracle/disc-oracle --out tests/fixtures
"""
import argparse, hashlib, json, os, struct, subprocess, tempfile
from oracle_timing import LEGACY, ST  # reports/main-loop-pacing.md section 7

TRAMP = 0xF0000
# $9628's chain without the screen and file loading ($92b6, $154dc, $115d4,
# $123be), led by $116ac, which picks the opponent record from the mode.
CHAIN = [0x116AC, 0x9E92, 0xA208, 0xA238, 0xA224, 0xA4D6, 0xAA50, 0xAB84,
         0xCE7E, 0x11684, 0x1147E, 0xCCBA, 0x9A52, 0x99A8]
STATE = (0x6A00, 0x7A60)        # globals, players, discs, tiles, records
P1_RECORD_STRENGTH = 0x79BE + 8  # ($6d18) points at $79be in this seed
MATCH_START_PC = 0x963E         # arena setup, after the loading routines
ROSTER = 0x77DE                 # the 32-byte record of opponent 15, then 14..1
# $9e92 ends in "jsr $121d0", which only draws the floors and does not return
# with interrupts masked.  The calls replace it with three NOPs.
DRAW_FLOORS = 0x9EDA


class Ram:
    """A RAM image, or a window of one starting at `base`."""
    def __init__(self, data, base=0):
        self.m, self.base = bytearray(data), base

    def b(self, a):
        return self.m[a - self.base]

    def w(self, a):
        return struct.unpack_from(">H", self.m, a - self.base)[0]

    def s(self, a):
        return struct.unpack_from(">h", self.m, a - self.base)[0]

    def put(self, a, data):
        self.m[a - self.base:a - self.base + len(data)] = data

    def pb(self, a, v):
        self.m[a - self.base] = v & 0xFF

    def pw(self, a, v):
        self.put(a, struct.pack(">H", v & 0xFFFF))


def jsr(a):
    return b"\x4e\xb9" + struct.pack(">I", a)


RTS = b"\x4e\x75"


def call(a, ram, addr, windows, patches):
    """Run `addr` once per patch function; yield (input windows, output)."""
    states, blob = [], bytearray()
    for patch in patches:
        m = Ram(ram)
        patch(m)
        win = [bytes(m.m[lo:hi]) for lo, hi in windows]
        states.append(win)
        blob += b"".join(win)
    with tempfile.TemporaryDirectory() as tmp:
        i, o = os.path.join(tmp, "i"), os.path.join(tmp, "o")
        open(i, "wb").write(blob)
        cmd = [a.oracle, *LEGACY, "--seed", a.seed, "--call", hex(addr), i, o]
        for lo, hi in windows:
            cmd += ["--call-window", hex(lo), hex(hi)]
        subprocess.run(cmd, check=True, stderr=subprocess.DEVNULL)
        out = open(o, "rb").read()
    size = sum(hi - lo for lo, hi in windows) + 1
    assert len(out) == size * len(states)
    for k, win in enumerate(states):
        rec = out[k * size:(k + 1) * size]
        assert rec[-1] == 0, "call %d did not return" % k
        at, outs = 0, []
        for lo, hi in windows:
            outs.append(Ram(rec[at:at + hi - lo], lo))
            at += hi - lo
        yield [Ram(w, lo) for w, (lo, _) in zip(win, windows)], outs


# ---- setup ---------------------------------------------------------------
def dirty(m, mode, opp, strength):
    """Put values setup has to overwrite, so that what it writes shows."""
    m.pb(0x6CA0, mode)
    m.pw(0x6C60, opp)
    m.pw(P1_RECORD_STRENGTH, strength)
    for i in range(32):
        m.put(0x759E + 8 * i, b"\x00\x09\x00\x09")
    for i in range(8):
        m.put(0x6E3E + 0x42 * i + 0x10, b"\xff\xff")
    for a in (0x6CAB, 0x6CAC, 0x6CAD, 0x6D2B, 0x6D2C, 0x6D2D, 0x6C82, 0x6C83):
        m.pb(a, 0xFF)
    for a in (0x6D12, 0x6D14, 0x6D92, 0x6D0A, 0x6D8A, 0x6D0C, 0x6D8C):
        m.pw(a, 0x0909)
    m.put(0x6C7C, b"\x09\x09\x09\x09")
    m.pb(0x6C80, 0)


def fighter(m, p2):
    b = 0x6D20 if p2 else 0x6CA0
    return {"x": m.w(b + 2), "z": m.w(b + 4), "y": m.w(b + 6),
            "state": m.b(b + 0x0E), "flags": [m.b(b + 0x0B), m.b(b + 0x0C), m.b(b + 0x0D)],
            "energy": m.s(b + (0x74 if p2 else 0x76)), "reach": m.s(b + 0x12),
            "speed": m.s(b + 0x6E), "damage": m.s(b + 0x70),
            "discs_out": m.s(b + 0x6A), "disc_cap": m.s(b + 0x6C), "score": m.w(b + 0x72)}


def setup_records(a, ram):
    code = b"".join(jsr(x) for x in CHAIN) \
        + bytes.fromhex("42386c83" "42786c9c") + RTS        # as at $9682
    cases = [(2, opp, 0) for opp in range(1, 19)]
    # Player 1's strength value at, and one below, every threshold of $11542.
    cases += [(2, 15, v) for t in (256, 512, 1024, 2048, 4096, 8192, 16384)
              for v in (t - 1, t)]
    cases += [(1, 15, 0), (0, 15, 0)]     # training, and two players

    def patch(mode, opp, strength):
        def f(m):
            dirty(m, mode, opp, strength)
            m.put(TRAMP, code)
            m.put(DRAW_FLOORS, b"\x4e\x71" * 3)
        return f
    windows = [STATE, (TRAMP, TRAMP + 0x80), (DRAW_FLOORS, DRAW_FLOORS + 6)]
    for (mode, opp, strength), (_, out) in zip(
            cases, call(a, ram, TRAMP, windows, [patch(*c) for c in cases])):
        m = out[0]
        yield {"kind": "setup", "mode": mode, "opp": opp, "p1_strength": strength,
               "opp_after": m.w(0x6C60),
               # 16 cells written from $759e, 16 from $761e: [type, hp]
               "far": [[m.w(0x759E + 8 * i), m.w(0x759E + 8 * i + 2)] for i in range(16)],
               "near": [[m.w(0x761E + 8 * i), m.w(0x761E + 8 * i + 2)] for i in range(16)],
               "discs": [[m.b(0x6E3E + 0x42 * i + 0x10), m.b(0x6E3E + 0x42 * i + 0x11)]
                         for i in range(8)],
               "clock": list(m.m[0x6C7C - m.base:0x6C80 - m.base]),
               "clock_sub": m.b(0x6C81), "clock_run": m.b(0x6C80),
               "time_up": m.b(0x6C82), "finished": m.b(0x6C83),
               "p1": fighter(m, False), "p2": fighter(m, True)}


# ---- whole runs ----------------------------------------------------------
def run(a, ram, meta, frames, tmp, script="", permissive=False, window=None, trace=None,
        extra=()):
    seed, sc = os.path.join(tmp, "p.seed"), os.path.join(tmp, "s")
    trace = trace or os.path.join(tmp, "t.ndjson")
    open(seed, "wb").write(ram)
    json.dump(dict(meta, sha256=hashlib.sha256(ram).hexdigest()), open(seed + ".json", "w"))
    open(sc, "w").write(script)
    cmd = [a.oracle, *LEGACY, "--seed", seed, "--script", sc, "--frames", str(frames), "--trace", trace,
           *extra]
    if permissive:
        cmd.append("--permissive")
    p = subprocess.run(cmd, stderr=subprocess.DEVNULL)
    # Status 4 is the first floppy access, which ends every finished match.
    assert p.returncode in (0, 4), p.returncode
    return [json.loads(x) for x in open(trace) if x.endswith("}\n")]


def from_setup(ram, meta, opp, st=False):
    """The seed, resumed at match setup instead of where it was interrupted:
    (RAM, seed meta, further oracle arguments).

    Legacy (`st` false) moves the PC and picks the opponent, no more, as the
    committed legacy recordings were made: they are entered with a match still
    running, so the set-up's fade from black never ends.

    Under ST timing the state is that of a set-up reached through the game's own
    exit and screens (tests/fixtures/setup_state_hatari.ndjson, bd
    discr-1e1.1.2.26): no match or clock running, no sample playing, the
    colours black and player two's record the opponent's."""
    m = Ram(ram)
    sp = meta["registers"]["ISP"]           # SR word, then the PC long
    m.put(sp + 2, struct.pack(">I", MATCH_START_PC))
    m.pw(0x6C60, opp)
    if not st:
        return bytes(m.m), meta, []
    m.pb(0x6C4A, 0)                         # the exit's $97f4
    m.pb(0x6C80, 0)                         # and $97ea
    m.pb(0x6C5B, 0)                         # $8402, $8406: the sample is over
    m.pb(0x6C5C, 0)
    if opp <= 15:                           # $116ac, as CHALLENGE picks it
        m.put(0x6D96, struct.pack(">I", ROSTER + 32 * (15 - opp)))
    meta = dict(meta, mfp=dict(meta["mfp"], TACR=0))    # $83fe
    return bytes(m.m), meta, ["--palette-black"]        # the exit's $9802


def entrance_records(a, ram, meta):
    with tempfile.TemporaryDirectory() as tmp:
        for opp in range(1, 19):
            start_ram, start_meta, extra = from_setup(ram, meta, opp)
            t = run(a, start_ram, start_meta, 140, tmp, permissive=True, extra=extra)
            entering = [f for f in t if f["player"][0]["state"] == 0x1C]
            start, control = entering[0]["frame"], entering[-1]["frame"] + 1
            yield {"kind": "entrance", "opp": opp, "start_frame": start,
                   "control_frame": control,
                   "p2_entered": entering[0]["player"][1]["state"] == 0x1C,
                   "p1_x": t[control]["player"][0]["x"], "p2_x": t[control]["player"][1]["x"],
                   "p1_y": t[control]["player"][0]["y"], "p2_y": t[control]["player"][1]["y"],
                   "clock_at_control": t[control]["clock"],
                   "clock_sub_at_control": t[control]["clock_sub"]}


# ---- clock ---------------------------------------------------------------
def clock_records(a, ram):
    clock = (0x6C00, 0x6E00)
    exits = [(0x8230, 0x8232), (0x8250, 0x8252)]

    def patch(digits, sub, running):
        def f(m):
            m.put(0x6C7C, bytes(digits))
            m.pb(0x6C81, sub)
            m.pb(0x6C80, running)
            m.pb(0x6C82, 0)
            m.put(0x8230, RTS)
            m.put(0x8250, RTS)
        return f
    cases = [(d, sub, run_) for d in
             ([0, 5, 0, 0], [0, 4, 5, 9], [0, 1, 0, 0], [1, 0, 0, 0],
              [0, 0, 1, 0], [0, 0, 0, 1], [0, 0, 0, 0])
             for sub in (0x31, 1, 0) for run_ in (0xFF, 0)]
    for (digits, sub, running), (_, out) in zip(cases, call(
            a, ram, 0x81DC, [clock] + exits, [patch(*c) for c in cases])):
        m = out[0]
        yield {"kind": "tick", "in": {"clock": digits, "sub": sub, "run": running},
               "out": {"clock": list(m.m[0x7C:0x80]), "sub": m.b(0x6C81),
                       "time_up": m.b(0x6C82)}}

    # How many VBLs from a fresh clock to time-up: call $81dc until $6c82.
    count = TRAMP + 0x30
    loop = jsr(0x81DC) + b"\x52\xb9" + struct.pack(">I", count) + b"\x4a\x38\x6c\x82"
    code = loop + bytes([0x67, (-(len(loop) + 2)) & 0xFF]) + RTS
    starts = ([0, 0, 0, 1], [0, 0, 0, 2], [0, 0, 1, 0], [0, 1, 0, 0])

    def cpatch(digits):
        def f(m):
            patch(digits, 0x31, 0xFF)(m)
            m.put(TRAMP, code)
            m.put(count, bytes(4))
        return f
    windows = [clock] + exits + [(TRAMP, TRAMP + 0x40)]
    for digits, (_, out) in zip(starts, call(a, ram, TRAMP, windows,
                                             [cpatch(d) for d in starts])):
        yield {"kind": "countdown", "clock": digits, "sub": 0x31,
               "vbls_to_time_up": struct.unpack_from(">I", out[3].m, 0x30)[0]}


# ---- end block -----------------------------------------------------------
def end_records(a, ram):
    state, mark = (0x6A00, 0x6E00), 0xF0100

    def stub(v):                                # move.b #v,mark.l ; rts
        return b"\x13\xfc\x00" + bytes([v]) + struct.pack(">I", mark) + RTS
    windows = [state, (0x9698, 0x96A2), (0x97EA, 0x97F4), (mark, mark + 2)]

    def patch(c):
        def f(m):
            m.pb(0x6CA0, c["mode"])
            m.pb(0x6C83, c["finished"])
            m.pb(0x6C82, c["time_up"])
            m.pw(0x6D12, c["score"][0])
            m.pw(0x6D92, c["score"][1])
            m.pb(0x6C56, c["key"])
            for a_ in (0x6CAB, 0x6CAC, 0x6CAD, 0x6D2B, 0x6D2C, 0x6D2D, 0x6C5A):
                m.pb(a_, 0)
            m.pw(0x6C9C, 0)
            m.put(0x9698, stub(2))              # loop on
            m.put(0x97EA, stub(1))              # leave the match
            m.put(mark, bytes(2))
        return f

    def case(mode=2, finished=0, time_up=0, score=(0, 0), key=0):
        return {"mode": mode, "finished": finished, "time_up": time_up,
                "score": list(score), "key": key}
    cases = [case(mode=md, finished=fi) for md in (0, 1, 2, 3) for fi in (0, 1, 2, 3)]
    scores = ((0, 0), (0x0006, 0x0004), (0x0004, 0x0006), (0x0100, 0x0009),
              (0x0009, 0x0100), (0x0102, 0x0102))
    cases += [case(mode=md, time_up=255, score=sc) for md in (0, 1, 2, 3) for sc in scores]
    cases += [case(finished=1, time_up=255, score=(1, 0)),
              case(key=1), case(key=1, time_up=255, score=(1, 0)),
              case(key=0x19), case(key=0x81)]
    for c, (_, out) in zip(cases, call(a, ram, 0x9746, windows, [patch(x) for x in cases])):
        m, went = out[0], out[3].b(mark)
        yield {"kind": "block", "in": c,
               "out": {"leaves": {1: True, 2: False}[went],
                       "p1_flags": [m.b(0x6CAC), m.b(0x6CAD)],
                       "p2_flags": [m.b(0x6D2C), m.b(0x6D2D)],
                       "mode": m.b(0x6CA0), "abandoned": m.b(0x6C5A)}}


def events(trace):
    """The frames where the match record changes."""
    keys = ("score", "time_up", "finished", "end_flags", "clock_run", "in_match",
            "mode_6da0", "pause_6c57")
    out, prev = [], None
    for f in trace:
        cur = {k: f[k] for k in keys if k != "mode_6da0"}
        cur["p_state"] = [p["state"] in (0x17, 0x1A) for p in f["player"]]
        if cur != prev:
            out.append({"frame": f["frame"], "clock": f["clock"], "score": f["score"],
                        "time_up": f["time_up"], "finished": f["finished"],
                        "end_flags": f["end_flags"], "clock_run": f["clock_run"],
                        "in_match": f["in_match"], "pause": f["pause_6c57"],
                        "energy": [p["energy"] for p in f["player"]],
                        "states": [p["state"] for p in f["player"]]})
        prev = cur
    return out


def run_records(a, ram, meta):
    def patched(digits=None, score=None, mode=None):
        m = Ram(ram)
        if digits:
            m.put(0x6C7C, bytes(digits))
            m.pb(0x6C81, 0x31)
        if score:
            m.pw(0x6D12, score[0])
            m.pw(0x6D92, score[1])
        if mode is not None:
            m.pb(0x6CA0, mode)
        return bytes(m.m)
    soon = [0, 0, 0, 1]
    cases = [
        ("time_up_p1_ahead", {"digits": soon, "score": (5, 0)}, ""),
        ("time_up_p2_ahead", {"digits": soon, "score": (0, 5)}, ""),
        ("time_up_tie", {"digits": soon}, ""),
        ("time_up_training", {"digits": soon, "score": (0, 5), "mode": 1}, ""),
        ("escape", {}, "k 100 01 1\nk 102 01 0\n"),
        ("pause", {}, "k 100 19 1\nk 101 19 0\nk 300 19 1\nk 301 19 0\n"),
    ]
    with tempfile.TemporaryDirectory() as tmp:
        for name, patch, script in cases:
            t = run(a, patched(**patch), meta, 1500, tmp, script=script)
            yield {"kind": "run", "name": name,
                   "patch": {k: list(v) if isinstance(v, tuple) else v for k, v in patch.items()},
                   "script": script, "frames": len(t), "events": events(t)}


# ---- score ---------------------------------------------------------------
SCORE_RNG = 60                  # $6c5d: gives a hit and two tiles early
SCORE_RNG_ST = 44               # the same three points under ST timing
SCORE_FRAMES = 233


def score_trace(a, ram, meta, path):
    """A match from the seed with the two writes that flag a tile as a bonus
    ($9b2c, $9b36) replaced by NOPs, so that every point is a hit or a
    destroyed tile, and the random byte set."""
    m = Ram(ram)
    for at in (0x9B2C, 0x9B36):
        assert m.w(at) == 0x0070            # ori.w
        m.put(at, b"\x4e\x71" * 3)
    m.pb(0x6C5D, SCORE_RNG_ST if LEGACY == ST else SCORE_RNG)
    with tempfile.TemporaryDirectory() as tmp:
        t = run(a, bytes(m.m), meta, SCORE_FRAMES, tmp, trace=path)
    assert t[-1]["score"] == [0, 3], t[-1]["score"]
    print(path, os.path.getsize(path))


# ---- time-up, pause and escape, as replayable traces -----------------------
END_TRACE_SUB = 10              # frames left of 0:00, so time is up at once
END_TRACES = [
    # name, score words, mode byte, rows kept (0: to the exit), key script
    ("p1", (5, 0), 2, 0, ""),
    ("p2", (0, 5), 2, 0, ""),
    ("tie", (0, 0), 2, 200, ""),     # past the verdict; the rest is as p2
    ("training", (0, 5), 1, 0, ""),
    ("keys", (0, 0), 2, 0,
     "k 20 19 1\nk 21 19 0\nk 80 19 1\nk 81 19 0\nk 120 01 1\nk 121 01 0\n"),
]


def slim(f):
    """A trace row without what no replay of these reads: screen positions and
    the columns for the computed opponent."""
    for d in f["disc"]:
        del d["sx"], d["sy"]
    for k in ("latch_id", "latch_prio", "opp_6c60", "points_6d14", "state_sha256"):
        f.pop(k, None)
    return f


def end_traces(a, ram, meta, out):
    """Whole runs to the exit of the match loop, with the bonus flags patched
    out and the random byte set as in match_score."""
    with tempfile.TemporaryDirectory() as tmp:
        for name, score, mode, rows, script in END_TRACES:
            m = Ram(ram)
            for at in (0x9B2C, 0x9B36):
                m.put(at, b"\x4e\x71" * 3)
            m.pb(0x6C5D, SCORE_RNG)
            m.pw(0x6D12, score[0])
            m.pw(0x6D92, score[1])
            m.pb(0x6CA0, mode)
            if not script:
                m.put(0x6C7C, bytes(4))
                m.pb(0x6C81, END_TRACE_SUB)
            path = out("match_timeup_%s.ndjson" % name if not script
                       else "match_keys.ndjson")
            t = run(a, bytes(m.m), meta, 700, tmp, script=script, trace=path)
            # The row in which the loop has stopped the clock ($97ea); with
            # keys, the pause stops it first.
            stop = next(f["frame"] for f in t if not f["clock_run"] and
                        (not script or f["frame"] > 110))
            keep = t[:rows or stop + 4]
            write(path, (slim(f) for f in keep))
            print(path, "rows", len(keep), "exit row", stop,
                  "score", t[stop]["score"], "finished", t[stop]["finished"])


# ---- tiles ---------------------------------------------------------------
def tile_records(a, ram):
    """The wall routines $a24c (near bank) and $9f5e (far bank) on one cell."""
    disc = TRAMP + 0x40
    banks = (("near", 0xA24C, 0x7616, 0x6D9A), ("far", 0x9F5E, 0x7596, 0x6D1C))
    cases = [(hp, dmg, code) for hp in (7, 6, 1) for dmg in (1, 3)
             for code in (0, 1, 3)]
    for bank, routine, base, code_at in banks:
        # movea.l #disc,a5; move.w #x,d0; move.w #y,d1; jsr routine; rts
        code = b"\x2a\x7c" + struct.pack(">I", disc) + bytes.fromhex("303c0014323c0040") \
            + jsr(routine) + RTS
        cell = base + 8          # x 20, y $40: cell 1

        def patch(c):
            def f(m):
                hp, dmg, bonus = c
                m.put(TRAMP, code)
                m.put(disc, bytes(0x42))
                m.pw(disc + 0x16, dmg)
                m.pw(cell, 1)
                m.pw(cell + 2, hp)
                m.pw(code_at, bonus)
                m.pb(0x6CA0, 2)
                m.pw(0x6D12, 0)
                m.pw(0x6D92, 0)
            return f
        windows = [STATE, (TRAMP, TRAMP + 0x90)]
        for (hp, dmg, bonus), (_, out) in zip(cases, call(
                a, ram, TRAMP, windows, [patch(c) for c in cases])):
            m = out[0]
            yield {"kind": "tile", "bank": bank, "hp": hp, "damage": dmg,
                   "bonus_code": bonus, "out": {"type": m.w(cell), "hp": m.w(cell + 2)},
                   "score": [m.w(0x6D12), m.w(0x6D92)]}


# ---- hits and walls ------------------------------------------------------
def hit_records(a, ram):
    """Each side's body hit from the point past the box test ($1116e, $c9a6),
    and the wall code of the disc loop ($a5b4) for a disc that transfers."""
    disc = TRAMP + 0x40
    lea_disc = b"\x2a\x7c" + struct.pack(">I", disc)          # movea.l #disc,a5
    windows = [STATE, (TRAMP, TRAMP + 0x90), (0xA640, 0xA642)]
    sides = (("p1", 0x1116E, 0x6CA0, 0x76, 0x6D1C),
             ("p2", 0xC9A6, 0x6D20, 0x74, 0x6D9A))

    def hit_patch(c, base, off, shield_at, code):
        def f(m):
            energy, owner, shield = c
            m.put(TRAMP, code)
            m.put(disc, bytes(0x42))
            m.pb(disc + 0x11, owner)
            m.pw(disc + 0x0A, 1)
            m.pw(disc + 0x16, 3)
            for x in (0x6D9A, 0x6D1C, 0x6D9E, 0x6D20):
                m.pw(x, 0)
            m.pw(shield_at, shield)
            m.pb(0x6CA0, 2)
            m.pw(base + off, energy)
            for x in (0x6CAC, 0x6CAD, 0x6D2C, 0x6D2D, 0x6CAE, 0x6D2E):
                m.pb(x, 0)
            m.pw(0x6D12, 0x0009)                # a ones digit about to carry
            m.pw(0x6D92, 0x0009)
        return f

    for side, entry, base, off, shield_at in sides:
        code = lea_disc + jsr(entry) + RTS
        cases = [(e, own, sh) for e in (0, 1, 3, 4, 5) for own in (0, 0xFF)
                 for sh in (0, 4)]
        for (energy, owner, shield), (_, out) in zip(cases, call(
                a, ram, TRAMP, windows[:2],
                [hit_patch(c, base, off, shield_at, code) for c in cases])):
            m = out[0]
            yield {"kind": "hit", "side": side, "energy": energy, "owner": owner,
                   "damage": 3, "shield": shield == 4,
                   "out": {"energy": m.s(base + off), "lost": m.b(base + 0x0C) != 0,
                           "score": [m.w(0x6D12), m.w(0x6D92)]}}

    def wall_patch(c, code):
        def f(m):
            mode, z, owner = c
            m.put(TRAMP, code)
            m.put(disc, bytes(0x42))
            m.pb(disc + 0x10, 0xFF)
            m.pb(disc + 0x11, owner)
            m.pw(disc + 0x0A, 1 if z > 0 else -3)
            for x, v in ((0x6D0A, 2), (0x6D0C, 3), (0x6D8A, 2), (0x6D8C, 3)):
                m.pw(x, v)
            m.pb(0x6CA0, mode)
            m.put(0xA640, RTS)
        return f

    # The far wall transfers an owner-0 disc, the near wall an owner-$ff one.
    for wall, z, owner in (("far", 0x50, 0), ("near", -1, 0xFF)):
        code = lea_disc + b"\x34\x3c" + struct.pack(">h", z) + jsr(0xA5B4) + RTS
        cases = [(mode, z, owner) for mode in (0, 1, 2, 3)]
        for (mode, _, _), (_, out) in zip(cases, call(
                a, ram, TRAMP, windows, [wall_patch(c, code) for c in cases])):
            m = out[1]
            st = out[0]
            yield {"kind": "wall", "wall": wall, "mode": mode, "owner": owner,
                   "out": {"owner": m.b(disc + 0x11), "dir_kind": m.s(disc + 0x0A),
                           "discs_out": [st.w(0x6D0A), st.w(0x6D8A)],
                           "disc_cap": [st.w(0x6D0C), st.w(0x6D8C)]}}


def write(path, records):
    with open(path, "w") as f:
        for r in records:
            f.write(json.dumps(r, separators=(",", ":")) + "\n")
    print(path, os.path.getsize(path))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", required=True)
    ap.add_argument("--oracle", default="./oracle/disc-oracle")
    ap.add_argument("--out", default="tests/fixtures")
    a = ap.parse_args()
    ram = open(a.seed, "rb").read()
    meta = json.load(open(a.seed + ".json"))
    out = lambda n: os.path.join(a.out, n)
    write(out("match_setup.ndjson"),
          list(setup_records(a, ram)) + list(entrance_records(a, ram, meta)))
    write(out("match_clock.ndjson"), clock_records(a, ram))
    write(out("match_end.ndjson"), list(end_records(a, ram)) + list(run_records(a, ram, meta)))
    write(out("match_tiles.ndjson"), tile_records(a, ram))
    write(out("match_hits.ndjson"), hit_records(a, ram))
    score_trace(a, ram, meta, out("match_score.ndjson"))
    end_traces(a, ram, meta, out)
    with tempfile.TemporaryDirectory() as tmp:
        t = out("match_entrance.ndjson")
        start_ram, start_meta, extra = from_setup(ram, meta, 15)
        run(a, start_ram, start_meta, 131, tmp, script="j 40 08 00\n",
            permissive=True, trace=t, extra=extra)
        print(t, os.path.getsize(t))


if __name__ == "__main__":
    main()
