#!/usr/bin/env python3
"""One oracle trace per training stage, for `tracecheck --computed-opponent`
(game-modes-and-progression 5.2).

Each is a whole stage of a training session run by disc-oracle from the
training seed, from the first row of its match loop to three rows past the
exit, under random joystick input. The three come from three sessions, picked
for short stages that still show what training does (see
training_traces.provenance.md). Columns a replay does not read are dropped.

    python3 scripts/training_traces.py --seed seeds/match_training.seed \
        --oracle oracle/disc-oracle --out tests/fixtures

`--chain` writes instead the three stages of one session, training_chain1..3,
for the replay that carries each stage's state into the next. Its input stops
where stage 3 is set up, but for one press of fire with no direction, so that
both sides' serves there show what stage 2 left; stage 3 is cut after
CHAIN_LAST rows.

`--side` writes training_side1..2, a session whose stage 1 leaves player 1's
last side ($6ca8) to the right: the input stops after it, and stage 2 opens
with up and fire before any walk, which throws by that side.
"""
import argparse, json, os, random, subprocess, tempfile
from oracle_timing import LEGACY  # reports/main-loop-pacing.md section 7

# (stage from 0, seed of the input script)
STAGES = ((0, 2680), (1, 64), (2, 2680))
CHAIN = ((0, 4954), (1, 4954), (2, 4954))
CHAIN_QUIET = 372                   # released from here (stage 3 starts at 599)
CHAIN_FIRE = 414                    # fire alone, for eight frames
CHAIN_LAST = 110
SIDE = ((0, 5), (1, 5))
SIDE_QUIET = 343                    # released from here (stage 2 starts at 338)
SIDE_FIRE = (440, 500, 560)         # up and fire, for eight frames each
SIDE_LAST = 240
FRAMES = 2600
PLAN = 0x6DA0, 0x6E08
ROUTINES = {0xE30A: "Walk", 0xE37A: "Through", 0xE2AC: "Stroke", 0xE2B2: "Wait",
            0xE2B4: "Hold"}
POOL = (0, 0, 1, 2, 4, 8, 0x80, 0x81, 0x82, 0x84, 0x88, 0x80, 0x89, 0x85)


def script(seed, quiet=FRAMES):
    r = random.Random(seed)
    lines, f = [], 2
    while f < quiet:
        lines.append("j %d %02x 00" % (f, r.choice(POOL)))
        f += r.randint(3, 25)
    return "\n".join(lines) + "\n"


def stages(rows):
    """(first row, one past the last) of each match loop."""
    i = 0
    while i < len(rows):
        while i < len(rows) and not rows[i]["in_match"]:
            i += 1
        if i == len(rows):
            return
        j = i
        while j < len(rows) and rows[j]["in_match"]:
            j += 1
        yield i, min(j + 3, len(rows))
        i = j


def plan(mem):
    """`$6dac` (five steps), its cursor `$6dfc` and the watched disc `$6e00`."""
    def at(a, n):
        return int.from_bytes(mem[a - PLAN[0]:a - PLAN[0] + n], "big")
    steps = []
    for k in range(5):
        a = 0x6DAC + 8 * k
        routine, x, y = at(a, 4), at(a + 4, 2), at(a + 6, 2)
        if routine == 0:
            break
        name = ROUTINES[routine]
        if name in ("Walk", "Through"):
            steps.append({name: [x, y]})
        elif name == "Stroke":
            steps.append({name: x >> 8})
        elif name == "Hold":
            steps.append({name: [x >> 8, y]})
        else:
            steps.append(name)
    watched = at(0x6E00, 4)
    return {"plan": steps, "at": (at(0x6DFC, 4) - 0x6DAC) // 8,
            "watched": (watched - 0x6E3E) // 0x42 if watched else None}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", required=True)
    ap.add_argument("--oracle", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--chain", action="store_true")
    ap.add_argument("--side", action="store_true")
    a = ap.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        for stage, k in CHAIN if a.chain else SIDE if a.side else STAGES:
            sp, tp, pp = (os.path.join(tmp, n) for n in ("s", "t", "p"))
            with open(sp, "w") as f:
                if a.chain:
                    f.write(script(k, CHAIN_QUIET))
                    f.write("j %d 00 00\nj %d 80 00\nj %d 00 00\n"
                            % (CHAIN_QUIET, CHAIN_FIRE, CHAIN_FIRE + 8))
                elif a.side:
                    f.write(script(k, SIDE_QUIET))
                    f.write("j %d 00 00\n" % SIDE_QUIET)
                    for t in SIDE_FIRE:
                        f.write("j %d 81 00\nj %d 00 00\n" % (t, t + 8))
                else:
                    f.write(script(k))
            subprocess.run([a.oracle, *LEGACY, "--seed", a.seed, "--script", sp,
                            "--frames", str(FRAMES), "--permissive", "--trace", tp,
                            "--probe", "0x8198", hex(PLAN[0]), hex(PLAN[1]),
                            "--probe-out", pp], check=True,
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            rows = [json.loads(x) for x in open(tp)]
            first, end = list(stages(rows))[stage]
            name = os.path.join(a.out, "training_%s%d"
                                % ("chain" if a.chain else "side" if a.side
                                   else "stage", stage + 1))
            with open(name + ".ndjson", "w") as f:
                if a.chain and stage == 2:
                    end = first + CHAIN_LAST
                if a.side and stage == 1:
                    end = first + SIDE_LAST
                for r in rows[first:end]:
                    del r["state_sha256"]
                    for d in r["disc"]:
                        del d["sx"], d["sy"]
                    f.write(json.dumps(r, separators=(",", ":")) + "\n")
            if rows[first]["latch_id"]:
                for line in open(pp):
                    p = json.loads(line)
                    if p["frame"] == rows[first]["frame"]:
                        break
                mem = p["mem"]
                mem = bytes.fromhex(mem) if isinstance(mem, str) else bytes(mem)
                side = dict(source="$6dac, $6dfc and $6e00 probed at this "
                                   "trace's first row", **plan(mem))
                with open(name + ".ai.json", "w") as f:
                    json.dump(side, f, indent=1)
                    f.write("\n")


if __name__ == "__main__":
    main()
