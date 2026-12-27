#!/usr/bin/env python3
"""Record the screens outside a match on Hatari (match-hud-and-screens 3.2).

A scenario (scenarios/screens_*.yaml) boots the game from the floppy and walks
through screens with scripted input.  A screen is captured when the program
reaches a chosen instruction (a breakpoint that saves RAM), not after a delay:
the 32000 bytes of the shown buffer and the 16 colour words are hashed.  Each
scenario runs twice, in two Hatari processes, and the fixture is written only
if both runs give the same records; VBL counts between frames may differ by
one, and both are kept.

    python3 scripts/screens_hatari.py scenarios/screens_opening.yaml \\
        --work /some/scratch/dir [--runs 2] [--out tests/fixtures/x.ndjson]

The fixture holds hashes and small facts only.  Pictures of the captures are
written to --work, for a person to look at; do not commit them.

Needs hatari, Xvfb, python-xlib, the disk image and a TOS ROM
(scripts/fetch_assets.sh); Pillow only for the pictures.

Steps:
  boot: true                 wait for LAUNCHER (the program on the floppy that
                             plays LORI.NSQ and 50.NSQ) to take the VBL vector
  menu: true                 SPACE at the title, then a key at the credits
  wait: N                    N VBLs
  tap: Up|Down|Left|Right|Fire    joystick 1, one press
  joy2: V                    write V, then 0, to $6c59, the byte the IKBD
                             handler fills for the second joystick
  key: N                     ST keyboard scancode, press and release
  capture: TAG               with at: (a name in AT below, or a breakpoint
                             condition) and src: game (default) or launcher
                             random_opponent: true leaves the drawn opponent
                             out of the record
  volatile: true             (on a capture) leave the screen's hash out: only
                             the palette and state are reproducible
  capture_seq: [{...}]       one capture for each value of a register, all
                             armed together: tag, pc, reg, values or
                             first/last, src, also (more of the condition), timed (VBLs since the
                   capture before; after: true for the first one too), hw (also the
                   video chip's colours, as `shown`), volatile (no hash); key_after: an ST key pressed
                   once all are armed; tap_after: a joystick press then
  until: CONDITION           run until the breakpoint hits
  when: CONDITION            arm debugger commands (do: [...]) for that hit
  state: TAG                 record game variables, no screen
  each: [values]             with steps: [...], repeated with "{i}" replaced;
                             tap takes times: N
"""
import argparse, hashlib, json, os, subprocess, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
RAM = 0x100000
LAUNCHER_VBL = 0x2EFE

# Where each kind of screen waits for the player, so that a capture there does
# not depend on how long we waited.  The menu code is in PROGRAM.HA.
AT = {
    # $91ea: the pointer's loop, just after it drew its first animation frame.
    "buttons": "pc = $922c && d3 & $ffff = 5 && a5 = $6064",
    # $8dd0: the face grid's loop, with the chosen face lit.
    "faces": "pc = $8e12 && d4 & $ffff = 4 && d3 & $ff = $ff",
    "versus": "pc = $93fa",   # $92b6 waits for fire
    "result": "pc = $9514",   # $942c waits for fire
    "victory": "pc = $9606",  # $95ac waits for fire
    "paused": "pc = $1208a",  # spins while $6c57 is set
}


def main_checkout():
    """The disk image and TOS are gitignored, so a worktree does not have them."""
    out = subprocess.run(["git", "-C", ROOT, "rev-parse", "--path-format=absolute",
                          "--git-common-dir"], capture_output=True, text=True)
    return os.path.dirname(out.stdout.strip()) if out.returncode == 0 else ROOT


def asset(default):
    if os.path.exists(default):
        return default
    base = main_checkout()
    rel = os.path.relpath(default, ROOT)
    for p in (os.path.join(base, rel), os.path.join(base, os.path.basename(rel)),
              os.path.join(base, rel[len("tmp/"):] if rel.startswith("tmp/") else rel)):
        if os.path.exists(p):
            return p
    return default


def be(ram, at, n):
    return int.from_bytes(ram[at:at + n], "big")


def name_at(ram, record):
    return ram[record:record + 8].decode("latin1").strip() if 0 < record < RAM else ""


def game_state(ram):
    p1, p2 = be(ram, 0x6D18, 4), be(ram, 0x6D96, 4)
    return {"mode_6ca0": ram[0x6CA0], "two_6c96": ram[0x6C96],
            "opp_6c60": be(ram, 0x6C60, 2), "round_6c84": be(ram, 0x6C84, 2),
            "stage_6c9e": be(ram, 0x6C9E, 2),
            "wins_6c9a_6c98": [be(ram, 0x6C9A, 2), be(ram, 0x6C98, 2)],
            "p1": name_at(ram, p1), "p2": name_at(ram, p2),
            "points": [be(ram, p1 + 8, 2) if 0 < p1 < RAM else 0,
                       be(ram, p2 + 8, 2) if 0 < p2 < RAM else 0]}


def picture(ram, src):
    """The shown screen and its sixteen colours."""
    if src == "launcher":
        # $2cc8 swaps $12a0/$12a4 and shows the old $12a0: now in $12a4.
        # $2e8a points at the palette copied to $ff8240.
        base, pal = be(ram, 0x12A4, 4), be(ram, 0x2E8A, 4)
    else:
        base, pal = be(ram, 0x6AB0, 4), 0x156FC
    return ram[base:base + 32000], ram[pal:pal + 32]


def render(screen, palette, path):
    try:
        from PIL import Image
    except ImportError:
        return
    colours = [tuple(((be(palette, 2 * i, 2) >> s) & 7) * 36 for s in (8, 4, 0))
               for i in range(16)]
    img = Image.new("RGB", (320, 200))
    px = img.load()
    for y in range(200):
        for g in range(20):
            at = y * 160 + g * 8
            planes = [be(screen, at + 2 * p, 2) for p in range(4)]
            for x in range(16):
                px[g * 16 + x, y] = colours[sum(((planes[p] >> (15 - x)) & 1) << p
                                                for p in range(4))]
    img.save(path)


class Session:
    def __init__(self, work, disk, tos, run_vbls=None):
        self.work, self.n = work, 0
        os.makedirs(work, exist_ok=True)
        self.h = collect.Hatari(disk=disk, tos=tos, run_vbls=run_vbls,
                                logpath=os.path.join(work, "hatari.log"),
                                shotdir=os.path.join(work, "shots"))
        self.records = []

    # -- breakpoints ------------------------------------------------------
    def arm(self, condition, commands):
        """Run debugger commands the first time `condition` holds."""
        self.n += 1
        done = os.path.join(self.work, "bp%d.done" % self.n)
        script = os.path.join(self.work, "bp%d.dbg" % self.n)
        if os.path.exists(done):
            os.unlink(done)
        with open(script, "w") as f:
            f.write("".join(c + "\n" for c in commands))
            f.write("savebin %s $6a00 $100\n" % done)
        out = self.h.dbg_capture("b %s :once :trace :file %s" % (condition, script))
        if "added" not in out:
            raise ValueError("Hatari refused the breakpoint %r: %s"
                             % (condition, out.strip()))
        return done

    def wait_file(self, path, size, what, timeout=180):
        deadline = time.time() + timeout
        while not (os.path.exists(path) and os.path.getsize(path) == size):
            if not self.h.alive() or time.time() > deadline:
                raise collect.Timeout("never reached: %s" % what)
            time.sleep(0.02)

    def arm_capture(self, tag, condition, hw=False):
        ram = os.path.join(self.work, "%s.ram" % tag)
        if os.path.exists(ram):
            os.unlink(ram)
        # The hit prints its own marker and then the VBL count.
        marker = 700000 + self.n
        commands = ["evaluate #%d" % marker, "evaluate VBL"]
        if hw:
            # The colours as the video chip has them, part way through a fade.
            commands.append("savebin %s.hw $ff8240 $20" % ram)
        self.arm(condition, commands + ["savebin %s $0 $%x" % (ram, RAM)])
        return ram, marker

    def finish_capture(self, tag, armed, condition, src):
        path, marker = armed
        self.wait_file(path, RAM, "%s (%s)" % (tag, condition))
        time.sleep(0.05)
        with open(path, "rb") as f:
            ram = f.read()
        os.unlink(path)
        screen, palette = picture(ram, src)
        render(screen, palette, os.path.join(self.work, "%s.png" % tag))
        with open(os.path.join(self.work, "%s.screen" % tag), "wb") as f:
            f.write(screen)
        rec = {"tag": tag, "screen": hashlib.sha256(screen).hexdigest(),
               "palette": palette.hex()}
        if os.path.exists(path + ".hw"):
            with open(path + ".hw", "rb") as f:
                rec["shown"] = f.read().hex()
            os.unlink(path + ".hw")
        if src == "game":
            rec["state"] = game_state(ram)
        self.records.append(rec)
        return rec, marker

    def vbl_at(self, marker):
        """The VBL count the capture with `marker` printed when it hit."""
        with open(self.h.logpath, errors="replace") as f:
            text = f.read()
        after = text.split("#%d (dec)" % marker, 1)[1]
        return int(collect.Hatari._DEC.search(after).group(1))

    # -- steps ------------------------------------------------------------
    def tap(self, key, wait=40):
        # At real speed: in fast forward the press and the release can both
        # reach Hatari between two polls, and the joystick never moves.
        self.h.fast_forward(False)
        self.h.pad.keydown(key)
        self.h.wait_frames(8)
        self.h.pad.keyup(key)
        self.h.wait_frames(8)
        self.h.fast_forward(True)
        self.h.wait_frames(wait)

    def key(self, code, wait=40):
        self.h.fast_forward(False)
        # Hex: Hatari reads a one-digit argument as a character, so that
        # "keydown 1" presses the 1 key (scancode 2), not Escape.
        self.h.cmd("hatari-event keydown 0x%02x" % code)
        self.h.wait_frames(8)
        self.h.cmd("hatari-event keyup 0x%02x" % code)
        self.h.wait_frames(8)
        self.h.fast_forward(True)
        self.h.wait_frames(wait)

    def boot(self):
        deadline = time.time() + 120
        while self.h.peek_word(0x72) != LAUNCHER_VBL:
            if time.time() > deadline:
                raise collect.Timeout("LAUNCHER never started")
            self.h.wait_frames(20)

    def menu(self):
        """Title -> SPACE -> PROGRAM loads -> credits -> key -> main menu."""
        credits = self.arm("pc = $9568", [])
        while not os.path.exists(credits):
            self.key(57, 100)  # the title only listens once its loop runs
        self.wait_file(credits, 0x100, "credits")
        self.h.wait_frames(20)
        self.key(57, 100)

    def step(self, s):
        h = self.h
        if "boot" in s:
            self.boot()
        elif "menu" in s:
            self.menu()
        elif "wait" in s:
            h.wait_frames(s["wait"])
        elif "tap" in s:
            for _ in range(s.get("times", 1)):
                self.tap(s["tap"])
        elif "joy2" in s:
            h.dbg_capture("w b $6c59 $%x" % s["joy2"])
            h.wait_frames(6)
            h.dbg_capture("w b $6c59 $0")   # released
            h.wait_frames(40)
        elif "key" in s:
            self.key(s["key"])
        elif "capture" in s:
            src = s.get("src", "game")
            at = AT.get(s["at"], s["at"])
            armed = self.arm_capture(s["capture"], at)
            rec, _ = self.finish_capture(s["capture"], armed, at, src)
            if s.get("volatile"):
                # A match frame on an arena drawn by chance: palette only.
                del rec["screen"]
            if s.get("random_opponent"):
                # The program drew an opponent by chance: not reproducible.
                state = rec["state"]
                del state["opp_6c60"], state["p2"]
                state["points"][1] = None
        elif "capture_seq" in s:
            self.capture_seq(s["capture_seq"], s.get("key_after"), s.get("tap_after"))
        elif "until" in s:
            done = self.arm(s["until"], [])
            self.wait_file(done, 0x100, s["until"])
        elif "when" in s:
            self.arm(s["when"], s["do"])
        elif "state" in s:
            path = os.path.join(self.work, "state.ram")
            h.dump(path, 0, RAM)
            with open(path, "rb") as f:
                ram = f.read()
            self.records.append({"tag": s["state"], "state": game_state(ram),
                                 "clock_6c7c": ram[0x6C7C:0x6C80].hex(),
                                 "timeup_6c82": ram[0x6C82],
                                 "ended_6c83": ram[0x6C83],
                                 "score": [be(ram, 0x6D12, 2), be(ram, 0x6D92, 2)]})
        else:
            raise ValueError("unknown step %r" % s)

    def capture_seq(self, seqs, key=None, tap=None):
        """One capture per value of a register, all armed together, so that
        the program runs through the whole sequence without waiting for us."""
        items = []
        for c in seqs:
            values = c.get("values") or range(c.get("first", 0), c.get("last", -1) + 1)
            for n, v in enumerate(values):
                cond = "pc = $%x && %s & $ffff = %d" % (c["pc"], c["reg"], v)
                if "also" in c:
                    cond += " && " + c["also"]
                tag = c["tag"] % n
                src = c.get("src", "game")
                items.append((tag, cond, src, c,
                              self.arm_capture(tag, cond, c.get("hw", False))))
        # A key pressed once everything is armed: what starts the sequence.
        if key is not None:
            self.key(key)
        if tap is not None:
            self.tap(tap, wait=0)
        before = last = None
        for tag, cond, src, seq, armed in items:
            rec, marker = self.finish_capture(tag, armed, cond, src)
            if seq.get("volatile"):
                del rec["screen"]
            vbl = self.vbl_at(marker)
            # VBLs since the capture before in the same sequence: its timing.
            if seq.get("timed"):
                rec["vbls"] = vbl - before if seq is last or (before and seq.get("after")) else None
            before, last = vbl, seq


def expand(steps, i=None):
    """Unroll {each: [values], steps: [...]}; "{i}" stands for the value."""
    out = []
    for step in steps:
        if "each" in step:
            for v in step["each"]:
                out += expand(step["steps"], v)
            continue
        out.append(substitute(step, i))
    return out


def substitute(x, i):
    if i is None:
        return x
    if x == "{i}":
        return i
    if isinstance(x, str):
        return x.replace("{i}", str(i))
    if isinstance(x, dict):
        return {k: substitute(v, i) for k, v in x.items()}
    if isinstance(x, list):
        return [substitute(v, i) for v in x]
    return x


def run(scenario, work, disk, tos):
    s = Session(work, disk, tos)
    with s.h.start():
        s.h.cmd("hatari-option --frameskips 0")
        s.h.fast_forward(True)
        for i, step in enumerate(expand(scenario["steps"])):
            try:
                s.step(step)
            except Exception:
                print("screens_hatari: step %d %r failed" % (i, step), file=sys.stderr)
                if s.h.alive():
                    print("screens_hatari: screen then: %s"
                          % s.h.screen("failure.bmp")[0], file=sys.stderr)
                raise
    # State the program draws by chance, named by the scenario.
    for rec in s.records:
        for key in scenario.get("random_state", []):
            rec.get("state", {}).pop(key, None)
    return s.records


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("scenario")
    ap.add_argument("--work", required=True, help="scratch directory for pictures")
    ap.add_argument("--runs", type=int, default=2)
    ap.add_argument("--out", help="default: tests/fixtures/<name>.ndjson")
    ap.add_argument("--disk", default=asset(collect.DEF_DISK))
    ap.add_argument("--tos", default=asset(collect.DEF_TOS))
    a = ap.parse_args()
    scenario = collect.load_scenario(a.scenario)
    name = scenario["name"]
    out = a.out or os.path.join(ROOT, "tests", "fixtures", name + ".ndjson")
    runs = []
    for i in range(a.runs):
        runs.append(run(scenario, os.path.join(os.path.abspath(a.work), name, "run%d" % i),
                        a.disk, a.tos))
        print("run %d: %d records" % (i + 1, len(runs[-1])))
    screens = lambda r: {k: v for k, v in r.items() if k != "vbls"}
    for i, other in enumerate(runs[1:], 2):
        bad = [(x["tag"], x, y) for x, y in zip(runs[0], other)
               if screens(x) != screens(y)
               or abs((x.get("vbls") or 0) - (y.get("vbls") or 0)) > 1]
        if bad or len(other) != len(runs[0]):
            for tag, x, y in bad[:8]:
                print("differs: %s\n  run 1 %s\n  run %d %s" % (tag, x, i, y))
            sys.exit("screens_hatari: %s: runs 1 and %d differ in %d records"
                     % (name, i, len(bad)))
    # A frame's duration can fall either side of a VBL: keep every run's.
    for n, rec in enumerate(runs[0]):
        if rec.get("vbls") is not None:
            rec["vbls"] = [r[n]["vbls"] for r in runs]
    with open(out, "w") as f:
        f.write("".join(json.dumps(r, separators=(",", ":")) + "\n" for r in runs[0]))
    print("screens_hatari: %s: %d records, same screens over %d run(s) -> %s"
          % (name, len(runs[0]), a.runs, out))


if __name__ == "__main__":
    main()
