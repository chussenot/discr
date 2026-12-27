#!/usr/bin/env python3
"""Drop player 1 through the floor on Hatari (bd discr-1e1.2.2.8).

Loads a cached CHALLENGE savestate (scripts/collect.py writes one), zeroes the
walk copy of the cell player 1 stands on ($7616 + 8*$6cb0) and logs, at every
update pass ($a4ea), $6ab4, the two states ($6cae, $6d2e), player 1's lost flag
($6cac), player 2's won flag ($6d2d), the finished count ($6c83) and player 1's
cell.  Each row written is one change of those values.  The match loop leaves
as soon as the second end sequence finishes, so no pass sees finished = 2: the
two increments ($10aba, $c3b2) are logged too, as {counter, end_of: player,
finished: the count before it}.

    cp tmp/match_challenge.sav /some/scratch/dir/
    python3 scripts/fall_hatari.py --state /some/scratch/dir/match_challenge.sav \
        --workdir /some/scratch/dir --disk DISK --tos TOS \
        --out tests/fixtures/fall_hatari.ndjson
"""
import argparse, json, os, re, shutil

import collect

PASS = 0xA4EA
ENDS = {0x10ABA: 1, 0xC3B2: 2}
FIELDS = (("counter", "($6ab4).w"), ("p1_state", "($6cae).b"), ("p2_state", "($6d2e).b"),
          ("p1_lost", "($6cac).b"), ("p2_won", "($6d2d).b"), ("finished", "($6c83).b"),
          ("p1_cell", "($6cb0).w"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--state", required=True)
    ap.add_argument("--workdir", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--disk", default=collect.DEF_DISK)
    ap.add_argument("--tos", default=collect.DEF_TOS)
    a = ap.parse_args()
    disk = os.path.join(a.workdir, "disc.st")
    shutil.copyfile(a.disk, disk)
    log = os.path.join(a.workdir, "fall.log")
    h = collect.Hatari(disk=disk, tos=a.tos, logpath=log,
                       shotdir=os.path.join(a.workdir, "shots"))
    try:
        h.start()
        h.enter_match(cache=a.state, mode="challenge")
        h.wait_frames(10)
        mark = os.path.getsize(log)
        cmds = os.path.join(a.workdir, "pass.cmd")
        with open(cmds, "w") as f:
            f.write("e $%x\n" % PASS + "".join("e %s\n" % e for _, e in FIELDS))
        h.dbg_capture("b pc = $%x :trace :quiet :file %s" % (PASS, cmds))
        for pc in ENDS:
            end = os.path.join(a.workdir, "%x.cmd" % pc)
            with open(end, "w") as f:
                f.write("e $%x\ne ($6ab4).w\ne ($6c83).b\n" % pc)
            h.dbg_capture("b pc = $%x :trace :quiet :file %s" % (pc, end))
        h.wait_frames(10)
        cell = h.peek_word(0x6CB0)
        addr = 0x7616 + 8 * cell
        h.dbg_capture("w $%x 0 0" % addr)
        h.wait_frames(320)
        h.screen("after.bmp")
        h.dbg_capture("b all", timeout=30)
    finally:
        h.stop()
    text = open(log, "rb").read()[mark:].decode(errors="replace")
    vals = [int(v) for v in re.findall(r"#(\d+) \(dec\)", text)]
    print("poked $%x (cell %d)" % (addr, cell))
    i, prev, rows = 0, None, 0
    with open(a.out, "w") as out:
        while i + 2 < len(vals):
            if vals[i] in ENDS:
                rec = {"counter": vals[i + 1], "end_of": ENDS[vals[i]], "finished": vals[i + 2]}
                out.write(json.dumps(rec, separators=(",", ":")) + "\n")
                rows += 1
                i += 3
                continue
            if vals[i] != PASS or i + len(FIELDS) >= len(vals):
                i += 1
                continue
            rec = dict(zip((n for n, _ in FIELDS), vals[i + 1 : i + 1 + len(FIELDS)]))
            i += 1 + len(FIELDS)
            key = tuple(v for k, v in rec.items() if k != "counter")
            if key != prev:
                out.write(json.dumps(rec, separators=(",", ":")) + "\n")
                rows += 1
            prev = key
    print("%d changes" % rows)


if __name__ == "__main__":
    main()
