#!/usr/bin/env python3
"""Differentially validate disc-oracle against Hatari.

An oracle nobody checked is just a second bug surface. This runs the same
seed and the same input through both emulators and reports the FIRST place
they disagree, because that is the fact that tells you what to fix -- a
pass/fail count does not.

Both sides sample at the contract point (PC == $8198, before that instruction
runs; see reports/oracle-scope.md).

Two things are not a matter of the oracle's correctness, and are handled as the
owner decided on 2026-12-27 (reports/main-loop-pacing.md section 9):

* Renderer scratch.  In a frame of a long (two-frame) main-loop iteration the
  video interrupt cuts the drawing, and the sample shows one side of a write.
  The addresses of scripts/oracle_diff_ignore.json are ignored there, and only
  there, and the run says how many bytes in how many frames.  In any other
  frame a difference in one of them fails the run.  --strict ignores nothing.
* Joystick arrivals.  A report reaches Hatari at a point of the frame that the
  host decides.  The reference records it and the oracle replays it; a
  reference without that record is refused.
"""
import argparse, hashlib, json, os, re, subprocess, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from collect import Hatari, load_scenario   # noqa: E402
from oracle_timing import ST  # reports/main-loop-pacing.md section 7

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ORACLE = os.path.join(ROOT, "oracle", "disc-oracle")
IGNORE_LIST = os.path.join(ROOT, "scripts", "oracle_diff_ignore.json")
IKBD_JOY1 = 0x83B2      # move.b $fc02.w,$6c58.w
IKBD_JOY1_DONE = 0x83B8 # the next instruction: $6c58 holds the report
ARRIVAL_MARK = 616161   # brackets an arrival in Hatari's log
VALUE_MARK = 626262     # and its byte
# The oracle counts a frame from the sample point, 120 cycles into Hatari's, and
# takes two interrupts to reach $83b2 (scripts/oracle_captures.py's fixture).
ARRIVAL_OFFSET = 300
# A whole session is a few thousand VBLs; a hung one stops here.
RUN_VBLS = 60000
# One memdump window covers every address the oracle reports: $6ab4 counter,
# $6c58 joystick, $6ca0/$6d20 players, $6e3e disc array, $7616 tile grid.
#
# It has to reach $769d -- the END of the near bank's entry 16, tile 8's walk
# copy (a bank has 17 entries; tests/fixtures/banks.ndjson).  At
# nMemdumpLines = 200 the window stopped at $767f, so the floor's far row was
# never compared: exactly where the player stands (its idle cell is 15).  The
# differ skipped the missing bytes silently, which is how a blind spot
# survives.  The window is now 232 lines and coverage is ASSERTED below, not
# assumed.
WIN_LO, WIN_HI = 0x6a00, 0x76a0
GRID_END = 0x7616 + 17 * 8          # $769e, one past the last tile byte

# The screen double-buffer pointers. They swap every frame EXCEPT on a frame
# the game drops, and whether a frame drops depends on whether the main loop
# finished inside its cycle budget -- a cycle-timing question, which the oracle
# answers only to within about one interrupt (reports/main-loop-pacing.md §7).
# Measured in the Hatari reference: 462 swaps over 487 frames.
# They are video state, outside the oracle's contract; --strict includes them.
VIDEO_PTRS = range(0x6aac, 0x6ab4)

# Per-frame counters, and the rate each advances at.  Under a one-frame
# realignment these MUST be off by exactly the shift -- that is what makes a
# dropped frame identifiable rather than merely plausible.
#   $6ab4  addq.w #1  at $8198      $6ab6  subq.w #1 at $819c
#   $6c81  subq.b #1  at $81e2
FRAME_COUNTERS = [(0x6ab4, 2, +1), (0x6ab6, 2, -1), (0x6c81, 1, -1)]
COUNTER_BYTES = {a + k for a, w, _ in FRAME_COUNTERS for k in range(w)}

LABELS = [
    (0x6aac, 4, "screen buffer ptr A (video)"),
    (0x6ab0, 4, "screen buffer ptr B (video)"),
    (0x6ab4, 2, "$6ab4 frame counter"), (0x6c58, 1, "$6c58 joystick"),
    (0x6ca2, 2, "$6ca2 player1 X"), (0x6ca6, 2, "$6ca6 player1 Y"),
    (0x6cae, 1, "$6cae player1 state"), (0x6cb0, 2, "$6cb0 player1 cell"),
    (0x6d22, 2, "$6d22 player2 X"), (0x6d26, 2, "$6d26 player2 Y"),
    (0x6e3e, 2, "$6e3e disc0 world X"), (0x6e42, 2, "$6e42 disc0 world Z"),
    (0x6e44, 2, "$6e44 disc0 vel X"), (0x6e4a, 2, "$6e4a disc0 screen X"),
]


def label_for(addr):
    for a, n, name in LABELS:
        if a <= addr < a + n:
            return name
    if 0x6e3e <= addr < 0x704e:
        i = (addr - 0x6e3e) // 0x42
        return "disc[%d] +$%02x" % (i, (addr - 0x6e3e) % 0x42)
    # $7616..$761d is also this bank's entry 16; it is labelled as the near
    # bank's entry 0 below.
    if 0x7596 <= addr < 0x7616:
        # The far bank -- $9f5e is $a24c instruction-for-instruction with
        # $7596 substituted for $7616 (discr-ovl.3). The window has always
        # covered these bytes ($7596 > WIN_LO); this label is what used to be
        # missing, so a divergence in range fell through to "unlabelled"
        # instead of naming the cell.
        i = (addr - 0x7596) // 8
        return "far tile bank cell %d +$%x" % (i, (addr - 0x7596) % 8)
    if 0x7616 <= addr < 0x769e:
        i = (addr - 0x7616) // 8
        return "tile grid cell %d +$%x" % (i, (addr - 0x7616) % 8)
    if 0x6ca0 <= addr < 0x6d20:
        return "player1 record +$%02x" % (addr - 0x6ca0)
    if 0x6d20 <= addr < 0x6da0:
        return "player2 record +$%02x" % (addr - 0x6d20)
    return "unlabelled"


# A joystick programme, in wall-clock seconds from the start of the trace.
# Frames are ~20 ms, so these land within a frame or two; the differ does not
# assume where -- it reads back the frames on which $6c58 actually changed and
# builds the oracle's script from those.  What is being validated is the whole
# IKBD path: Hatari's real IKBD emits packets, the oracle's synthetic ACIA
# emits packets, and both games decode them into $6c58 themselves.
INPUT_PROGRAMMES = {
    # exercise each direction and fire once
    "sweep": [
        (1.2, "Right", True), (2.0, "Right", False),
        (2.6, "Left", True),  (3.4, "Left", False),
        (4.0, "Up", True),    (4.5, "Up", False),
        (5.0, "Fire", True),  (5.2, "Fire", False),
    ],
    # The policy scripts/explore.py found most productive: pin the player at
    # the far-right cell and pulse fire.  "Walk to cell 16" degenerates to
    # "hold Right" once he is against the edge, which is the only reason this
    # closed-loop result can be replayed open-loop into Hatari at all.
    # Two LIGHT programmes, transcribed from autopilot scripts that reached
    # otherwise-unreachable player states.  Light matters: input density is
    # what shortens the validated window, and these are 4 joystick changes
    # each, so the window should stay near the idle 275 rather than collapsing
    # to rightfire's 116.  Frame f in the autopilot script -> t = f * 0.02 s.
    #   leftright  (autopilot cell 14, no fire): state 11 at f64, state 23 at f97
    "leftright": [(0.10, "Left", True), (0.46, "Left", False),
                  (1.96, "Right", True), (7.50, "Right", False)],
    #   rightpause (autopilot cell 16, no fire): state 19 at f236, state 31 at f318
    "rightpause": [(0.10, "Right", True), (0.22, "Right", False),
                   (5.82, "Right", True), (9.00, "Right", False)],
    "rightfire": ([(0.4, "Right", True)] +
                  [t for i in range(24)
                   for t in ((0.9 + i * 0.16, "Fire", True),
                             (0.9 + i * 0.16 + 0.05, "Fire", False))] +
                  [(6.4, "Right", False)]),
}


def trace_with_arrivals(h, frames, **kw):
    """Hatari.frame_trace() of the compared window, and [(FrameCycles, $6ab4,
    byte)] for every report the keyboard handler wrote to $6c58 during it."""
    for pc, name, body in (
            (IKBD_JOY1, "ikbd.cmd",
             "e #%d\ne FrameCycles\ne ($6ab4).w\n" % ARRIVAL_MARK),
            (IKBD_JOY1_DONE, "ikbd_value.cmd",
             "e #%d\ne ($6c58).b\n" % VALUE_MARK)):
        cmd = os.path.abspath(os.path.join(h.shotdir, name))
        with open(cmd, "w") as f:
            f.write(body)
        h.dbg_capture("b pc = $%x :trace :quiet :file %s" % (pc, cmd))
    mark = os.path.getsize(h.logpath)
    snaps = h.frame_trace(WIN_LO, frames, **kw)       # ends with `b all`
    with open(h.logpath, errors="replace") as f:
        f.seek(mark)
        v = [int(x) for x in re.findall(r"#(\d+)(?:/-?\d+)? \(dec\)", f.read())]
    arrivals, pending = [], None
    for i, x in enumerate(v):
        if x == ARRIVAL_MARK:
            pending = (v[i + 1], v[i + 2])
        elif x == VALUE_MARK and pending:
            arrivals.append(pending + (v[i + 1],))
            pending = None
    return snaps, arrivals


def hatari_side(scn, seed_path, frames, keep_window=False, programme=None):
    """Capture a seed and, in the same session, trace from it."""
    name = scn.get("name", "oracle_diff")
    os.environ.setdefault("SDL_AUDIODRIVER", "dummy")
    h = Hatari(logpath="tmp/%s-hatari.log" % name,
               shotdir="tmp/shots-%s" % name, keep_window=keep_window,
               run_vbls=RUN_VBLS)
    try:
        h.start()
        h.enter_match(cache="tmp/match_%s.sav" % scn.get("mode", "training"),
                      mode=scn.get("mode", "training"))
        h.wait_frames(scn.get("settle", 15))
        meta = h.seed(seed_path)
        during = None
        if programme:
            def during():
                t0 = time.time()
                for when, key, down in programme:
                    time.sleep(max(0.0, t0 + when - time.time()))
                    (h.pad.keydown if down else h.pad.keyup)(key)
                time.sleep(max(0.0, t0 + (frames + 8) * 0.021 - time.time()))
            h.release()
        snaps, arrivals = trace_with_arrivals(h, frames + 8, during=during, at=None)
        h.release()
        return meta, snaps, arrivals
    finally:
        h.stop()


def script_from_trace(snaps, seed_counter, path, arrivals=None):
    """Turn what Hatari's IKBD delivered into an oracle script.

    The stimulus is injected into Hatari by wall-clock XTEST, so which frame it
    lands on is not ours to choose -- we read it back.  The oracle still has to
    decode it: the script queues IKBD packets, never the byte.

    With `arrivals` (from trace_with_arrivals) there is one line per report:
    its frame, its byte and, as the script's fifth column, the cycle at which
    it arrived.  Without (scripts/oracle_captures.py compares fixed delays),
    one line per change of $6c58/$6c59 between samples.  The two differ where
    the GAME changes the byte: it clears the fire bit it has used, which is not
    a report.  Returns [(frame, joy1, joy0, cycle or None)].
    """
    changes = []
    prev = None
    for cnt, m in snaps:
        cur = (m.get(0x6c58, 0), m.get(0x6c59, 0))
        if prev is not None and cur != prev:
            f = cnt - seed_counter - 1
            if f >= 1:
                changes.append((f, prev, cur))
        prev = cur
    if arrivals is None:
        out = [(f, cur[0], cur[1], None) for f, _, cur in changes]
    else:
        out = [(n - seed_counter - 1, value, 0, max(0, cyc - ARRIVAL_OFFSET))
               for cyc, n, value in arrivals if n - seed_counter - 1 >= 1]
        reported = {(r[0], r[1]) for r in out}
        lost = [f for f, old, cur in changes
                if (f, cur[0]) not in reported and (f, cur[0] | 0x80) not in reported
                and cur != (old[0] & 0x7f, old[1]) or cur[1] != old[1]]
        if lost:
            raise SystemExit("no report was recorded for the joystick change(s) "
                             "at frame(s) %s; re-record with --refresh" % lost)
    lines = ["# derived from the joystick reports Hatari delivered", "j 0 00 00"]
    lines += ["j %d %02x %02x%s" % (f, j1, j0, "" if at is None else " %d" % at)
              for f, j1, j0, at in out]
    with open(path, "w") as f:
        f.write("\n".join(lines) + "\n")
    return out


def save_reference(path, meta, secs, snaps, arrivals):
    with open(path, "w") as f:
        json.dump({"meta": meta, "secs": secs, "ikbd": arrivals,
                   "snaps": [[c, {("%x" % k): v for k, v in m.items()}]
                             for c, m in snaps]}, f)


def load_reference(path, joystick):
    """A cached Hatari reference.  For a joystick differential it must carry
    the report arrivals: without them the oracle would be run the old way."""
    with open(path) as f:
        c = json.load(f)
    if joystick and ("ikbd" not in c or any(len(a) != 3 for a in c["ikbd"])):
        raise SystemExit("%s has no joystick arrivals (recorded before they "
                         "were kept); re-record it with --refresh" % path)
    c["snaps"] = [(cnt, {int(k, 16): v for k, v in m.items()})
                  for cnt, m in c["snaps"]]
    return c


def oracle_side(seed_path, script_path, frames, out_path):
    if not os.path.exists(ORACLE):
        raise SystemExit("build the oracle first:  make -C oracle")
    t0 = time.time()
    r = subprocess.run([ORACLE, *ST, "--seed", seed_path, "--script", script_path,
                        "--frames", str(frames), "--window", hex(WIN_LO),
                        hex(WIN_HI), "--trace", out_path, "--debug-regs"],
                       capture_output=True, text=True)
    if r.returncode:
        sys.stderr.write(r.stderr)
        raise SystemExit("disc-oracle failed (exit %d)" % r.returncode)
    if r.stderr.strip():
        sys.stderr.write(r.stderr)
    recs = [json.loads(l) for l in open(out_path)]
    return recs, time.time() - t0


def load_ignore(path=IGNORE_LIST):
    """[(lo, length, entry)] of the addresses a long-iteration frame may differ in."""
    with open(path) as f:
        data = json.load(f)
    out = []
    for e in data["ranges"]:
        for key in ("what", "written_by", "read_by", "measured"):
            if not e.get(key):
                raise SystemExit("%s: $%s has no '%s'" % (path, e.get("lo"), key))
        out.append((int(e["lo"], 16), e["len"], e))
    return out


def long_frame(recs, i):
    """Whether oracle record i belongs to a two-frame main-loop iteration.

    `outer` counts the iterations STARTED ($96b6) since the previous sample.  A
    record with 0 is an iteration's second frame; the record before it is its
    first, the one whose sample cuts the drawing.  The last record of a trace
    has no successor and is not used for comparison.
    """
    return recs[i]["outer"] == 0 or (i + 1 < len(recs) and recs[i + 1]["outer"] == 0)


def split_diffs(diffs, ignore, is_long):
    """(counted, ignored, misplaced).  `misplaced` are listed addresses that
    differ where the list does not apply; they are also in `counted`."""
    listed = {x for lo, n, _ in ignore for x in range(lo, lo + n)}
    ignored = [x for x in diffs if is_long and x in listed]
    counted = [x for x in diffs if x not in ignored]
    misplaced = [] if is_long else [x for x in diffs if x in listed]
    return counted, ignored, misplaced


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--scenario", default="scenarios/oracle_seed.yaml")
    ap.add_argument("--frames", type=int, default=300)
    ap.add_argument("--seed", default=None,
                    help="seed the Hatari capture writes; default "
                         "seeds/oracle_check_<programme>.seed")
    ap.add_argument("--script", default=None,
                    help="oracle input script; default: idle")
    ap.add_argument("--input", nargs="?", const="sweep", default=None,
                    choices=sorted(INPUT_PROGRAMMES),
                    help="drive a joystick programme through both sides")
    ap.add_argument("--keep-window", action="store_true")
    ap.add_argument("--cache", default="tmp/hatari_ref.json",
                    help="reuse a saved Hatari reference run if present")
    ap.add_argument("--refresh", action="store_true",
                    help="re-run Hatari even if the cache exists")
    ap.add_argument("--strict", action="store_true",
                    help="ignore nothing from %s" % os.path.basename(IGNORE_LIST))
    ap.add_argument("--video", action="store_true",
                    help="also compare the video double-buffer pointers")
    ap.add_argument("--tier2", action="store_true",
                    help="continue past a dropped-frame desync with an "
                         "alignment offset, as a labelled evidence tier")
    ap.add_argument("--tier2-confirm", type=int, default=6,
                    help="frames a realignment must hold clean to be accepted")
    ap.add_argument("--min-agree", type=int, default=275,
                    help="frames of exact agreement required to pass; the "
                         "default is the measured cycle-accuracy boundary")
    a = ap.parse_args(argv)

    scn = load_scenario(a.scenario)
    if a.input and a.cache == ap.get_default("cache"):
        a.cache = "tmp/hatari_ref_%s.json" % a.input
    script = a.script
    if not script:
        script = "tmp/idle.script"
        os.makedirs("tmp", exist_ok=True)
        with open(script, "w") as f:
            f.write("# no input\nj 0 00 00\n")

    if not a.seed:
        a.seed = "seeds/oracle_check_%s.seed" % (a.input or "idle")
    ignore = [] if a.strict else load_ignore()

    if a.cache and os.path.exists(a.cache) and not a.refresh:
        print("== Hatari side (cached %s)" % a.cache, flush=True)
        c = load_reference(a.cache, a.input)
        meta, hat_secs, snaps = c["meta"], c["secs"], c["snaps"]
        arrivals = c.get("ikbd", [])
        if not os.path.exists(a.seed):
            raise SystemExit("cache present but %s is gone; re-run with --refresh"
                             % a.seed)
        with open(a.seed, "rb") as f:
            if hashlib.sha256(f.read()).hexdigest() != meta["sha256"]:
                raise SystemExit("%s is not the seed %s was recorded from; "
                                 "re-run with --refresh" % (a.seed, a.cache))
    else:
        print("== Hatari side (seed + trace) ...", flush=True)
        t0 = time.time()
        meta, snaps, arrivals = hatari_side(scn, a.seed, a.frames, a.keep_window,
                                            INPUT_PROGRAMMES.get(a.input))
        hat_secs = time.time() - t0
        if a.cache:
            save_reference(a.cache, meta, hat_secs, snaps, arrivals)
    print("   seed $6ab4=%d sha256=%s.. ; %d traced frames in %.1fs"
          % (meta["vbl_counter_6ab4"], meta["sha256"][:16], len(snaps), hat_secs))

    if a.input:
        script = "tmp/derived.script"
        ch = script_from_trace(snaps, meta["vbl_counter_6ab4"], script, arrivals)
        print("   joystick reports Hatari delivered (frame=joy1/joy0@cycle): %s"
              % (", ".join("f%d=$%02x/$%02x@%s" % c for c in ch) or "NONE"))
        if not ch:
            raise SystemExit("no joystick activity reached the game -- the "
                             "input programme did not land")

    print("== oracle side ...", flush=True)
    # One frame more than compared: it says whether the last one is long.
    recs, orc_secs = oracle_side(a.seed, script, a.frames + 1,
                                 "tmp/oracle_diff.ndjson")
    print("   %d frames in %.2fs" % (len(recs), orc_secs))

    # ---- align on $6ab4, which both sides compute themselves --------------
    # Capturing the seed costs a 1 MB savebin, so Hatari's trace starts a few
    # frames after the seed instant.  Align on the game's own counter and skip
    # the oracle frames that precede the trace; they stay unvalidated, and the
    # count is reported rather than hidden.
    hat_by_cnt = {c: i for i, (c, _) in enumerate(snaps)}
    ostart = next((i for i, r in enumerate(recs)
                   if r["vbl_6ab4"] in hat_by_cnt), None)
    if ostart is None:
        raise SystemExit("cannot align: no oracle frame shares a $6ab4 with the "
                         "trace (oracle %s.., Hatari %s..)"
                         % (recs[0]["vbl_6ab4"], snaps[0][0]))
    start = hat_by_cnt[recs[ostart]["vbl_6ab4"]]
    have = snaps[start][1]
    missing = [x for x in range(WIN_LO, WIN_HI) if x not in have]
    if missing:
        raise SystemExit(
            "Hatari's memdump window does not cover the compared range: %d of "
            "%d bytes absent, first $%04x last $%04x. Raise nMemdumpLines in "
            "hatari.cfg and re-record the reference -- comparing a partial "
            "window silently under-reports coverage."
            % (len(missing), WIN_HI - WIN_LO, missing[0], missing[-1]))
    if GRID_END > WIN_HI:
        raise SystemExit("the window stops at $%04x, before the tile grid ends "
                         "at $%04x" % (WIN_HI, GRID_END))
    print("   aligned on $6ab4=%d: oracle frame %d == Hatari trace index %d"
          % (recs[ostart]["vbl_6ab4"], ostart, start))
    if ostart:
        print("   (oracle frames 0..%d precede the Hatari trace and are not "
              "compared)" % (ostart - 1))

    # ---- step 3: the two sides must START identical ----------------------
    _, m0 = snaps[start]
    o0 = bytes.fromhex(recs[ostart]["mem"])
    bad0 = [x for x in range(WIN_LO, WIN_HI) if x in m0 and m0[x] != o0[x - WIN_LO]]
    if bad0:
        print("\nSTART MISMATCH at %d byte(s):" % len(bad0))
        for x in bad0[:24]:
            print("   $%04x   %-26s Hatari=%02x oracle=%02x"
                  % (x, label_for(x), m0[x], o0[x - WIN_LO]))
        print("The two sides differ at the first comparable frame. Either the "
              "seed capture is wrong, or the oracle already diverged in the "
              "%d frames before the trace begins." % ostart)
        return 1
    print("   start check: first comparable frame identical across %d bytes"
          % (WIN_HI - WIN_LO))

    # ---- compare ---------------------------------------------------------
    skip = set() if a.video else set(VIDEO_PTRS)
    if skip:
        print("   excluding $%04x-$%04x (video double-buffer pointers; "
              "--video to include)" % (min(skip), max(skip)))
    if a.strict:
        print("   --strict: the ignore list is off")

    def cmp_at(oi, hi_):
        """Bytes differing between oracle record oi and Hatari trace index hi_."""
        if not (0 <= oi < len(recs) and 0 <= hi_ < len(snaps)):
            return None
        hm = snaps[hi_][1]
        om = bytes.fromhex(recs[oi]["mem"])
        return [x for x in range(WIN_LO, WIN_HI)
                if x in hm and hm[x] != om[x - WIN_LO]]

    # The last oracle record only says whether the one before it is long.
    n = min(len(recs) - ostart - 1, len(snaps) - start)
    if "outer" not in recs[ostart]:
        raise SystemExit("the oracle trace has no `outer` column; rebuild it: "
                         "make -C oracle")
    first_any = None
    tier1 = None            # frames of frame-exact agreement
    shift = 0               # accumulated dropped-frame realignment
    drops = []
    compared = differing = 0
    ignored_at = {}         # frame index -> ignored addresses
    misplaced_at = {}       # frame index -> listed addresses, normal frame
    i = 0
    while i < n:
        cnt, hm = snaps[start + i]
        oi = ostart + i + shift
        if oi >= len(recs):
            break
        rec = recs[oi]
        om = bytes.fromhex(rec["mem"])
        alldiff = [x for x in range(WIN_LO, WIN_HI)
                   if x in hm and hm[x] != om[x - WIN_LO]]
        if alldiff and first_any is None:
            first_any = (i, alldiff)
        diffs, ignored, misplaced = split_diffs(
            [x for x in alldiff if x not in skip], ignore, long_frame(recs, oi))
        compared += 1
        if ignored:
            ignored_at[i] = ignored
        if misplaced:
            misplaced_at[i] = misplaced
        if not diffs:
            i += 1
            continue
        differing += 1

        if tier1 is None:
            tier1 = i
            print("\nFIRST DIVERGENCE at frame %d (%d byte(s), %s iteration)"
                  % (i, len(diffs), "long" if long_frame(recs, oi) else "one-frame"))
            print("   oracle PC=$%04x SR=$%04x $6ab4=%d"
                  % (rec["pc"], rec["sr"], rec["vbl_6ab4"]))
            print("\n   %-8s %-26s %-8s %-8s" % ("addr", "what", "Hatari", "oracle"))
            for x in diffs[:20]:
                print("   $%04x   %-26s %-8s %-8s"
                      % (x, label_for(x), "%02x" % hm[x], "%02x" % om[x - WIN_LO]))
            if len(diffs) > 20:
                print("   ... %d more" % (len(diffs) - 20))
            print("\n   %d frames agreed before this." % i)
            if first_any and first_any[0] < i:
                print("   (including the video pointers and ignored bytes, the "
                      "first difference was at frame %d)" % first_any[0])

        if not a.tier2:
            # Go on: the ignored bytes are counted, and a listed address in a
            # one-frame iteration is looked for, over the whole run.
            i += 1
            continue

        # ---- tier 2: is this the stereotyped one-dropped-frame desync? ------
        # Accept a realignment only if, after shifting, the ONLY bytes still
        # differing are the per-frame counters AND each is off by exactly the
        # amount the shift predicts.  That is a falsifiable test for "one side
        # dropped a frame", not a licence to slide until something matches.
        def counters_confirm(oi, hi_, delta):
            d2 = cmp_at(oi, hi_)
            if d2 is None:
                return False
            stray = [x for x in d2 if x not in skip and x not in COUNTER_BYTES]
            if stray:
                return False
            hm2, om2 = snaps[hi_][1], bytes.fromhex(recs[oi]["mem"])
            for addr, width, rate in FRAME_COUNTERS:
                if addr not in hm2:
                    continue
                hv = ov = 0
                for k in range(width):
                    hv = (hv << 8) | hm2[addr + k]
                    ov = (ov << 8) | om2[addr + k - WIN_LO]
                if hv != (ov + rate * -delta) % (1 << (8 * width)):
                    return False
            return True

        realigned = False
        for delta in (-1, +1):
            if all(counters_confirm(ostart + i + shift + delta + k,
                                    start + i + k, delta)
                   for k in range(min(a.tier2_confirm, n - i))):
                shift += delta
                drops.append((i, delta))
                realigned = True
                break
        if not realigned:
            print("\n   tier 2: no counter-confirmed realignment at frame %d."
                  % i)
            for delta in (-1, +1):
                row = []
                for k in range(min(8, n - i)):
                    d2 = cmp_at(ostart + i + shift + delta + k, start + i + k)
                    row.append("-" if d2 is None else
                               str(len([x for x in d2 if x not in skip
                                        and x not in COUNTER_BYTES])))
                print("      shift %+d: stray bytes for the next frames: %s"
                      % (delta, " ".join(row)))
            print("      A clean column means the shift holds for that frame. "
                  "A single clean frame followed by stray bytes is NOT a "
                  "dropped frame -- the runs have genuinely parted, and the "
                  "counters being off by one is a consequence, not the cause.")
            break
        print("   tier 2: dropped frame at %d (shift %+d, counters confirm); "
              "continuing" % (i, drops[-1][1]))
        i += 1

    if tier1 is None:
        tier1 = compared
    if not differing:
        print("\nZERO DIVERGENCES over %d frames x %d bytes%s%s."
              % (compared, WIN_HI - WIN_LO - len(skip),
                 "" if a.video else " (video pointers excluded)",
                 ", ignored bytes aside" if ignored_at else ""))
    print("\nframes compared %d, agreeing %d, differing %d"
          % (compared, compared - differing, differing))
    print("ignored %d byte(s) in %d frame(s)%s"
          % (sum(map(len, ignored_at.values())), len(ignored_at),
             " (--strict: nothing may be ignored)" if a.strict else
             " of long iterations; the list, %s:" % os.path.relpath(IGNORE_LIST, ROOT)))
    for lo, length, e in ignore:
        hit = [f for f, xs in ignored_at.items() if any(lo <= x < lo + length for x in xs)]
        print("   $%04x+%d  %-48s %d frame(s)%s"
              % (lo, length, e["what"], len(hit),
                 (" " + ",".join(map(str, hit[:8]))) if hit else ""))
    if a.tier2:
        print("\n   TIER 2 (drop-realigned): agreement to frame %d with %d "
              "realignment(s) %s"
              % (i, len(drops), [d for d in drops] or ""))
        print("   Tier-2 reach is for OBSERVATION ONLY -- every claim drawn "
              "from beyond frame %d must be labelled tier 2." % tier1)
    print("\nTIER 1 (frame-exact): %d frames." % tier1)
    if misplaced_at:
        f, xs = sorted(misplaced_at.items())[0]
        print("FAIL: a listed address differs outside a long iteration, in %d "
              "frame(s), first frame %d ($%s). The list does not excuse it."
              % (len(misplaced_at), f, ", $".join("%04x" % x for x in xs)))
        return 1
    if tier1 >= a.min_agree:
        print("PASS: %d >= --min-agree %d." % (tier1, a.min_agree))
        print("speed: oracle %.0f fps, Hatari %.0f fps (%.0fx)"
              % (len(recs) / orc_secs, len(snaps) / hat_secs,
                 (len(recs) / orc_secs) / max(1e-9, len(snaps) / hat_secs)))
        return 0
    print("FAIL: only %d frames agreed, below --min-agree %d." % (tier1, a.min_agree))
    return 1


if __name__ == "__main__":
    sys.exit(main())
