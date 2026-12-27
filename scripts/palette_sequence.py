#!/usr/bin/env python3
"""Record the sources of the palette at every frame of two oracle runs.

At each $9700 hit: the table at $156fc and RAM $6c4a..$6c55 ($6c4a match flag,
$6c4c/$6c4d fades, $6c4e fade target, $6c52 counter, $6c54 court colour 15).
The fixture holds each distinct value with the frames that had it. The runs go
as far as the oracle does: it stops at the first disk access.

    python3 scripts/palette_sequence.py            # regenerate the fixture
    python3 scripts/palette_sequence.py --check    # compare, write nothing
"""
import argparse, json, os, subprocess, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import capture_frames as cf
from oracle_timing import LEGACY  # reports/main-loop-pacing.md section 7

FRAMES = 3000


def run(oracle, seed, name, tmp):
    script = os.path.join(tmp, name + ".txt")
    with open(script, "w") as f:
        f.write("".join(line + "\n" for line in cf.SCRIPTS[name]))
    out = os.path.join(tmp, name + ".probe")
    done = subprocess.run(
        [oracle, *LEGACY, "--seed", seed, "--script", script, "--frames", str(FRAMES),
         "--trace", os.devnull, "--probe-out", out,
         "--probe", "0x9700", "0x156fc", "0x1571c",
         "--probe", "0x9700", "0x6c4a", "0x6c56"],
        stderr=subprocess.DEVNULL)
    seen, table = {}, None
    with open(out) as f:
        for line in f:
            r = json.loads(line)
            if r["lo"] == 0x156FC:
                table = r["mem"]
                continue
            key = (table, r["mem"])
            first, _, count = seen.get(key, (r["frame"], 0, 0))
            seen[key] = (first, r["frame"], count + 1)
    if not seen:
        sys.exit("palette_sequence: %s recorded nothing (exit %d)"
                 % (name, done.returncode))
    return [{"run": name, "table_156fc": t, "flags_6c4a": m,
             "first_frame": a, "last_frame": b, "frames": n}
            for (t, m), (a, b, n) in seen.items()]


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", default=os.environ.get(
        "DISCR_SEED", os.path.join(cf.ROOT, "seeds", "match_challenge.seed")))
    ap.add_argument("--oracle",
                    default=os.path.join(cf.ROOT, "oracle", "disc-oracle"))
    ap.add_argument("--out", default=os.path.join(
        cf.ROOT, "tests", "fixtures", "palette_sequence.ndjson"))
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        records = [r for name in cf.SCRIPTS for r in
                   run(os.path.abspath(a.oracle), os.path.abspath(a.seed), name,
                       tmp)]
    text = "".join(json.dumps(r, separators=(",", ":")) + "\n" for r in records)
    if a.check:
        with open(a.out) as f:
            if f.read() != text:
                sys.exit("palette_sequence: %s differs" % a.out)
        print("palette_sequence: identical to %s" % a.out)
        return
    with open(a.out, "w") as f:
        f.write(text)
    print(text, end="")


if __name__ == "__main__":
    main()
