#!/usr/bin/env python3
"""Run one seed and one input script on both emulators and compare the game
state at every update pass ($a4ea).

The oracle runs first.  Hatari then loads a cached CHALLENGE savestate and, at
its first VBL handler entry ($8198), is given the seed itself: the whole 1 MB
of RAM and the registers, so that both machines start from the same bytes.
Input is tied to the pass, not to the clock: at pass k the joystick bytes
$6c58/$6c59 are written with what the oracle's pass k read (`pass_joy`,
`pass_joy2`), so a difference in main-loop pacing cannot move a press.  Nothing
here tests the joystick path itself.

At every pass both sides give the bytes $6a00-$77ff.  `decode` turns them into
the state compared; `$6ab4` (the frame counter) is reported on its own, since
the two emulators' main loops are known to part on some frames
(reports/main-loop-pacing.md).

Used by p1_hatari.py, drops_hatari.py and powers_hatari.py.  Run those under
`xvfb-run -a`, with SDL_AUDIODRIVER=dummy.
"""
import argparse, json, os, shutil, subprocess, time

import collect
from oracle_timing import LEGACY, ST

PASS = 0xA4EA
LO, HI = 0x6A00, 0x7800
MARK_IN, MARK_PASS = 424242, 515151
# What each mode writes at every pass besides the stick: nothing; the frame
# counter, which is the stride of the game's generator; and also the gate's
# countdown, which a barrier removed one pass later would leave off by one
# ($6e3c).
MODES = {"natural": (), "clocked": (0x6AB4,), "synced": (0x6AB4, 0x6E3C)}
ORACLE_ARGS = []


def s16(mem, a):
    v = u16(mem, a)
    return v - 0x10000 if v & 0x8000 else v


def u16(mem, a):
    return mem[a - LO] << 8 | mem[a - LO + 1]


def decode(mem):
    """The game state of one dump: the columns disc-oracle traces."""
    players = []
    for i in range(2):
        b = 0x6CA0 + 0x80 * i
        players.append({
            "x": u16(mem, b + 2), "y": u16(mem, b + 6), "facing": mem[b + 9 - LO],
            "state": mem[b + 0x0E - LO], "cell": u16(mem, b + 0x10),
            "anim": u16(mem, b + 0x3A) << 16 | u16(mem, b + 0x3C),
            "throw_dk": s16(mem, b + 0x6E), "throw_mag": s16(mem, b + 0x70),
            "box": [s16(mem, b + o) for o in (0x1C, 0x1E, 0x20, 0x22)],
            "energy": s16(mem, b + (0x76 if i == 0 else 0x74)),
            "reach": s16(mem, b + 0x12), "discs_out": s16(mem, b + 0x6A),
            "disc_cap": s16(mem, b + 0x6C), "x_delta": s16(mem, b + 0x1A),
            "flags": [mem[b + o - LO] for o in (0x0B, 0x0C, 0x0D)],
        })
    discs = []
    for i in range(8):
        b = 0x6E3E + 0x42 * i
        discs.append({
            "wx": s16(mem, b), "wy": s16(mem, b + 2), "wz": s16(mem, b + 4),
            "vx": s16(mem, b + 6), "vy": s16(mem, b + 8), "dk": s16(mem, b + 0x0A),
            "act": mem[b + 0x10 - LO], "own": mem[b + 0x11 - LO],
            "hook": u16(mem, b + 0x12) << 16 | u16(mem, b + 0x14),
            "dmg": s16(mem, b + 0x16),
        })
    return {
        "player": players,
        "disc": discs,
        "banks": [[u16(mem, 0x7596 + 8 * i), u16(mem, 0x7598 + 8 * i)] for i in range(33)],
        # $6d1c/e/20 player 1's held power, $6d9a/c/e player 2's.
        "power": [[u16(mem, 0x6D1C), u16(mem, 0x6D20), u16(mem, 0x6D1E)],
                  [u16(mem, 0x6D9A), u16(mem, 0x6D9E), u16(mem, 0x6D9C)]],
        "object": [mem[0x6E16 - LO], mem[0x6E17 - LO], u16(mem, 0x6E36),
                   u16(mem, 0x6E38), u16(mem, 0x6E3A), u16(mem, 0x6E3C)],
        "score": [u16(mem, 0x6D12), u16(mem, 0x6D92)],
        "finished": mem[0x6C83 - LO],
        "rng": mem[0x6C5D - LO],
    }


def leaves(v, path=""):
    if isinstance(v, dict):
        for k, x in v.items():
            yield from leaves(x, path + "." + k if path else k)
    elif isinstance(v, list):
        for i, x in enumerate(v):
            yield from leaves(x, "%s[%d]" % (path, i))
    else:
        yield path, v


def oracle(exe, seed, script, frames, work, timing=ST):
    """(trace rows, [(frame, bytes) per pass])."""
    spath, trace, probe = (os.path.join(work, n) for n in ("o.script", "o.trace", "o.probe"))
    with open(spath, "w") as f:
        f.write(script)
    done = subprocess.run(
        [exe, *timing, "--seed", seed, "--script", spath, "--frames", str(frames), "--trace", trace,
         "--probe", hex(PASS), hex(LO), hex(HI), "--probe-out", probe] + ORACLE_ARGS,
        capture_output=True, text=True)
    # A fall ends the match, and the oracle stops at the floppy access.
    if done.returncode and "ff8606" not in done.stderr:
        raise SystemExit(done.stderr[-2000:])
    rows = [json.loads(l) for l in open(trace)]
    passes = [(r["frame"], bytes.fromhex(r["mem"])) for r in map(json.loads, open(probe))]
    return rows, passes


def pass_words(passes, addrs):
    return [(a, [u16(mem, a) for _, mem in passes]) for a in addrs]


def pass_inputs(rows):
    j1 = [j for r in rows for j in r["pass_joy"]]
    j2 = [j for r in rows for j in r["pass_joy2"]]
    return list(zip(j1, j2))


class Replayer:
    """One Hatari process, reloaded from the savestate for each run."""

    def __init__(self, work, state, disk=collect.DEF_DISK, tos=collect.DEF_TOS):
        self.work = os.path.abspath(work)
        os.makedirs(self.work, exist_ok=True)
        self.state = os.path.join(self.work, "match.sav")
        shutil.copyfile(state, self.state)
        copy = os.path.join(self.work, "disc.st")
        shutil.copyfile(disk, copy)
        self.log = os.path.join(self.work, "hatari.log")
        self.h = collect.Hatari(disk=copy, tos=os.path.abspath(tos), logpath=self.log,
                                shotdir=os.path.join(self.work, "shots"), keep_window=True)
        self.n = 0

    def __enter__(self):
        self.h.start()
        self.h.enter_match(cache=self.state, mode="challenge")
        return self

    def __exit__(self, *exc):
        self.h.stop()

    def cmdfile(self, name, lines):
        path = os.path.join(self.work, name)
        with open(path, "w") as f:
            f.write("".join(l + "\n" for l in lines))
        return path

    def run(self, seed, inputs, feed=(), timeout=600):
        """The bytes $6a00-$77ff at each of len(inputs) passes from `seed`, or
        at as many as Hatari ran before its match loop stopped.

        `feed` is [(address, [word per pass])]: more words written at every
        pass, after the dump, to keep a difference in pacing from spreading
        (see CLOCK and SYNC).
        """
        self.n += 1
        h = self.h
        h.fast_forward(False)
        h.stateload(self.state)
        h.wait_frames(2)
        meta = json.load(open(seed + ".json"))
        regs = meta["registers"]
        mark = os.path.getsize(self.log)
        inject = ["l %s $0" % os.path.abspath(seed)]
        for name in ["D%d" % i for i in range(8)] + ["A%d" % i for i in range(8)] + ["USP", "ISP", "SR"]:
            inject.append("r %s=$%x" % (name.lower(), regs[name]))
        inject.append("e #%d" % MARK_IN)
        # One breakpoint armed at a time: the file run at pass k arms one after
        # the pass ($96c6), which arms pass k+1.
        def arm(pc, path):
            return "b pc = $%x :once :trace :quiet :file %s" % (pc, path)
        step = lambda k: os.path.join(self.work, "r%d_step%d.cmd" % (self.n, k))
        for k, pair in enumerate(inputs):
            relay = self.cmdfile("r%d_relay%d.cmd" % (self.n, k), [arm(PASS, step(k + 1))])
            lines = ["e #%d" % MARK_PASS, "m b $%x-$%x" % (LO, HI),
                     "w b $6c58 $%x" % pair[0], "w b $6c59 $%x" % pair[1]]
            lines += ["w w $%x $%x" % (addr, words[k]) for addr, words in feed]
            self.cmdfile("r%d_step%d.cmd" % (self.n, k), lines + [arm(0x96C6, relay)])
        self.cmdfile("r%d_step%d.cmd" % (self.n, len(inputs)), ["e #%d" % MARK_PASS])
        inject.append(arm(PASS, step(0)))
        path = self.cmdfile("inject%d.cmd" % self.n, inject)
        h.dbg_capture("b pc = $8198 :once :trace :quiet :file %s" % path, timeout=30)
        h.fast_forward(True)
        deadline = time.time() + timeout
        tag = "#%d (dec)" % MARK_PASS
        seen, pos, tail, last = 0, mark, "", time.time()
        while seen <= len(inputs):
            if time.time() > deadline:
                raise collect.Timeout("%d of %d passes; see %s" % (seen, len(inputs), self.log))
            time.sleep(0.2)
            if not h.alive():
                raise RuntimeError("Hatari died after %d passes; see %s" % (seen, self.log))
            with open(self.log, "rb") as f:
                f.seek(pos)
                chunk = f.read()
            pos += len(chunk)
            text = tail + chunk.decode(errors="replace")
            found = text.count(tag)
            seen += found
            if found:
                last = time.time()
            elif seen and time.time() - last > 15:
                break  # the match loop has ended
            tail = text[-len(tag) + 1:]
        h.fast_forward(False)
        h.dbg_capture("b all", timeout=30)
        text = open(self.log, "rb").read()[mark:].decode(errors="replace")
        if "#%d (dec)" % MARK_IN not in text:
            raise RuntimeError("the seed was never loaded; see %s" % self.log)
        out = []
        for block in text.split("#%d (dec)" % MARK_IN, 1)[1].split(tag)[1:]:
            mem = bytearray()
            for m in collect.Hatari._MEMLINE.finditer(block):
                if int(m.group(1), 16) & 0xFFFFFF == LO + len(mem):
                    mem += bytes(int(b, 16) for b in m.group(2).split())
                if len(mem) == HI - LO:
                    break
            if len(mem) != HI - LO:
                break
            out.append(bytes(mem))
        return out[:len(inputs)]


def per_video_frame(player, discs):
    """A fighter and discs without the two bytes the VBL handler keeps, which
    follow the video frame and not the pass: the fighter's cell (written from x
    at $10f32) and the countdown of a disc slot that is not live (act below
    $ff)."""
    return ({k: v for k, v in player.items() if k != "cell"},
            [{**d, "act": d["act"] if d["act"] == 0xFF else 0} for d in discs])


def compare(passes, hat):
    """What differs, pass by pass: decoded fields, raw bytes, frame counters."""
    fields, raw, counters = {}, {}, []
    for k, ((frame, o), h) in enumerate(zip(passes, hat)):
        d = dict(leaves(decode(o)))
        for name, value in leaves(decode(h)):
            if value != d[name]:
                fields.setdefault(name, [k, frame, d[name], value, 0])[4] += 1
        for i in range(len(o)):
            if o[i] != h[i]:
                raw.setdefault(LO + i, [k, 0])[1] += 1
        counters.append(u16(h, 0x6AB4) - u16(o, 0x6AB4))
    return fields, raw, counters


def report(name, passes, hat):
    fields, raw, counters = compare(passes, hat)
    offs = sorted(set(counters))
    print("%s: %d passes; decoded fields that differ: %d; bytes that differ: %d; "
          "$6ab4 Hatari minus oracle: %s (first nonzero at pass %s)"
          % (name, len(hat), len(fields), len(raw), offs[:6],
             next((k for k, c in enumerate(counters) if c), None)))
    for f, (k, frame, ov, hv, n) in sorted(fields.items(), key=lambda x: x[1][0])[:12]:
        print("    %s: first at pass %d (oracle frame %d): oracle %s, Hatari %s; %d passes"
              % (f, k, frame, ov, hv, n))
    if raw:
        print("    bytes: " + " ".join("$%x@%d(%d)" % (a, k, n)
                                       for a, (k, n) in sorted(raw.items())[:40]))
    return fields, raw, counters


def summary(run, mode, passes, hat):
    """One fixture row for one run in one mode."""
    fields, _, counters = compare(passes, hat)
    first = sorted(fields.items(), key=lambda x: x[1][0])[:8]
    return {"run": run, "mode": mode, "passes": len(hat), "oracle_passes": len(passes),
            "counter_drift": sorted(set(counters)), "fields_differing": len(fields),
            # field: [first pass, oracle frame, oracle, Hatari, passes]
            "first_differences": dict(first)}


def events(run, mode, passes, hat, keep=None):
    """Hatari's state at each pass (of the frames in `keep`) where a fighter's
    state or energy, a disc's flags, a held power or the bonus object changed.
    Values are Hatari's; `differs` names what the oracle had otherwise at that
    pass."""
    last = None
    for k, ((frame, o), h) in enumerate(zip(passes, hat)):
        d = decode(h)
        key = json.dumps([[p["state"], p["energy"], p["discs_out"]] for p in d["player"]]
                         + [[x["act"], x["own"], x["hook"]] for x in d["disc"]]
                         + [[p[:2] for p in d["power"]], d["object"][:3], d["finished"]])
        if key == last or (keep is not None and frame not in keep):
            continue
        last = key
        want = dict(leaves(decode(o)))
        row = {"run": run, "mode": mode, "pass": k, "frame": frame,
               "p": [[p[n] for n in ("x", "y", "state", "cell", "energy", "discs_out")]
                     for p in d["player"]],
               "discs": [[i, x["wx"], x["wy"], x["wz"], x["act"], x["own"]]
                         for i, x in enumerate(d["disc"]) if x["act"]],
               "power": d["power"], "object": d["object"][:3]}
        differs = {n: want[n] for n, v in leaves(d) if v != want[n]}
        if differs:
            row["differs"] = differs
        yield row


def write(out, row):
    out.write(json.dumps(row, separators=(",", ":")) + "\n")


def arguments(description):
    ap = argparse.ArgumentParser(description=description)
    ap.add_argument("--seed", default="seeds/match_challenge.seed")
    ap.add_argument("--oracle", default="oracle/disc-oracle")
    ap.add_argument("--state", required=True, help="CHALLENGE savestate of scripts/collect.py")
    ap.add_argument("--disk", default=collect.DEF_DISK)
    ap.add_argument("--tos", default=collect.DEF_TOS)
    ap.add_argument("--work", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("names", nargs="*", help="runs to replay (default: all)")
    return ap


def both(replayer, a, name, seed, script, frames, out, fixture=None,
         modes=("natural", "clocked", "synced"), keep=None):
    """One run on the oracle, then on Hatari in each of `modes` (see MODES): a
    summary row per mode, then the state rows of the last one.  Returns the
    oracle's trace, its passes and the Hatari runs."""
    work = os.path.join(a.work, name)
    os.makedirs(work, exist_ok=True)
    # A run that stands for a committed recording is made as it was
    # (reports/main-loop-pacing.md section 7); any other is timed as the ST.
    rows, passes = oracle(a.oracle, seed, script, frames, work,
                          LEGACY if fixture else ST)
    if fixture:
        check_fixture(fixture, rows)
    inputs = pass_inputs(rows)[: len(passes)]
    passes = passes[: len(inputs)]
    hats = {}
    for mode in modes:
        hats[mode] = hat = replayer.run(seed, inputs, feed=pass_words(passes, MODES[mode]))
        report("%s (%s)" % (name, mode), passes[: len(hat)], hat)
        write(out, summary(name, mode, passes, hat))
    for row in events(name, modes[-1], passes, hats[modes[-1]], keep):
        write(out, row)
    return rows, passes, hats


def check_fixture(fixture, rows):
    """The run is the recorded one: every column of the fixture's rows is what
    the oracle gives now.  `fixture` is the rows of this run."""
    by = {r["frame"]: r for r in rows}

    def same(want, got):
        if isinstance(want, dict):
            return all(same(v, got[k]) for k, v in want.items())
        if isinstance(want, list):
            return len(want) == len(got) and all(map(same, want, got))
        return want == got

    bad = [r["frame"] for r in fixture if not same(r, by[r["frame"]])]
    if bad:
        raise SystemExit("the oracle run is not the fixture's: frames %s" % bad[:5])
    print("  oracle run equals the fixture's %d rows" % len(fixture))
