#!/usr/bin/env python3
"""The barrier on Hatari (bd discr-1e1.2.4.12): the two idle runs of
barrier_match.ndjson (`$6c5d` patched to 31) and barrier_window.ndjson (the
seed as it is) replayed pass by pass on Hatari, and the barrier's own words
compared at every pass, its picture cursor `$6e18` included.  See
scripts/hatari_replay.py.

Then the drawing: the frame complete at `$9700` (the buffer in `$6aac`) when
the barrier's life reads each value of LIVES, early in barrier_match, on both
emulators.

    cp tmp/match_challenge.sav "$W"/
    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/barrier_hatari.py \
        --state "$W"/match_challenge.sav --work "$W" \
        --disk DISK --tos TOS --out tests/fixtures/barrier_hatari.ndjson
"""
import hashlib, json, os, subprocess, time

import hatari_replay as hr
from oracle_timing import LEGACY  # reports/main-loop-pacing.md section 7

# run: (patches to the seed, frames)
RUNS = {"barrier_match": ([(0x6C5D, 31)], 200), "barrier_window": ([], 600)}


def seed_for(base, name, patches, work):
    if not patches:
        return base
    with open(base, "rb") as f:
        ram = bytearray(f.read())
    for at, value in patches:
        ram[at] = value
    path = os.path.join(work, name + ".seed")
    with open(path, "wb") as f:
        f.write(ram)
    with open(base + ".json") as f:
        meta = json.load(f)
    meta["sha256"], meta["ram"] = hashlib.sha256(ram).hexdigest(), path
    with open(path + ".json", "w") as f:
        json.dump(meta, f)
    return path


def barrier(mem):
    """`$6e17`, the picture cursor `$6e18`, x `$6e36` and life `$6e38`."""
    at = lambda a: a - hr.LO
    return [mem[at(0x6E17)], int.from_bytes(mem[at(0x6E18):at(0x6E1C)], "big"),
            hr.u16(mem, 0x6E36), hr.u16(mem, 0x6E38)]

# Lives of the barrier in barrier_match at which the pictures are compared.
LIVES = (245, 231)
FRAME = 0x9700


def shown(ram, base):
    """The complete frame at $9700; `ram` starts at address `base`."""
    at = int.from_bytes(ram[0x6AAC - base:0x6AB0 - base], "big") - base
    return ram[at:at + 32000]


def oracle_picture(exe, seed, life, work):
    probe = os.path.join(work, "frames.probe")
    subprocess.run([exe, *LEGACY, "--seed", seed, "--frames", "140", "--permissive",
                    "--probe", hex(FRAME), "0x6a00", "0x80000", "--probe-out", probe],
                   check=True, capture_output=True)
    with open(probe) as f:
        for line in f:
            mem = bytes.fromhex(json.loads(line)["mem"])
            if int.from_bytes(mem[0x6E38 - 0x6A00:0x6E3A - 0x6A00], "big") == life:
                os.unlink(probe)
                return shown(mem, 0x6A00)
    raise SystemExit("the oracle never drew with life %d" % life)


def hatari_picture(replayer, seed, life):
    """The seed given to Hatari as hatari_replay does, then left to run: the
    match is idle, and nothing differs before the picture wanted."""
    h = replayer.h
    path = os.path.join(replayer.work, "picture%d.ram" % life)
    if os.path.exists(path):
        os.unlink(path)
    cmds = replayer.cmdfile("picture%d.cmd" % life, ["savebin %s $0 $80000" % path])
    h.fast_forward(False)
    h.stateload(replayer.state)
    h.wait_frames(2)
    with open(seed + ".json") as f:
        regs = json.load(f)["registers"]
    inject = ["l %s $0" % os.path.abspath(seed)]
    for name in (["D%d" % i for i in range(8)] + ["A%d" % i for i in range(8)]
                 + ["USP", "ISP", "SR"]):
        inject.append("r %s=$%x" % (name.lower(), regs[name]))
    inject.append("b pc = $%x && ($6e38).w = %d :once :trace :quiet :file %s"
                  % (FRAME, life, cmds))
    inject = replayer.cmdfile("picture%d_inject.cmd" % life, inject)
    h.dbg_capture("b pc = $8198 :once :trace :quiet :file %s" % inject, timeout=30)
    h.fast_forward(True)
    deadline = time.time() + 120
    while not (os.path.exists(path) and os.path.getsize(path) == 0x80000):
        if not h.alive() or time.time() > deadline:
            raise SystemExit("Hatari never drew with life %d; see %s" % (life, replayer.log))
        time.sleep(0.05)
    h.fast_forward(False)
    with open(path, "rb") as f:
        ram = f.read()
    os.unlink(path)
    h.dbg_capture("b all", timeout=30)
    return shown(ram, 0)


def main():
    a = hr.arguments(__doc__).parse_args()
    os.makedirs(a.work, exist_ok=True)
    with hr.Replayer(a.work, a.state, a.disk, a.tos) as replayer, open(a.out, "w") as out:
        for name, (patches, frames) in RUNS.items():
            if a.names and name not in a.names:
                continue
            seed = seed_for(a.seed, name, patches, a.work)
            rows, passes, hats = hr.both(replayer, a, name, seed, "", frames, out,
                                         keep=range(0))
            for mode, hat in hats.items():
                out_of_step = [k for k, ((_, o), h) in enumerate(zip(passes, hat))
                               if barrier(o) != barrier(h)]
                hr.write(out, {"run": name, "mode": mode, "passes": len(hat),
                               "barrier_differs": len(out_of_step),
                               "differs_at": out_of_step[:8]})
            if name == "barrier_match":
                for life in LIVES:
                    want = oracle_picture(a.oracle, seed, life, a.work)
                    got = hatari_picture(replayer, seed, life)
                    hr.write(out, {"run": name, "picture_at_life": life,
                                   "oracle": hashlib.sha256(want).hexdigest(),
                                   "hatari": hashlib.sha256(got).hexdigest(),
                                   "bytes_differ": sum(x != y for x, y in zip(want, got))})
            # Every pass of the last mode at which the barrier's state or
            # picture changed.
            last = None
            for k, ((frame, o), h) in enumerate(zip(passes, hats["synced"])):
                now = barrier(h)
                if now != last and (now[0] or (last and last[0])):
                    row = {"run": name, "pass": k, "frame": frame, "barrier": now}
                    if barrier(o) != now:
                        row["oracle"] = barrier(o)
                    hr.write(out, row)
                last = now


if __name__ == "__main__":
    main()
