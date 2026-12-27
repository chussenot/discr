#!/usr/bin/env python3
"""Record the three held powers no recorded match covered -- tile breaker,
shield and long reach -- claimed and used in play (bd discr-1e1.2.4.11).

Each run is a copy of the kept seed with one byte changed, the game's generator
$6c5d, so that the bonus roll comes out as the wanted power.  The tile
breaker's run has a second patch: its own effect is on indestructible tiles
(7 hit points), which this opponent's floor has none of, so one cell of player
1's floor (bank entry 22, near cell 6) is given 7. player 1 is driven
by the oracle's autopilot (cell, period, first frame) and player 2 by the game.
The values were found by searching $6c5d and the autopilot's cell and period.
Columns tracecheck does not read are dropped.  --seeds keeps the poked seeds.

    python3 scripts/power_runs.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --seeds seeds/powers --out tests/fixtures
"""
import argparse, hashlib, json, os, subprocess
from oracle_timing import LEGACY, ST  # reports/main-loop-pacing.md section 7

# name: ($6c5d, {address: word}, autopilot cell, period, first frame, frames)
RUNS = {
    "power_breaker": (3, {0x7648: 7}, 11, 4, 10, 201),
    "power_shield": (34, {}, 13, 4, 10, 401),
    "power_reach": (2, {}, 11, 4, 10, 201),
}
# Under ST timing the generator is drawn a different number of times before
# the roll: the values were searched again (bd discr-1e1.1.2.19).  The breaker
# and the long reach still come out of the legacy ones.
ST_RUNS = dict(RUNS, power_shield=(176, {}, 11, 4, 10, 401))
DROP = ("state_sha256",)


def seed_for(base_path, name, seeds, runs):
    """Write the poked copy of the seed and its .json; return its path."""
    ram = bytearray(open(base_path, "rb").read())
    ram[0x6C5D] = runs[name][0]
    for addr, word in runs[name][1].items():
        ram[addr : addr + 2] = word.to_bytes(2, "big")
    meta = json.load(open(base_path + ".json"))
    os.makedirs(seeds, exist_ok=True)
    path = os.path.abspath(os.path.join(seeds, name + ".seed"))
    with open(path, "wb") as f:
        f.write(ram)
    meta.update(sha256=hashlib.sha256(ram).hexdigest(), ram=os.path.basename(path))
    with open(path + ".json", "w") as f:
        json.dump(meta, f)
    return path


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    for a in ("--seed", "--oracle", "--seeds", "--out"):
        ap.add_argument(a, required=True)
    args = ap.parse_args()
    runs = ST_RUNS if LEGACY == ST else RUNS
    for name, (_, _, cell, period, first, frames) in runs.items():
        seed = seed_for(args.seed, name, args.seeds, runs)
        out = os.path.join(args.out, name + ".ndjson")
        subprocess.run([args.oracle, *LEGACY, "--seed", seed, "--autopilot", str(cell), str(period),
                        str(first), "--frames", str(frames), "--trace", out],
                       check=True, capture_output=True)
        rows = []
        for line in open(out):
            d = json.loads(line)
            for k in DROP:
                d.pop(k, None)
            for disc in d["disc"]:
                disc.pop("sx", None)
                disc.pop("sy", None)
            rows.append(json.dumps(d, separators=(",", ":")) + "\n")
        with open(out, "w") as f:
            f.write("".join(rows))
        sha = hashlib.sha256(open(seed, "rb").read()).hexdigest()
        print("%s: %d rows, sha256 %s, seed %s" % (
            name, len(rows), hashlib.sha256(open(out, "rb").read()).hexdigest(), sha))


if __name__ == "__main__":
    main()
