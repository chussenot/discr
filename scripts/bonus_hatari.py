#!/usr/bin/env python3
"""What Hatari does with a barrier and with an unclaimed bonus (bonus-system 1).

Two runs from one cached CHALLENGE savestate (scripts/collect.py writes one),
with no input.  The only patch is D0 at $9d30, the roll before it is masked,
once per run:

barrier   roll 0: the barrier spawns; non-stopping breakpoints log every disc
          it turns ($9bba moving away from player 1, $9c2c toward him) and the
          end of its retraction ($9c78).  Screenshots go to --workdir.
unclaimed roll 8: a double-damage tile; breakpoints log every roll, claim,
          withdrawal ($9cdc) and removal draw ($14912) that follows.

    cp tmp/match_challenge.sav /some/scratch/dir/
    python3 scripts/bonus_hatari.py --state /some/scratch/dir/match_challenge.sav \
        --workdir /some/scratch/dir --out tests/fixtures/bonus_hatari.ndjson

Each record is {run, event, counter ($6ab4), x ($6e36), code ($6e3a)}.
"""
import argparse, json, os, re

import collect

RUNS = {
    "barrier": (0, 600, {0x9BBA: "turned_back_far", 0x9C2C: "turned_back_near",
                         0x9C78: "withdrawn"}),
    "unclaimed": (8, 800, {0x9AEA: "tile_rolled", 0x9AB6: "barrier_rolled",
                           0xA298: "claimed_by_p2", 0x9FA6: "claimed_by_p1",
                           0x9CDC: "tile_withdrawn", 0x14912: "tile_draw",
                           0x9A52: "setup"}),
}


def run(a, name):
    roll, frames, pcs = RUNS[name]
    log = os.path.join(a.workdir, name + ".log")
    h = collect.Hatari(logpath=log, shotdir=os.path.join(a.workdir, "shots"))
    events = dict(pcs)
    events[0x9D30] = "forced_roll"
    try:
        h.start()
        h.enter_match(cache=a.state, mode="challenge")
        h.wait_frames(10)
        mark = os.path.getsize(log)
        for pc in events:
            cmds = os.path.join(a.workdir, "%x.cmd" % pc)
            with open(cmds, "w") as f:
                f.write("r d0=%d\n" % roll if pc == 0x9D30 else "")
                f.write("e $%x\ne ($6ab4).w\ne ($6e36).w\ne ($6e3a).w\n" % pc)
            once = " :once" if pc == 0x9D30 else ""
            h.dbg_capture("b pc = $%x%s :trace :quiet :file %s" % (pc, once, cmds))
        if name == "barrier":
            for k in range(40):
                h.wait_frames(8)
                h.screen("barrier%02d.bmp" % k)
        else:
            h.fast_forward(True)
            h.wait_frames(frames)
            h.fast_forward(False)
        h.dbg_capture("b all", timeout=30)
    finally:
        h.stop()
    text = open(log, "rb").read()[mark:].decode(errors="replace")
    vals = [int(v) for v in re.findall(r"#(\d+) \(dec\)", text)]
    i = 0
    while i + 3 < len(vals):
        if vals[i] in events:
            yield {"run": name, "event": events[vals[i]], "counter": vals[i + 1] & 0xFFFF,
                   "x": vals[i + 2] & 0xFFFF, "code": vals[i + 3] & 0xFFFF}
            i += 4
        else:
            i += 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--state", required=True)
    ap.add_argument("--workdir", required=True)
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    with open(a.out, "w") as f:
        for name in RUNS:
            for r in run(a, name):
                f.write(json.dumps(r, separators=(",", ":")) + "\n")


if __name__ == "__main__":
    main()
