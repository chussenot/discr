#!/usr/bin/env python3
"""The second player's menu pages on Hatari, worked by a joystick in port 0
(bd discr-1e1.4.2.13).

As scripts/menu_hatari.py, with a second emulated joystick: port 0 is driven
from the host keys W A S D and F, port 1 from the cursor keys and right Ctrl.
Port 1 picks TWO PLAYERS and the first character; then port 0 works the
character grid and, the seven other characters having been given points, the
rating question.  The byte logged at each step is `$6c59`.

    python3 scripts/menu0_hatari.py --work /some/scratch/dir \\
        --out tests/fixtures/menu_reports_port0.ndjson
"""
import argparse, json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect
import menu_hatari as menu
import screens_hatari as screens

PORT0 = {"Up": "w", "Down": "s", "Left": "a", "Right": "d", "Fire": "f"}
for name, keysym in PORT0.items():
    collect.JOYKEY[name + "0"] = keysym

# (tag, port, keys held from here, the loop the program waits in first)
ACTIONS = [
    ("port1_on_second_page", 1, ["Right"], "grid"),
    ("port1_release", 1, [], None),
    ("grid_hold_right", 0, ["Right"], None),
    ("grid_add_down", 0, ["Right", "Down"], None),
    ("grid_drop_down", 0, ["Right"], None),
    ("grid_release", 0, [], None),
    ("grid_hold_up", 0, ["Up"], None),
    ("grid_release_up", 0, [], None),
    ("grid_hold_left", 0, ["Left"], None),
    ("grid_release_left", 0, [], None),
    ("grid_hold_right_again", 0, ["Right"], None),
    ("grid_add_fire", 0, ["Right", "Fire"], None),
    # The second player's rating question, a row of two.
    ("row_drop_fire", 0, ["Right"], "row"),
    ("row_add_down", 0, ["Right", "Down"], None),
    ("row_release", 0, [], None),
    ("row_hold_left", 0, ["Left"], None),
    ("row_release_left", 0, [], None),
    ("row_fire", 0, ["Fire"], None),
]


def config(work):
    """hatari.cfg with a joystick from keys in port 0 as well."""
    with open(os.path.join(collect.ROOT, "hatari.cfg")) as f:
        text = f.read()
    head, rest = text.split("[Joystick0]", 1)
    body, tail = rest.split("[Joystick1]", 1)
    body = body.replace("nJoystickMode = 0", "nJoystickMode = 2")
    for key, name in (("kUp", "W"), ("kDown", "S"), ("kLeft", "A"), ("kRight", "D"),
                      ("kFire", "F")):
        start = body.index(key + " = ")
        end = body.index("\n", start)
        body = body[:start] + "%s = %s" % (key, name) + body[end:]
    with open(os.path.join(work, "hatari.cfg"), "w") as f:
        f.write(head + "[Joystick0]" + body + "[Joystick1]" + tail)


class Log(menu.Log):
    """menu_hatari's log, with the byte of port 0."""

    def __init__(self, h, work):
        self.h, self.seen = h, 0
        for pc, name in menu.HANDLERS.items():
            path = os.path.join(work, "%s.dbg" % name)
            with open(path, "w") as f:
                f.write("evaluate #%d\nm $6c59 1\n" % (5000000 + pc))
            out = h.dbg_capture("b pc = $%x :trace :file %s" % (pc, path))
            if "added" not in out:
                raise ValueError("Hatari refused breakpoint $%x: %s" % (pc, out))

    def take(self):
        import re
        with open(self.h.logpath, errors="replace") as f:
            text = f.read()[self.seen:]
        self.seen += len(text)
        hits = []
        for part in re.split(r"(?=#5\d{6} \(dec\))", text):
            m = re.match(r"#(5\d{6}) \(dec\)", part)
            if not m:
                continue
            byte = re.search(r"^0*6C59: ([0-9a-f]{2})", part, re.M | re.I)
            if not byte:
                raise ValueError("no $6c59 after a hit: %r" % part[:200])
            hits.append([menu.HANDLERS[int(m.group(1)) - 5000000], int(byte.group(1), 16)])
        return hits


def run(work, disk, tos):
    os.makedirs(work, exist_ok=True)
    config(work)
    root, collect.ROOT = collect.ROOT, work
    h = collect.Hatari(disk=disk, tos=tos, logpath=os.path.join(work, "hatari.log"),
                       shotdir=os.path.join(work, "shots"))
    records = []
    try:
        h.start()
        collect.ROOT = root
        menu.to_the_menus(h, work)
        menu.wait_at(h, work, menu.ROW_LOOP, "the player count row")
        h.wait_frames(20)
        h.fast_forward(False)
        # Points for every character but the first: MACDO is not asked about.
        for i in range(1, 8):
            h.dbg_capture("w w $%x $64" % (0x79BE + 32 * i + 8))
        for keys in (["Right"], ["Fire"], ["Fire"]):
            for key in keys:
                h.pad.keydown(key)
            h.wait_frames(8)
            for key in keys:
                h.pad.keyup(key)
            h.wait_frames(100)
        log = Log(h, work)
        log.take()
        held = []
        for tag, port, keys, loop in ACTIONS:
            if loop:
                menu.wait_at(h, work, menu.ROW_LOOP if loop == "row" else menu.GRID_LOOP, tag)
                h.wait_frames(10)
            pressed = [k if port == 1 else k + "0" for k in keys]
            for key in [k for k in held if k not in pressed]:
                h.pad.keyup(key)
            for key in [k for k in pressed if k not in held]:
                h.pad.keydown(key)
            held = pressed
            h.wait_frames(menu.HOLD_VBLS)
            records.append({"tag": tag, "port": port, "keys": keys, "hits": log.take()})
            print(records[-1], file=sys.stderr)
        h.pad.release_all()
        h.wait_frames(100)
        path = os.path.join(work, "end.ram")
        h.dump(path, 0, screens.RAM)
        with open(path, "rb") as f:
            state = screens.game_state(f.read())
        records.append({"tag": "chosen", "two_6c96": state["two_6c96"],
                        "p1": state["p1"], "p2": state["p2"]})
        print(records[-1], file=sys.stderr)
    finally:
        h.stop()
    return records


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--work", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--runs", type=int, default=2)
    ap.add_argument("--disk", default=screens.asset(collect.DEF_DISK))
    ap.add_argument("--tos", default=screens.asset(collect.DEF_TOS))
    a = ap.parse_args()
    runs = [run(os.path.join(os.path.abspath(a.work), "run%d" % i), a.disk, a.tos)
            for i in range(a.runs)]
    if any(r != runs[0] for r in runs[1:]):
        sys.exit("menu0_hatari: the runs differ")
    with open(a.out, "w") as f:
        for r in runs[0]:
            f.write(json.dumps(r, separators=(",", ":")) + "\n")


if __name__ == "__main__":
    main()
