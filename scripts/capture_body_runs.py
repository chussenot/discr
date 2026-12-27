#!/usr/bin/env python3
"""Record which routine draws each player, and its counter, over runs in
which a player is struck walking or falls.

The runs are those of the replayable traces: fall_p1/fall_p2
(tests/fixtures/fall.provenance.md), every run of depth_probes.py and
edge_probes.py that leaves the standing hook, and two of its own
(body_struck_p1/p2), whose traces it writes. The oracle is run again with a
probe at $9700, and the trace it writes must be the committed one. One record
per main-loop iteration:

  bodies  [hook, counter] of each player: $6cce/$6cd2 and $6d4e/$6d52

    python3 scripts/capture_body_runs.py            # regenerate
    python3 scripts/capture_body_runs.py --check    # compare, write nothing
"""
import argparse, json, os, subprocess, sys, tempfile

sys.dont_write_bytecode = True
import capture_frames as cf
import capture_effect_frames as fx
import capture_effect_runs as runs
import depth_probes
import edge_probes
import oracle_timing  # reports/main-loop-pacing.md section 7

FIXTURES = os.path.join(cf.ROOT, "tests", "fixtures")

# What each long at $6cce/$6d4e draws.
HOOKS = {
    0x12D30: "stand", 0x14072: "stand",
    0x130DA: "silhouette", 0x141F6: "silhouette",
    0x1334A: "behind", 0x14324: "behind",
    0x138E4: "front", 0x1455C: "front",
}
# What the trace fixtures drop.
DROP = depth_probes.DROP

# fall.provenance.md.
BOTH = [(0x6DA0, "00"), (0x6DA1, "00"), (0x6E3C, "7fff")]
FALLS = {
    "fall_p1": BOTH + [(0x6E3E, "0060"), (0x6E42, "0002"), (0x6E44, "0000"),
                       (0x6E48, "fffd"), (0x6E4F, "00"), (0x6D8A, "0001"),
                       (0x6D8C, "0004"), (0x6D0C, "0000"), (0x6D0A, "0000"),
                       (0x7650, "0001")],
    "fall_p2": BOTH + [(0x6E3E, "0032"), (0x6E42, "004e"), (0x6E4F, "ff"),
                       (0x6D8A, "0000"), (0x6D8C, "0003"), (0x6D0C, "0001"),
                       (0x6D0A, "0001"), (0x75C8, "0001")],
}
# A disc put in the way of a player who walks: (pokes, script, frames). Player
# 2 is running a smash in the seed.
STRUCK = {
    "body_struck_p1": (fx.clean() + fx.IDLE + fx.LEDGER
                       + fx.disc(0, 89, 81, 46, kind=-2),
                       [(1, 0x04, 0)], 40),
    "body_struck_p2": (fx.clean() + fx.IDLE + fx.LEDGER
                       + fx.disc(0, 68, 90, 48, kind=1, owner=0xFF),
                       [], 30),
}


def programmes():
    """name: (pokes, script of (frame, joy1, joy0), frames)."""
    out = {}
    for name, pokes in FALLS.items():
        out[name] = (pokes, [], 700)
    for module in (depth_probes, edge_probes):
        for name, r in module.RUNS.items():
            out[name] = (module.pokes(r), r["script"], r["frames"])
    out.update(STRUCK)
    return out


def apply(ram, pokes):
    for poke in pokes:
        if poke[0] == "copy":
            _, to, source, size = poke
            ram[to:to + size] = ram[source:source + size]
        else:
            data = bytes.fromhex(poke[1])
            ram[poke[0]:poke[0] + len(data)] = data


def record(oracle, base, name, pokes, script, frames, tmp, timing):
    with open(base, "rb") as f:
        ram = bytearray(f.read())
    with open(base + ".json") as f:
        meta = json.load(f)
    apply(ram, pokes)
    seed = os.path.join(tmp, name + ".seed")
    with open(seed, "wb") as f:
        f.write(ram)
    with open(seed + ".json", "w") as f:
        json.dump(dict(meta, sha256=cf.sha(ram), ram=seed), f)
    path = os.path.join(tmp, name + ".script")
    with open(path, "w") as f:
        f.write("".join("j %d %02x %02x\n" % line for line in script))
    out, traced = (os.path.join(tmp, name + e) for e in (".probe", ".trace"))
    done = subprocess.run(
        [oracle, *oracle_timing.flags(timing), "--seed", seed, "--script", path, "--frames", str(frames),
         "--trace", traced, "--probe-out", out, "--probe", hex(cf.PRESENT_PC),
         hex(fx.PLAYERS[0]), hex(fx.PLAYERS[1])],
        stderr=subprocess.PIPE, text=True)
    # A fall ends the match, and the oracle stops at the floppy access.
    if done.returncode and "ff8606" not in done.stderr:
        sys.exit("capture_body_runs: %s: %s" % (name, done.stderr))
    records = []
    with open(out) as f:
        for line in f:
            r = json.loads(line)
            m = bytes.fromhex(r["mem"])
            bodies = [[HOOKS[fx.long(m, 0, at)], fx.signed(fx.words(m, 0, at + 4)[0])]
                      for at in (0x6CCE - 0x6CA0, 0x6D4E - 0x6CA0)]
            records.append({"run": name, "frame": r["frame"],
                            "bodies": bodies})
    with open(traced) as f:
        rows = []
        for line in f:
            d = json.loads(line)
            for k in DROP:
                d.pop(k, None)
            for disc in d["disc"]:
                disc.pop("sx", None)
                disc.pop("sy", None)
            rows.append(json.dumps(d, separators=(",", ":")) + "\n")
    return records, "".join(rows).encode()


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", default=os.environ.get(
        "DISCR_SEED", os.path.join(cf.ROOT, "seeds", "match_challenge.seed")))
    ap.add_argument("--oracle",
                    default=os.path.join(cf.ROOT, "oracle", "disc-oracle"))
    ap.add_argument("--out")
    oracle_timing.add_argument(ap)
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    suffix = "_st" if a.timing == "st" else ""
    a.out = a.out or os.path.join(FIXTURES, "body_runs%s.ndjson" % suffix)
    for path in (a.seed, a.oracle):
        if not os.path.exists(path):
            sys.exit("capture_body_runs: missing %s" % path)
    records, stale = [], []
    with tempfile.TemporaryDirectory() as tmp:
        for name, (pokes, script, frames) in programmes().items():
            got, rows = record(os.path.abspath(a.oracle),
                               os.path.abspath(a.seed), name, pokes, script,
                               frames, tmp, a.timing)
            if all(b[0] == "stand" for r in got for b in r["bodies"]):
                assert name not in STRUCK, name
                continue
            records += got
            path = os.path.join(FIXTURES, name + suffix + ".ndjson")
            if name in STRUCK and not a.check:
                with open(path, "wb") as f:
                    f.write(rows)
            with open(path, "rb") as f:
                if not runs.same_run(f.read(), rows):
                    stale.append(name)
    if stale:
        sys.exit("capture_body_runs: the oracle no longer writes %s"
                 % ", ".join(stale))
    text = "".join(json.dumps(r, separators=(",", ":")) + "\n"
                   for r in records)
    if a.check:
        with open(a.out) as f:
            if f.read() != text:
                sys.exit("capture_body_runs: %s differs" % a.out)
    else:
        with open(a.out, "w") as f:
            f.write(text)
    names = sorted({r["run"] for r in records})
    print("capture_body_runs: %s: %d records, %d bytes: %s"
          % (a.out, len(records), len(text), " ".join(names)))


if __name__ == "__main__":
    main()
