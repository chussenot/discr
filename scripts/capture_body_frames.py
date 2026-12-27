#!/usr/bin/env python3
"""Record the original's frames of a player struck walking and of a faller.

Like capture_effect_frames.py, whose records and pictures these are, from
poked seeds that redraw the court; nothing in the program is patched. Each
record gets `bodies`: [hook, counter] of each player as the draw of that
iteration found them ($9d9c), before it stepped them.

    python3 scripts/capture_body_frames.py            # regenerate
    python3 scripts/capture_body_frames.py --check    # compare, write nothing
"""
import argparse, json, os, subprocess, sys, tempfile

sys.dont_write_bytecode = True
import capture_frames as cf
import capture_effect_frames as fx
import capture_body_runs as bodies
import depth_probes
import edge_probes
from capture_tile_frames import poked
from oracle_timing import LEGACY  # reports/main-loop-pacing.md section 7

DRAW_PC = 0x9D9C
# The frames stop before the fall's sequence does, and the match with it.
FALL = [4, 6, 8, 12, 16, 20, 24, 28]


def run_of(module, name, wanted):
    r = module.RUNS[name]
    return module.pokes(r), r["script"], wanted


def programmes():
    """name: (pokes, script of (frame, joy1, joy0), frames recorded)."""
    struck = bodies.STRUCK
    return {
        "struck_p1": (struck["body_struck_p1"][0],
                      struck["body_struck_p1"][1], [12, 13, 14, 15, 16, 17, 18]),
        "struck_p2": (struck["body_struck_p2"][0],
                      struck["body_struck_p2"][1],
                      [4, 5, 6, 7, 8, 9, 10, 11]),
        # The floor taken away under a player who stands: rows both sides of
        # the court, each with its own routine.
        "fall_p1_near": (fx.clean() + fx.IDLE + [(0x6CA6, "000a")]
                         + fx.no_tile(0x7616, 3), [], FALL),
        "fall_p1_far": (fx.clean() + fx.IDLE + fx.no_tile(0x7616, 7), [],
                        FALL),
        "fall_p2_near": (fx.clean() + fx.IDLE + fx.no_tile(0x7596, 6), [],
                         [at + 6 for at in FALL]),
        "fall_p2_far": (fx.clean() + fx.IDLE + [(0x6D26, "0046")]
                        + fx.no_tile(0x7596, 2), [], [at + 6 for at in FALL]),
        # Stumbles into a two-tile gap.
        "gap_p1": run_of(edge_probes, "gap_fall_left_p1",
                         list(range(46, 80, 5))),
        "gap_p2": run_of(edge_probes, "gap_fall_left_p2",
                         list(range(46, 80, 5))),
    }


def before_draws(oracle, seed, script, frames, tmp):
    """[hook, counter] of each player as each iteration's draw found them, by
    the video frame the iteration is presented in."""
    out = os.path.join(tmp, "draws.probe")
    cmd = [oracle, *LEGACY, "--seed", seed, "--script", script, "--frames", str(frames),
           "--trace", os.devnull, "--probe-out", out]
    for pc in (DRAW_PC, cf.PRESENT_PC):
        cmd += ["--probe", hex(pc), hex(fx.PLAYERS[0]), hex(fx.PLAYERS[1])]
    subprocess.run(cmd, stderr=subprocess.PIPE, check=True)
    by_frame, last = {}, None
    with open(out) as f:
        for line in f:
            r = json.loads(line)
            m = bytes.fromhex(r["mem"])
            if r["pc"] == DRAW_PC:
                last = [[bodies.HOOKS[fx.long(m, 0, at)],
                         fx.signed(fx.words(m, 0, at + 4)[0])]
                        for at in (0x6CCE - 0x6CA0, 0x6D4E - 0x6CA0)]
            else:
                by_frame[r["frame"]] = last
    return by_frame


def capture(oracle, seed, tmp):
    out = []
    for name, (pokes, script, wanted) in programmes().items():
        path, _ = poked(seed, pokes, tmp, name)
        sha = fx.redrawn(oracle, path, tmp)
        lines = ["j %d %02x %02x" % line for line in script]
        got, _, _ = fx.record_programme(oracle, path, name, lines, wanted, tmp)
        text = os.path.join(tmp, name + ".txt")
        found = before_draws(oracle, path, text, max(wanted) + 4, tmp)
        for record, index in got:
            record["seed_sha256"] = sha
            record["bodies"] = found[record["frame"]]
            out.append((record, index))
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", default=os.environ.get(
        "DISCR_SEED", os.path.join(cf.ROOT, "seeds", "match_challenge.seed")))
    ap.add_argument("--oracle",
                    default=os.path.join(cf.ROOT, "oracle", "disc-oracle"))
    ap.add_argument("--out", default=os.path.join(
        cf.ROOT, "tests", "fixtures", "body_frames.ndjson"))
    ap.add_argument("--dump", default=os.path.join(cf.ROOT, "tmp", "bodies"),
                    help="colour indices per frame record (never commit these)")
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    for path in (a.seed, a.oracle):
        if not os.path.exists(path):
            sys.exit("capture_body_frames: missing %s" % path)
    with tempfile.TemporaryDirectory() as tmp:
        frames = capture(os.path.abspath(a.oracle), os.path.abspath(a.seed),
                         tmp)
    os.makedirs(a.dump, exist_ok=True)
    for record, index in frames:
        with open(os.path.join(a.dump, record["name"] + ".idx"), "wb") as f:
            f.write(index)
    text = "".join(json.dumps(r, separators=(",", ":")) + "\n"
                   for r, _ in frames)
    if a.check:
        with open(a.out) as f:
            if f.read() != text:
                sys.exit("capture_body_frames: %s differs" % a.out)
    else:
        with open(a.out, "w") as f:
            f.write(text)
    print("capture_body_frames: %s: %d frames, %d bytes"
          % (a.out, len(frames), len(text)))


if __name__ == "__main__":
    main()
