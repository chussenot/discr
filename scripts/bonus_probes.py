#!/usr/bin/env python3
"""Ground truth for bonus tiles, the held powers and the barrier (bonus-system 1).

Everything here is the original 68000 code run by disc-oracle; nothing comes
from disc-core.  Three files are written to --out:

bonus_probes.ndjson    one record per probed call (--call): the gate and its
                       roll, the object's lifetime, claims, tile and body
                       damage, the eight throw sites, reach, the barrier test,
                       the frame countdown, match setup, and the events of 24
                       whole runs that release an object
barrier_window.ndjson  an oracle trace, frames 390-590 of an idle match, with a
                       barrier spawned by the game and one disc turned back
barrier_state.ndjson   the barrier's own state at every gate call of that
                       window (the trace columns do not carry it)

A routine entered in the middle is reached through a few bytes of code placed in
free RAM, which load the registers its caller would have set; where the block
studied does not return by itself an RTS is written at its exit.  The code under
test is otherwise untouched.

    python3 scripts/bonus_probes.py --seed seeds/match_challenge.seed \\
        --oracle oracle/disc-oracle --out tests/fixtures
"""
import argparse, hashlib, json, os, re, struct, subprocess, tempfile

from match_probes import RTS, TRAMP, call, jsr, write
from oracle_timing import LEGACY  # reports/main-loop-pacing.md section 7

STATE = (0x6A00, 0x7800)          # globals, players, discs, tiles, debris
TWIN = (TRAMP, TRAMP + 0x200)     # trampoline, and its result word at +$100
MARK = TRAMP + 0x100
DISC = 0x6E3E                     # disc 0; damage at +$16, depth speed at +$a
FAR, NEAR = 0x759E, 0x761E        # tile banks: [type, hit points] every 8 bytes
CODE, USES, FRAMES = (0x6D1C, 0x6D9A), (0x6D20, 0x6D9E), (0x6D1E, 0x6D9C)


def imm(op, v):                   # move.w #v,Dn (op $303c/$323c/$343c/$3e3c)
    return struct.pack(">HH", op, v & 0xFFFF)


def lea_a5(a):                    # movea.l #a,A5
    return struct.pack(">HI", 0x2A7C, a)


def store(op):                    # move.w Dn,MARK.l (op $33c2 = D2, $33c4 = D4)
    return struct.pack(">HI", op, MARK)


def loop(n, routine):             # move.w #n-1,D7; jsr routine; dbra D7; rts
    return imm(0x3E3C, n - 1) + jsr(routine) + b"\x51\xcf\xff\xf8" + RTS


def probe(a, ram, addr, cases, patch, read, stubs=()):
    """One --call per case: patch(m, case) on the way in, read(m, t) out."""
    def f(case):
        def g(m):
            for s in stubs:
                m.put(s, RTS)
            patch(m, case)
        return g
    windows = [STATE, TWIN] + [(s, s + 2) for s in stubs]
    for case, (_, out) in zip(cases, call(a, ram, addr, windows, [f(c) for c in cases])):
        yield dict({"in": case}, out=read(out[0], out[1]))


def tiles(m, typ=1, hp=4):
    for bank in (FAR, NEAR):
        for c in range(8):
            m.pw(bank + 8 * c, typ)
            m.pw(bank + 8 * c + 2, hp)


def held(m, p, code, uses=0, frames=0):
    m.pw(CODE[p], code)
    m.pw(USES[p], uses)
    m.pw(FRAMES[p], frames)


def powers(m):
    return [[m.w(CODE[p]), m.w(USES[p]), m.w(FRAMES[p])] for p in (0, 1)]


# ---- gate, roll, lifetime -------------------------------------------------
def idle(m, c=0, stride=0, mode=2, countdown=1):
    """No object out, the roll one call away."""
    tiles(m)
    m.pb(0x6CA0, mode)
    m.pb(0x6E16, 0)
    m.pb(0x6E17, 0)
    m.pw(0x6E36, 0)
    m.pw(0x6E38, 0)
    m.pw(0x6E3A, 0)
    m.pw(0x6E3C, countdown)
    m.pb(0x6C5D, c)
    m.pb(0x6AB5, stride)
    m.pw(0x6C9E, 0)


def obj(m):
    marked = [[b, c] for b, base in enumerate((FAR, NEAR)) for c in range(8)
              if m.w(base + 8 * c + 2) & 0x80]
    return {"tile": m.b(0x6E16), "barrier": m.b(0x6E17), "pos": m.w(0x6E36),
            "life": m.w(0x6E38), "code": m.w(0x6E3A), "countdown": m.w(0x6E3C),
            "rng": m.b(0x6C5D), "anim": struct.unpack_from(">I", m.m, 0x6E20 - m.base)[0],
            "marked": marked}


def gate_records(a, ram):
    cases = [{"c": c, "stride": s} for s in (0, 0x29, 0xB3) for c in range(256)]
    for r in probe(a, ram, 0x9C52, cases, lambda m, k: idle(m, **k), lambda m, t: obj(m)):
        yield dict(kind="roll", **r)

    def patch(m, k):
        idle(m, c=8, mode=k.get("mode", 2), countdown=k.get("countdown", 1))
        m.pb(0x6E16, k.get("tile", 0))
        m.pb(0x6E17, k.get("barrier", 0))
        m.pw(0x6E38, k.get("life", 0))
        m.pw(0x6C9E, k.get("target", 0))
        anim = k.get("anim", 0x1D51C)
        m.put(0x6E20, struct.pack(">I", anim))
        if k.get("tile"):
            m.pw(0x6E36, 3)
            m.pw(FAR + 26, 0x84)
            m.pw(NEAR + 26, 0x87)
    cases = [{"countdown": n} for n in (20, 2, 1)]
    cases += [{"life": n, "countdown": 1} for n in (250, 1)]        # cooldown
    cases += [{"tile": 255, "life": n, "anim": x} for n in (250, 1, 0)
              for x in (0x1D51C, 0x1D55C, 0x1D6DC)]
    cases += [{"tile": n} for n in (2, 1)]
    cases += [{"barrier": 255, "life": n, "anim": x} for n in (250, 1, 0)
              for x in (0xEE6, 0xF06, 0xFC6)]
    cases += [{"barrier": n} for n in (2, 1)]
    cases += [{"mode": 1, "target": n} for n in (0, 1)]             # training
    for r in probe(a, ram, 0x9C52, cases, patch, lambda m, t: obj(m)):
        yield dict(kind="gate", **r)

    # n gate calls in a row from the call that rolls the object.  The drawing
    # routines, which finish a removal, are not called.
    for what, c, stride in (("tile", 8, 0), ("barrier", 0xD2, 0x30)):
        def patch(m, k):
            idle(m, c=c, stride=stride)
            m.put(TRAMP, loop(k["calls"], 0x9C52))
        for r in probe(a, ram, TRAMP, [{"calls": n} for n in range(1, 301)], patch,
                       lambda m, t: obj(m)):
            yield dict(kind="lifetime", object=what, **r)

    for routine, addr in ((0x1490C, 0x6E16), (0x12438, 0x6E17)):    # removal draws
        def patch(m, k):
            idle(m)
            m.pb(addr, k["state"])
        for r in probe(a, ram, routine, [{"state": 2}, {"state": 1}], patch,
                       lambda m, t: obj(m)):
            yield dict(kind="removal_draw", routine=routine, **r)


# ---- wall strikes ----------------------------------------------------------
# $9f5e is the far wall (player 1's disc, his power words), $a24c the near wall
# (player 2's).  Both take the disc in A5, its x in D0 and its height in D1, and
# leave D4 = -1 unless the wall-impact flash is to be drawn ($a6ba).
WALL = (0x9F5E, 0xA24C)
BANK = (FAR, NEAR)


def strike(m, k, code, uses):
    """Aim the disc at cell 2 (x 90, lower row) of wall k["wall"]."""
    w = k["wall"]
    m.put(TRAMP, lea_a5(DISC) + imm(0x303C, 90) + imm(0x323C, 60)
          + jsr(WALL[w]) + store(0x33C4) + RTS)
    m.pw(DISC + 0x16, 3)
    m.pb(0x6E17, 0)
    for p in (0, 1):
        held(m, p, 0)
    held(m, w, code, uses)
    for x in (0x6D12, 0x6D14, 0x6D92):
        m.pw(x, 0)


def struck(m, t, w):
    cell = lambda base: [m.w(base + 16), m.w(base + 18)]
    return {"cell": cell(BANK[w]), "other_wall": cell(BANK[1 - w]), "powers": powers(m),
            "score": [m.w(0x6D12), m.w(0x6D92)], "d4": t.s(MARK),
            "code": m.w(0x6E3A), "life": m.w(0x6E38), "tile": m.b(0x6E16)}


def claim_records(a, ram):
    def patch(m, k):
        tiles(m)
        strike(m, k, k["held"], 2 if k["held"] else 0)
        m.pb(0x6CA0, k.get("mode", 2))
        for base in BANK:
            m.pw(base + 16, k["type"])
            m.pw(base + 18, 0x80 | k["hp"])
        m.pb(0x6E16, 255)
        m.pw(0x6E36, 2)
        m.pw(0x6E38, 100)
        m.pw(0x6E3A, k["code"])
        m.put(0x6E20, struct.pack(">I", k.get("anim", 0x1D6DC)))
    cases = [{"wall": w, "code": c, "type": t, "hp": h, "held": o}
             for w in (0, 1) for c in (1, 2, 3, 4, 5) for t, h in ((1, 4), (2, 7), (0, 0))
             for o in (0, 3)]
    cases += [{"wall": w, "code": 2, "type": 1, "hp": 4, "held": 0, "anim": 0x1D51C}
              for w in (0, 1)]
    cases += [{"wall": w, "code": 2, "type": 1, "hp": 4, "held": 0, "mode": 1}
              for w in (0, 1)]
    cases += [{"wall": w, "code": 0, "type": 1, "hp": 4, "held": 0}   # already claimed
              for w in (0, 1)]
    for case, r in zip(cases, probe(a, ram, TRAMP, cases, patch, lambda m, t: (m, t))):
        m, t = r["out"]
        yield {"kind": "claim", "in": case, "out": struck(m, t, case["wall"])}


def tile_records(a, ram):
    def patch(m, k):
        tiles(m)
        strike(m, k, k["held"], k["uses"])
        for base in BANK:
            m.pw(base + 16, k["type"])
            m.pw(base + 18, k["hp"])
        m.pb(0x6E16, 0)
        m.pb(0x6CA0, 2)
    cases = [{"wall": w, "held": c, "uses": u, "type": 1, "hp": h}
             for w in (0, 1) for c in range(6) for u in (1, 2) for h in (1, 3, 4, 5, 6, 7)]
    cases += [{"wall": w, "held": c, "uses": 2, "type": 0, "hp": 0}
              for w in (0, 1) for c in (0, 1, 3)]
    for case, r in zip(cases, probe(a, ram, TRAMP, cases, patch, lambda m, t: (m, t))):
        m, t = r["out"]
        yield {"kind": "tile_hit", "in": case, "out": struck(m, t, case["wall"])}


# ---- body strikes ------------------------------------------------------------
# The energy block of the two "a disc is on me" routines: (entry, exit, the
# struck player, his energy word).
BODY = ((0x11174, 0x111CE, 0, 0x6D16), (0xC9AC, 0xCA06, 1, 0x6D94))


def body_records(a, ram):
    cases = [{"struck": p, "attacker": x, "defender": y, "uses": u, "energy": e}
             for p in (0, 1) for x in range(6) for y in range(6) for u in (1, 2)
             for e in (20,)]
    cases += [{"struck": p, "attacker": x, "defender": 0, "uses": 2, "energy": e}
              for p in (0, 1) for x in (0, 1) for e in (2, 3, 5)]
    for p, (entry, exit_, who, energy) in enumerate(BODY):
        def patch(m, k):
            tiles(m)
            m.put(TRAMP, lea_a5(DISC) + jsr(entry) + RTS)
            m.pw(DISC + 0x16, 3)
            m.pb(DISC + 0x11, 1)
            held(m, 1 - who, k["attacker"], k["uses"] if k["attacker"] else 0)
            held(m, who, k["defender"], k["uses"] if k["defender"] else 0)
            m.pw(energy, k["energy"])
            for x in (0x6D12, 0x6D14, 0x6D92):
                m.pw(x, 0)
            m.pb(0x6CAC, 0)
            m.pb(0x6D2C, 0)
        for r in probe(a, ram, TRAMP, [c for c in cases if c["struck"] == p], patch,
                       lambda m, t: {"energy": m.s(energy), "powers": powers(m),
                                     "score": [m.w(0x6D12), m.w(0x6D92)],
                                     "ko": [m.b(0x6CAC), m.b(0x6D2C)]},
                       stubs=(exit_,)):
            yield dict(kind="body_hit", **r)


# ---- throws -------------------------------------------------------------------
# (player, start, end): from "move.w <own speed>,D2" to the "swap D2" after the
# fast-throw test.
SITES = [(1, 0xB432, 0xB442), (1, 0xB4E2, 0xB4F2), (1, 0xC090, 0xC0A0),
         (1, 0xC124, 0xC134), (0, 0xFA50, 0xFA60), (0, 0xFB00, 0xFB10),
         (0, 0x10798, 0x107A8), (0, 0x1082C, 0x1083C)]


def throw_records(a, ram):
    for who, start, end in SITES:
        def patch(m, k):
            m.put(TRAMP, jsr(start) + store(0x33C2) + RTS)
            m.pw((0x6D0E, 0x6D8E)[who], k["speed"])
            held(m, who, k["held"], 1, 100)
            held(m, 1 - who, 2 if k["held"] == 0 else 0)    # the other one's is ignored
        cases = [{"held": c, "speed": s} for c in range(6) for s in (2, 3, 4)]
        for r in probe(a, ram, TRAMP, cases, patch, lambda m, t: {"vz": t.s(MARK)},
                       stubs=(end,)):
            yield dict(kind="throw", player=who, site=start, **r)


# ---- reach ----------------------------------------------------------------------
# (entry past the guards, disc z register, player x, z, reach, state)
REACH = ((0x11316, 0x6CA2, 0x6CA6, 0x6CB2, 0x6CAE),
         (0xCB52, 0x6D22, 0x6D26, 0x6D32, 0x6D2E))


def spans(zs):
    out = []
    for z in zs:
        if out and out[-1][1] == z - 1:
            out[-1][1] = z
        else:
            out.append([z, z])
    return out


def reach_records(a, ram):
    for who, (entry, xa, za, ra, sa) in enumerate(REACH):
        px = struct.unpack_from(">H", ram, xa)[0]
        pz = struct.unpack_from(">h", ram, za)[0]
        for reach in (16, 26, 40):
            for code in range(6):
                def patch(m, k):
                    m.put(TRAMP, lea_a5(DISC) + imm(0x303C, px - 3)
                          + imm(0x343C, k["z"]) + jsr(entry) + RTS)
                    m.pw(ra, reach)
                    held(m, who, code, 1, 100)
                    held(m, 1 - who, 0)
                    m.put(DISC + 0x12, bytes(4))
                    m.pb(sa, 0)
                res = list(probe(a, ram, TRAMP, [{"z": z} for z in range(80)], patch,
                                 lambda m, t: (m.m[DISC + 0x12 - m.base:DISC + 0x16 - m.base]
                                               != bytes(4), m.b(sa))))
                yield {"kind": "reach", "in": {"player": who, "held": code, "reach": reach,
                                               "player_z": pz, "disc_x": px - 3},
                       "out": {"steers": spans([r["in"]["z"] for r in res if r["out"][0]]),
                               "catches": spans([r["in"]["z"] for r in res
                                                 if r["out"][1] == 0x1B])}}


# ---- barrier ----------------------------------------------------------------------
def barrier_records(a, ram):
    def patch(m, k):
        m.put(TRAMP, lea_a5(DISC) + imm(0x303C, k["x"]) + imm(0x323C, k["y"])
              + imm(0x343C, k["z"] + k["vz"]) + jsr(0x9B3E) + store(0x33C2) + RTS)
        m.pw(DISC + 4, k["z"])
        m.pw(DISC + 0xA, k["vz"])
        m.pb(0x6E17, k["barrier"])
        m.pw(0x6E36, 48)
        m.pw(0x6E38, k["life"])
    # state ff with life left, ff retracting (life 0), drawn out, absent
    cases = [{"barrier": b, "life": n, "x": x, "y": y, "z": z, "vz": v}
             for b, n in ((255, 100), (255, 0))
             for x in (39, 40, 64, 65) for y in (69, 70, 83)
             for z in (37, 38, 39, 40, 41, 42, 43) for v in (-3, -2, -1, 1, 2, 3)]
    cases += [{"barrier": b, "life": 0, "x": 48, "y": 80, "z": z, "vz": v}
              for b in (2, 0) for z, v in ((39, 1), (41, -1))]
    for r in probe(a, ram, TRAMP, cases, patch,
                   lambda m, t: {"z": t.s(MARK), "vz": m.s(DISC + 0xA), "life": m.w(0x6E38)}):
        yield dict(kind="barrier_test", **r)


# ---- countdown and setup --------------------------------------------------------
def frame_records(a, ram):
    def patch(m, k):
        m.pb(0x6C80, k["run"])
        m.pb(0x6C81, k["sub"])
        m.put(0x6C7C, bytes(k["clock"]))
        m.pb(0x6C82, 0)
        for p in (0, 1):
            held(m, p, k["code"], 1, k["frames"])
    cases = [{"run": r, "sub": s, "clock": c, "code": code, "frames": n}
             for r in (255, 0) for s, c in ((5, [0, 5, 0, 0]), (0, [0, 5, 0, 0]),
                                            (0, [0, 0, 0, 0]))
             for code in (2, 4) for n in (0, 1, 2, 500)]
    for r in probe(a, ram, 0x81DC, cases, patch, lambda m, t: {"powers": powers(m)},
                   stubs=(0x8250,)):
        yield dict(kind="vbl", **r)

    def patch(m, k):
        m.pb(0x6CA0, k["mode"])
        for p in (0, 1):
            held(m, p, 3, 2, 99)
        for x in (0x6E16, 0x6E17):
            m.pb(x, 255)
        for x in (0x6E38, 0x6E3A, 0x6E3C):
            m.pw(x, 9)
    for r in probe(a, ram, 0x9A52, [{"mode": n} for n in (0, 1, 2)], patch,
                   lambda m, t: {"powers": powers(m), "tile": m.b(0x6E16),
                                 "barrier": m.b(0x6E17), "life": m.w(0x6E38),
                                 "code": m.w(0x6E3A), "countdown": m.w(0x6E3C)}):
        yield dict(kind="setup", **r)


# ---- what releases an object ----------------------------------------------------
# Whole runs of the match, each from the seed with another PRNG byte and both
# fighters' energy raised so that it lasts.  $6e16/$6e17 are watched; a probe
# marks each claim and match setup.
EVENTS = {0x9AEE: "tile_rolled", 0x9ABA: "barrier_rolled", 0x9CDC: "tile_withdrawn",
          0x9C78: "barrier_withdrawn", 0x14912: "tile_draw", 0x1243E: "barrier_draw",
          0x9A58: "setup", 0xA298: "claimed_by_p2", 0x9FA6: "claimed_by_p1"}


def release_records(a, ram):
    meta = json.load(open(a.seed + ".json"))
    for k in range(24):
        m = bytearray(ram)
        struct.pack_into(">H", m, 0x6D16, 200)
        struct.pack_into(">H", m, 0x6D96, 200)
        m[0x6C5D] = (k * 11 + 1) & 0xFF
        with tempfile.TemporaryDirectory() as tmp:
            seed, probes = os.path.join(tmp, "p.seed"), os.path.join(tmp, "p")
            open(seed, "wb").write(m)
            json.dump(dict(meta, sha256=hashlib.sha256(m).hexdigest()), open(seed + ".json", "w"))
            cmd = [a.oracle, *LEGACY, "--seed", seed, "--frames", "6000", "--permissive",
                   "--trace", os.devnull, "--watch", "0x6e16", "0x6e18",
                   "--probe-out", probes]
            for pc in (0xA298, 0x9FA6):
                cmd += ["--probe", hex(pc), "0x6e16", "0x6e18"]
            p = subprocess.run(cmd, stderr=subprocess.PIPE, text=True, check=True)
            events = [(int(f), int(pc, 16)) for f, pc in
                      re.findall(r"watch frame\s+(\d+)\s+pc \$(\w+)", p.stderr)]
            events += [(r["frame"], r["pc"]) for r in map(json.loads, open(probes))]
        yield {"kind": "releases", "in": {"rng": m[0x6C5D], "frames": 6000},
               "out": [[f, EVENTS[pc]] for f, pc in sorted(events)]}


# ---- the barrier window ------------------------------------------------------------
FIRST, LAST = 390, 590


def window(a, trace_path, state_path):
    with tempfile.TemporaryDirectory() as tmp:
        t, p = os.path.join(tmp, "t"), os.path.join(tmp, "p")
        cmd = [a.oracle, *LEGACY, "--seed", a.seed, "--frames", str(LAST + 1), "--trace", t,
               "--permissive", "--probe-out", p]
        for pc in (0x9C52, 0x9BBA, 0x9C2C):
            cmd += ["--probe", hex(pc), "0x6e16", "0x6e3c"]
        subprocess.run(cmd, check=True, stderr=subprocess.DEVNULL)
        with open(trace_path, "w") as f:
            f.writelines(x for x in open(t) if FIRST <= json.loads(x)["frame"] <= LAST)
        recs = []
        for line in open(p):
            r = json.loads(line)
            if not FIRST <= r["frame"] <= LAST:
                continue
            m = bytes.fromhex(r["mem"])
            w = lambda a_: struct.unpack_from(">H", m, a_ - 0x6E16)[0]
            recs.append({"frame": r["frame"],
                         "at": "gate" if r["pc"] == 0x9C52 else "turned_back",
                         "barrier": m[1], "x": w(0x6E36), "life": w(0x6E38)})
    write(state_path, recs)
    print(trace_path, os.path.getsize(trace_path))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", required=True)
    ap.add_argument("--oracle", default="./oracle/disc-oracle")
    ap.add_argument("--out", default="tests/fixtures")
    a = ap.parse_args()
    ram = open(a.seed, "rb").read()
    out = lambda n: os.path.join(a.out, n)
    recs = []
    for f in (gate_records, claim_records, tile_records, body_records, throw_records,
              reach_records, barrier_records, frame_records, release_records):
        recs += f(a, ram)
        print(f.__name__, len(recs), flush=True)
    write(out("bonus_probes.ndjson"), recs)
    window(a, out("barrier_window.ndjson"), out("barrier_state.ndjson"))


if __name__ == "__main__":
    main()
