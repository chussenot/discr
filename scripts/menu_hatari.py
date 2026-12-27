#!/usr/bin/env python3
"""How many steps the original's menus take per joystick report, on Hatari
(input-devices 6.1, "Menu control").

Boots the game from the floppy, walks to the menus and holds the joystick.
Non-stopping breakpoints on the handlers of the two menu loops (the row of
buttons, `$91ea`, and the grid of faces, `$8dd0`) log every step taken, with
the byte `$6c58` as the handler left it.  Each action of ACTIONS becomes one
record: the joystick keys held from then on, and the handlers that ran while
they were held.  The joystick is Hatari's emulation of port 1 from host keys,
so the reports are the IKBD's own.

    python3 scripts/menu_hatari.py --work /some/scratch/dir \\
        --out tests/fixtures/menu_reports.ndjson

Needs hatari, Xvfb, python-xlib, the disk image and a TOS ROM
(scripts/fetch_assets.sh).
"""
import argparse, json, os, re, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect

LAUNCHER_VBL = 0x2EFE

# The instruction after each `bclr`'s branch: one hit is one step.
HANDLERS = {
    0x924E: "row_left", 0x926A: "row_right", 0x928A: "row_fire",
    0x8EAA: "grid_up", 0x8EDC: "grid_down", 0x8E38: "grid_left",
    0x8E72: "grid_right", 0x8F0A: "grid_fire",
}

# The loops' tops: where the menu is waiting for a report.
ROW_LOOP, GRID_LOOP = 0x922C, 0x8E12

# (tag, keys held from here, menu the program is waiting in when it starts)
ACTIONS = [
    # The player count: a row of two.
    ("row_hold_right", ["Right"], "row"),
    ("row_release", [], None),
    ("row_hold_left", ["Left"], None),
    ("row_release_left", [], None),
    ("row_fire", ["Fire"], None),           # ONE PLAYER
    ("row_fire_release", [], None),
    # The characters: a grid of two rows of four.
    ("grid_hold_right", ["Right"], "grid"),
    ("grid_add_down", ["Right", "Down"], None),
    ("grid_drop_down", ["Right"], None),
    ("grid_release", [], None),
    ("grid_hold_up", ["Up"], None),
    ("grid_release_up", [], None),
    ("grid_hold_left", ["Left"], None),
    ("grid_release_left", [], None),
    # Fire while a direction is held, then the next menu, a row of four.
    ("grid_hold_right_again", ["Right"], None),
    ("grid_add_fire", ["Right", "Fire"], None),
    ("modes_drop_fire", ["Right"], "row"),
    ("modes_add_down", ["Right", "Down"], None),
    ("modes_release", [], None),
]

HOLD_VBLS = 120


class Log:
    """The handlers hit, in the order the debugger printed them."""

    def __init__(self, h, work):
        self.h, self.seen = h, 0
        for pc, name in HANDLERS.items():
            path = os.path.join(work, "%s.dbg" % name)
            with open(path, "w") as f:
                # `evaluate` of a constant marks which breakpoint it was.
                f.write("evaluate #%d\nm $6c58 1\n" % (5000000 + pc))
            out = h.dbg_capture("b pc = $%x :trace :file %s" % (pc, path))
            if "added" not in out:
                raise ValueError("Hatari refused breakpoint $%x: %s" % (pc, out))

    def take(self):
        with open(self.h.logpath, errors="replace") as f:
            text = f.read()[self.seen:]
        self.seen += len(text)
        hits = []
        for part in re.split(r"(?=#5\d{6} \(dec\))", text):
            m = re.match(r"#(5\d{6}) \(dec\)", part)
            if not m:
                continue
            byte = re.search(r"^0*6C58: ([0-9a-f]{2})", part, re.M | re.I)
            if not byte:
                raise ValueError("no $6c58 after a hit: %r" % part[:200])
            hits.append([HANDLERS[int(m.group(1)) - 5000000], int(byte.group(1), 16)])
        return hits


def wait_at(h, work, pc, what):
    """Wait until the program reaches `pc`."""
    done = os.path.join(work, "at.done")
    script = os.path.join(work, "at.dbg")
    if os.path.exists(done):
        os.unlink(done)
    with open(script, "w") as f:
        f.write("savebin %s $6a00 $100\n" % done)
    out = h.dbg_capture("b pc = $%x :once :trace :file %s" % (pc, script))
    if "added" not in out:
        raise ValueError("Hatari refused breakpoint $%x: %s" % (pc, out))
    deadline = time.time() + 240
    while not (os.path.exists(done) and os.path.getsize(done) == 0x100):
        if not h.alive() or time.time() > deadline:
            raise collect.Timeout("never reached: %s" % what)
        time.sleep(0.02)


def st_key(h, code):
    h.cmd("hatari-event keydown 0x%02x" % code)
    h.wait_frames(8)
    h.cmd("hatari-event keyup 0x%02x" % code)
    h.wait_frames(8)


def to_the_menus(h, work):
    deadline = time.time() + 240
    h.fast_forward(True)
    while h.peek_word(0x72) != LAUNCHER_VBL:
        if time.time() > deadline:
            raise collect.Timeout("LAUNCHER never started")
        h.wait_frames(20)
    # SPACE at the title, which only listens once its loop runs, then at the
    # credits.
    done = os.path.join(work, "credits.done")
    script = os.path.join(work, "credits.dbg")
    with open(script, "w") as f:
        f.write("savebin %s $6a00 $100\n" % done)
    h.dbg_capture("b pc = $9568 :once :trace :file %s" % script)
    while not os.path.exists(done):
        if time.time() > deadline:
            raise collect.Timeout("never reached the credits")
        h.fast_forward(False)
        st_key(h, 57)
        h.fast_forward(True)
        h.wait_frames(100)
    h.wait_frames(20)
    h.fast_forward(False)
    st_key(h, 57)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--work", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--disk", default=collect.DEF_DISK)
    ap.add_argument("--tos", default=collect.DEF_TOS)
    a = ap.parse_args()
    os.makedirs(a.work, exist_ok=True)
    records = []
    with collect.Hatari(disk=a.disk, tos=a.tos,
                        logpath=os.path.join(a.work, "hatari.log"),
                        shotdir=os.path.join(a.work, "shots")).start() as h:
        to_the_menus(h, a.work)
        wait_at(h, a.work, ROW_LOOP, "the player count row")
        h.wait_frames(20)
        log = Log(h, a.work)
        log.take()
        held = []
        for tag, keys, menu in ACTIONS:
            if menu:
                # The menu is waiting again, after its screen was drawn.
                wait_at(h, a.work, ROW_LOOP if menu == "row" else GRID_LOOP, tag)
                h.wait_frames(10)
            for key in [k for k in held if k not in keys]:
                h.pad.keyup(key)
            for key in [k for k in keys if k not in held]:
                h.pad.keydown(key)
            held = list(keys)
            h.wait_frames(HOLD_VBLS)
            records.append({"tag": tag, "keys": keys, "hits": log.take()})
            print(records[-1], file=sys.stderr)
    with open(a.out, "w") as f:
        for r in records:
            f.write(json.dumps(r, separators=(",", ":")) + "\n")


if __name__ == "__main__":
    main()
