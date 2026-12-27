#!/usr/bin/env python3
"""Mint per-call ground truth for player 2's AI ($d2cc) from the oracle.

A per-VBL sample cannot check $d2cc: it runs once per main-loop pass, so the
state it READ is never the state a sample shows.  This probes the routine
itself, at its entry and at $10eca (the instruction its only caller returns
to), so every record is one complete call: everything it read, and everything
it left behind -- output byte, latch, plan, cursor and RNG.

$6da2 selects one of the 18 rule tables in the list at $e3f2 ($ce7e does that
from $6c60).  Patching the seed's $6c60/$6da2 runs the original code on every
table, not only the one the seed's own opponent uses.  Other patches (tile hp,
player position, bonus code) reach rows a clean board never triggers; the code
under test is untouched in every case.

    python3 scripts/ai_calls.py --seed seeds/match_challenge.seed \\
        --out tests/fixtures/ai_calls.ndjson --per-key 6

`--spins N` with `--runs 0 --timing st` records only calls in play whose $da0e
loop a VBL had to end, under the oracle's ST timing, with the number of draws
the call made before that VBL (`vbl_after`):

    python3 scripts/ai_calls.py --seed seeds/match_challenge.seed \\
        --runs 0 --spins 2 --timing st --out tests/fixtures/ai_spins_st.ndjson
"""
import argparse, collections, hashlib, itertools, json, os, random, struct, subprocess, sys, tempfile
from concurrent.futures import ProcessPoolExecutor
import oracle_timing  # reports/main-loop-pacing.md section 7
from oracle_timing import LEGACY

ENTRY, RET = 0xD2CC, 0x10ECA
BLIND = 0xDA12          # each draw of $da0e's loop
DRAWS = 0xD07E, 0xD2FE, BLIND, 0xDF90      # every `add.b $6ab5` of the AI
LO, HI = 0x6A00, 0x76C0
TABLES = 0xE3F2
REACH = 0x1556          # 8 masks; $a07a-$a088 clears a cell's bit in all of
REACH_BASE = bytes.fromhex("377fefce73f7feec")          # them when it breaks
N_TABLES = 18


def w(m, a, lo=0):
    return struct.unpack(">H", m[a - lo:a - lo + 2])[0]


def s(m, a, lo=0):
    return struct.unpack(">h", m[a - lo:a - lo + 2])[0]


def l(m, a, lo=0):
    return struct.unpack(">I", m[a - lo:a - lo + 4])[0]


def ai_state(m):
    """What $d2cc owns.  The plan is the raw 80-byte buffer at $6dac."""
    return {"id": l(m, 0x6DA6, LO), "prio": w(m, 0x6DAA, LO),
            "cur": l(m, 0x6DFC, LO) - 0x6DAC, "disc": l(m, 0x6E00, LO),
            "rng": m[0x6C5D - LO], "plan": m[0x6DAC - LO:0x6DFC - LO].hex()}


def standing(m, lo=0):
    """Bit n set: player 2's floor cell n has hp left (bit 7 is the bonus)."""
    return sum(1 << c for c in range(8) if w(m, 0x759E + 8 * c + 2, lo) & 0x7F)


def record(a, b, ptrs, near=(False, False)):
    discs = []
    for i in range(8):
        d = 0x6E3E + i * 0x42
        discs.append([s(a, d + o, LO) for o in (0, 2, 4, 6, 8, 10)]
                     + [a[d + 0x10 - LO], a[d + 0x11 - LO]])
    while discs and discs[-1][6] == 0:
        discs.pop()
    return {
        "table": ptrs.index(l(a, 0x6DA2, LO)) + 1,
        "stride": a[0x6AB5 - LO],
        "p1": [s(a, 0x6CA2, LO), s(a, 0x6CA6, LO), w(a, 0x6CB0, LO)],
        "p2": [s(a, 0x6D22, LO), s(a, 0x6D26, LO), w(a, 0x6D30, LO), a[0x6D2E - LO]],
        "ref": s(a, 0x6D24, LO),
        "box": [s(a, 0x6D3C + 2 * i, LO) for i in range(4)],
        "throw": s(a, 0x6D8E, LO), "out": s(a, 0x6D8A, LO), "cap": s(a, 0x6D8C, LO),
        "bonus": s(a, 0x6D9A, LO), "bonus_up": a[0x6E16 - LO], "bonus_cell": w(a, 0x6E36, LO),
        "hp": [s(a, 0x7596 + 8 * i + 2, LO) for i in range(32)],
        "discs": discs,
        "near": near,
        "in": ai_state(a), "ai": b[0x6DA1 - LO], "after": ai_state(b),
    }


def run(oracle, ram, meta, script, frames, tmp):
    seed = os.path.join(tmp, "p.seed")
    open(seed, "wb").write(ram)
    m = dict(meta, sha256=hashlib.sha256(ram).hexdigest())
    json.dump(m, open(seed + ".json", "w"))
    sc, out = os.path.join(tmp, "s"), os.path.join(tmp, "o")
    open(sc, "w").write(script)
    p = subprocess.run(
        [oracle, *LEGACY, "--seed", seed, "--script", sc, "--frames", str(frames),
         "--trace", "/dev/null", "--permissive", "--probe-out", out,
         "--probe", hex(ENTRY), hex(REACH), hex(REACH + 8),
         "--probe", hex(ENTRY), hex(LO), hex(HI),
         "--probe", hex(RET), hex(LO), hex(HI)],
        stderr=subprocess.PIPE, text=True)
    pend = reach = None
    for line in open(out):
        try:
            r = json.loads(line)
        except json.JSONDecodeError:
            break                       # the run stopped mid-write
        mem = bytes.fromhex(r["mem"])
        if r["lo"] == REACH:
            reach = mem
        elif r["pc"] == ENTRY:
            pend = mem
            # disc-core derives the masks from tile hp instead of storing them.
            # That is only right while this holds, so check it on every call.
            up = standing(mem, LO)
            if reach != bytes(b & up for b in REACH_BASE):
                sys.exit("reach masks are not base & standing: %s, standing %02x"
                         % (reach.hex(), up))
        elif pend is not None:
            yield pend, mem
            pend = None
    if p.returncode:
        yield None, p.stderr.strip().splitlines()[-1:]


def spins(j):
    """Calls in play whose $da0e loop only a VBL could end.  The frame counter
    and the generator are set so that the first frames of the run draw with a
    stride of 0 mod 16 from a nibble in C..F."""
    oracle, ptrs, meta, frames, _table, ram, script, timing = j
    recs, st = [], collections.Counter()
    with tempfile.TemporaryDirectory() as tmp:
        seed = os.path.join(tmp, "p.seed")
        sc, out = os.path.join(tmp, "s"), os.path.join(tmp, "o")
        open(seed, "wb").write(ram)
        json.dump(dict(meta, sha256=hashlib.sha256(ram).hexdigest()), open(seed + ".json", "w"))
        open(sc, "w").write(script)
        probes = []
        for pc in DRAWS:
            probes += ["--probe", hex(pc), "0x6ab4", "0x6ab6"]
        subprocess.run(
            [oracle, *oracle_timing.flags(timing), "--seed", seed, "--script", sc,
             "--frames", str(frames), "--trace", "/dev/null", "--permissive",
             "--probe-out", out, "--probe", hex(ENTRY), hex(LO), hex(HI), *probes,
             "--probe", hex(RET), hex(LO), hex(HI)],
            stderr=subprocess.DEVNULL)
        pend, words, blind = None, [], 0
        for line in open(out):
            try:
                r = json.loads(line)
            except json.JSONDecodeError:
                break
            if r["pc"] in DRAWS:
                words.append(r["mem"] if isinstance(r["mem"], str) else bytes(r["mem"]).hex())
                blind += r["pc"] == BLIND
            elif r["pc"] == ENTRY:
                pend, words, blind = bytes.fromhex(r["mem"]), [], 0
            elif pend is not None:
                mem = bytes.fromhex(r["mem"])
                if blind > 100 and w(pend, 0x6AB4, LO) != w(mem, 0x6AB4, LO):
                    rec = record(pend, mem, ptrs)
                    rec["spin"] = blind
                    before = "%04x" % w(pend, 0x6AB4, LO)
                    rec["vbl_after"] = sum(x == before for x in words)
                    recs.append(rec)
                    st["spun in $da0e until a VBL"] += 1
                pend = None
    return recs, st


def scenario(rng, base, table):
    ram = bytearray(base)
    ptr = l(ram, TABLES + 4 * (table - 1))
    ram[0x6C60:0x6C62] = struct.pack(">H", table)
    ram[0x6DA2:0x6DA6] = struct.pack(">I", ptr)
    ram[0x6DA6:0x6DAC] = bytes(6)       # $ce7e: no latch, cursor at the start
    ram[0x6DFC:0x6E00] = struct.pack(">I", 0x6DAC)
    ram[0x6C5D] = rng.randrange(256)
    if rng.random() < 0.6:              # worn and broken floors, both banks
        for bank in (0x759E, 0x761E):
            for c in range(8):
                if rng.random() < 0.35:
                    hp = rng.choice([0, 0, 1, 2, 3, 5, 7])
                    ram[bank + 8 * c + 2:bank + 8 * c + 4] = struct.pack(">H", hp)
        up = standing(ram)              # a broken cell has lost its mask bits
        ram[REACH:REACH + 8] = bytes(b & up for b in REACH_BASE)
    if rng.random() < 0.4:
        ram[0x6D9A:0x6D9C] = struct.pack(">H", rng.randrange(0, 7))
    # Player 2's throw speed ($6d8e) picks between the two drift rates, and
    # player 1's ($6d0e) decides how often a disc is still in reach.
    ram[0x6D8E:0x6D90] = struct.pack(">h", rng.choice([-1, -2, -3, -4]))
    ram[0x6D0E:0x6D10] = struct.pack(">h", rng.choice([1, 2, 3, 4]))
    t, ev = 1, []
    while t < 900:
        ev.append("j %d %02x 00" % (t, rng.choice([0, 1, 2, 4, 8, 5, 9, 6, 10, 0x80, 0x84, 0x88, 0x81])))
        t += rng.randrange(2, 40)
    return bytes(ram), "\n".join(ev) + "\n"


def put(m, a, v):
    m[a:a + 2] = struct.pack(">H", v & 0xFFFF)


def fuzz_state(rng, ram, table, prev):
    """A synthetic but in-range state, biased towards a disc about to arrive."""
    m = bytearray(ram)
    # Renderer memory the AI can read by accident (PAST_THE_TABLES in ai.rs):
    # the near wall's flash slots, idle or in use.
    put(m, 0x7718, rng.choice([0, 7]))
    put(m, 0x7738, rng.choice([0, 1]))
    put(m, 0x6C60, table)
    m[0x6DA2:0x6DA6] = m[TABLES + 4 * (table - 1):TABLES + 4 * table]
    m[0x6C5D], m[0x6AB5] = rng.randrange(256), rng.randrange(256)
    for bank in (0x759E, 0x761E):
        holes = rng.choice([0, 0.15, 0.5])
        for c in range(8):
            hp = 0 if rng.random() < holes else rng.randrange(1, 8)
            put(m, bank + 8 * c + 2, hp | (0x80 if rng.random() < 0.05 else 0))
    up = standing(m)
    m[REACH:REACH + 8] = bytes(b & up for b in REACH_BASE)
    x1, y1 = rng.randrange(8, 153), rng.randrange(2, 27)
    put(m, 0x6CA2, x1), put(m, 0x6CA6, y1)
    put(m, 0x6CB0, 9 + x1 // 40 + (4 if y1 > 14 else 0))
    x2, y2 = rng.randrange(8, 153), rng.randrange(50, 70)
    put(m, 0x6D22, x2), put(m, 0x6D26, y2)
    put(m, 0x6D30, 9 + x2 // 40 + (4 if y2 <= 58 else 0))
    m[0x6D2E] = rng.randrange(0, 32)
    for i, v in enumerate((rng.randrange(-10, 1), rng.randrange(4, 24),
                           rng.randrange(-30, 0), rng.randrange(8, 40))):
        put(m, 0x6D3C + 2 * i, v)
    put(m, 0x6D8E, -rng.randrange(1, 5))
    put(m, 0x6D8C, 4), put(m, 0x6D8A, rng.randrange(0, 5))
    put(m, 0x6D9A, rng.randrange(0, 7))
    m[0x6E16] = rng.choice([0, 255])
    put(m, 0x6E36, rng.randrange(8))
    for i in range(8):
        d = 0x6E3E + i * 0x42
        m[d + 0x10] = rng.choice([0, 0, 255, 255, 2])
        m[d + 0x11] = rng.choice([0, 255])
        near = rng.random() < 0.6
        put(m, d, x2 + rng.randrange(-12, 13) if near else rng.randrange(0, 156))
        put(m, d + 2, rng.randrange(66, 100))
        put(m, d + 4, y2 - rng.randrange(-8, 45) if near else rng.randrange(0, 80))
        put(m, d + 6, rng.randrange(-4, 5)), put(m, d + 8, rng.choice([0, 0, 1, -1]))
        put(m, d + 10, rng.choice([1, 2, 3, 4, 5, -1, -3]))
    # A disc coming straight down x = 9, whose column - 12 reads those two.
    if rng.random() < 0.15:
        d = 0x6E3E
        m[d + 0x10], m[d + 0x11] = 255, 255
        put(m, d, 9), put(m, d + 2, rng.randrange(66, 90))
        put(m, d + 4, y2 - rng.randrange(1, 45))
        put(m, d + 6, 0), put(m, d + 10, rng.choice([1, 2, 3, 4]))
    # Half the calls start with nothing latched; the rest inherit whatever
    # maneuver the previous call for this table left running.
    m[0x6DA6:0x6DAC] = bytes(6)
    m[0x6DFC:0x6E04] = struct.pack(">II", 0x6DAC, 0)
    if prev and rng.random() < 0.5:
        m[0x6DA6:0x6E04] = prev[0x6DA6 - LO:0x6E04 - LO]
    return m


def fuzz_job(j):
    """One table: rounds of calls, each seeded by the plans of the last."""
    oracle, ptrs, base, seed, n, table, rng_seed = j
    rng, recs, st, prev = random.Random(rng_seed), [], collections.Counter(), []
    with tempfile.TemporaryDirectory() as tmp:
        i, o = os.path.join(tmp, "i"), os.path.join(tmp, "o")
        for _ in range(4):
            states = []                 # the windows only: a full image is 1 MB
            with open(i, "wb") as f:
                for _ in range(n // 4):
                    m = fuzz_state(rng, base, table, rng.choice(prev) if prev else None)
                    states.append(bytes(m[LO:HI]))
                    near = (w(m, 0x7718) != 0, w(m, 0x7738) != 0)
                    states[-1] = (states[-1], near)
                    f.write(m[REACH:REACH + 8] + m[LO:HI] + m[0x7718:0x771A]
                            + m[0x7738:0x773A])
            subprocess.run([oracle, *LEGACY, "--seed", seed, "--call", hex(ENTRY), i, o,
                            "--call-window", hex(REACH), hex(REACH + 8),
                            "--call-window", hex(LO), hex(HI),
                            "--call-window", "0x7718", "0x771a",
                            "--call-window", "0x7738", "0x773a"],
                           check=True, stderr=subprocess.DEVNULL)
            raw, size, prev = open(o, "rb").read(), 8 + HI - LO + 4 + 1, []
            for k, (m, near) in enumerate(states):
                y = raw[k * size + 8:(k + 1) * size]
                if y[-1]:
                    st["did not return (PRNG stride with no exit)"] += 1
                    continue
                r = record(m, y, ptrs, near)
                recs.append(r)
                st["fuzzed calls"] += 1
                if r["after"]["id"]:
                    prev.append(y)
    return recs, st


# $76d8, the low word of the list pointer of tile flash slot 3 ($769e + $10*3):
# 0 before the slot is used, else an address of one of the two lists ($5088).
SLOT3, SLOT3_USED = 0x76D8, 0x5E34


def flash_job(j):
    """Calls with a disc at x = 9 and a near flash up, so that player 2 heads
    for cell 47's centre, whose floor test reads $76d8: each state twice, the
    slot never used and used; kept where the two calls differ."""
    oracle, ptrs, base, seed, n, table, rng_seed = j
    rng, states, recs = random.Random(rng_seed), [], []
    top = SLOT3 + 2
    with tempfile.TemporaryDirectory() as tmp:
        i, o = os.path.join(tmp, "i"), os.path.join(tmp, "o")
        with open(i, "wb") as f:
            for _ in range(n):
                m = fuzz_state(rng, base, table, None)
                put(m, 0x7718, 7)
                put(m, 0x7738, rng.choice([0, 1]))
                d, y2 = 0x6E3E, w(m, 0x6D26)
                m[d + 0x10], m[d + 0x11] = 255, 255
                put(m, d, 9), put(m, d + 2, rng.randrange(66, 90))
                put(m, d + 4, y2 - rng.randrange(1, 45))
                put(m, d + 6, 0), put(m, d + 10, rng.choice([1, 2, 3, 4]))
                for used in (0, SLOT3_USED):
                    put(m, SLOT3, used)
                    states.append((bytes(m[LO:top]), used != 0,
                                   w(m, 0x7738) != 0))
                    f.write(m[REACH:REACH + 8] + m[LO:top] + m[0x7718:0x771A]
                            + m[0x7738:0x773A])
        cmd = [oracle, *LEGACY, "--seed", seed, "--call", hex(ENTRY), i, o]
        for lo, hi in ((REACH, REACH + 8), (LO, top), (0x7718, 0x771A),
                       (0x7738, 0x773A)):
            cmd += ["--call-window", hex(lo), hex(hi)]
        subprocess.run(cmd, check=True, stderr=subprocess.DEVNULL)
        raw, size = open(o, "rb").read(), 8 + top - LO + 4 + 1
        outs = [raw[k * size + 8:(k + 1) * size] for k in range(len(states))]
        for k in range(0, len(states), 2):
            pair = []
            for (m, used, third), y in zip(states[k:k + 2], outs[k:k + 2]):
                if not y[-1]:
                    pair.append(dict(record(m, y, ptrs, (True, third)),
                                     flash3=used))
            if len(pair) == 2 and any(pair[0][key] != pair[1][key]
                                      for key in ("ai", "after")):
                recs += pair
    return recs


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", required=True)
    ap.add_argument("--oracle", default="./oracle/disc-oracle")
    ap.add_argument("--out", required=True)
    ap.add_argument("--runs", type=int, default=4, help="scenarios per table")
    ap.add_argument("--frames", type=int, default=900)
    ap.add_argument("--rng", type=int, default=1)
    ap.add_argument("--fuzz", type=int, default=0, metavar="N",
                    help="also make N direct calls per table on synthetic states")
    ap.add_argument("-j", "--jobs", type=int, default=os.cpu_count())
    ap.add_argument("--spins", type=int, default=0, metavar="N",
                    help="also make N runs per table set up to spin in $da0e")
    ap.add_argument("--per-key", type=int, default=0,
                    help="keep N records per distinct behaviour (0 = keep all)")
    ap.add_argument("--slot3", type=int, default=0, metavar="N",
                    help="only write the calls that read tile flash slot 3: N "
                    "states per table, each with the slot unused and used")
    oracle_timing.add_argument(ap)
    a = ap.parse_args()
    base = open(a.seed, "rb").read()
    meta = json.load(open(a.seed + ".json"))
    ptrs = [l(base, TABLES + 4 * i) for i in range(N_TABLES)]
    if a.slot3:
        ptrs = [l(base, TABLES + 4 * i) for i in range(N_TABLES)]
        jobs = [(a.oracle, ptrs, base, a.seed, a.slot3, t, a.rng * 1000 + t)
                for t in range(1, N_TABLES + 1)]
        with ProcessPoolExecutor(a.jobs) as pool, open(a.out, "w") as f:
            pairs = 0
            for recs in pool.map(flash_job, jobs):
                for r in recs[:2 * 3]:          # three pairs a table will do
                    f.write(json.dumps(r, separators=(",", ":")) + "\n")
                pairs += len(recs[:2 * 3]) // 2
        print("%8d  pairs that differ" % pairs)
        return
    rng, kept, stats = random.Random(a.rng), collections.Counter(), collections.Counter()
    # Scenarios are drawn here, in order, so the output does not depend on -j.
    jobs = [(a.oracle, ptrs, meta, a.frames, t) + scenario(rng, base, t)
            for t in range(1, N_TABLES + 1) for _ in range(a.runs)]
    spin_jobs = []
    for t in range(1, N_TABLES + 1):
        for _ in range(a.spins):
            ram, script = scenario(rng, base, t)
            ram = bytearray(ram)
            put(ram, 0x6AB4, rng.randrange(65536) & 0xFFF0)
            ram[0x6C5D] = rng.randrange(256) | 0x0C
            spin_jobs.append((a.oracle, ptrs, meta, a.frames, t, bytes(ram), script, a.timing))
    with ProcessPoolExecutor(a.jobs) as pool, open(a.out, "w") as f:
        fuzz = [(a.oracle, ptrs, base, a.seed, a.fuzz, t, a.rng * 1000 + t)
                for t in range(1, N_TABLES + 1)] if a.fuzz else []
        for recs, st in itertools.chain(pool.map(job, jobs), pool.map(fuzz_job, fuzz),
                                        pool.map(spins, spin_jobs)):
            stats.update(st)
            for r in recs:
                fired = r["after"]["plan"] != r["in"]["plan"]
                key = (r["table"], r["in"]["id"], r["after"]["id"], r["after"]["prio"], r["ai"],
                       r["after"]["plan"][:8] if fired else "", r["after"]["cur"],
                       "spin" in r)
                if a.per_key and kept[key] >= a.per_key:
                    continue
                kept[key] += 1
                stats["kept"] += 1
                f.write(json.dumps(r, separators=(",", ":")) + "\n")
    for k, v in sorted(stats.items()):
        print("%8d  %s" % (v, k))


def job(j):
    oracle, ptrs, meta, frames, _table, ram, script = j
    recs, st = [], collections.Counter()
    with tempfile.TemporaryDirectory() as tmp:
        for x, y in run(oracle, ram, meta, script, frames, tmp):
            if x is None:
                st["run stopped early: %s" % y] += 1
            elif w(x, 0x6AB4, LO) != w(y, 0x6AB4, LO):
                st["skipped: a VBL landed inside the call"] += 1
            else:
                recs.append(record(x, y, ptrs))
                st["calls"] += 1
    return recs, st


if __name__ == "__main__":
    main()
