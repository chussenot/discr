#!/usr/bin/env python3
"""How many draws the blind throw's loop ($da0e) makes before the VBL, where it
spins in ordinary play under the oracle's ST timing.

bd discr-1e1.1.1.17.  Challenge matches against opponent 18 from set-up, as
match_whole.py makes them, and the training recipe of st_record.py whose stage 3
spins.  For each `$d2cc` call whose loop only the VBL ended: where in the video
frame the routine began and the loop was first drawn, in cycles, and the loop's
draws in that frame.  A matches recipe is named by its input seed.

    python3 scripts/spins_in_play.py --seed seeds/match_challenge.seed \
        --training-seed seeds/match_training.seed \
        --out tests/fixtures/spins_in_play_st.ndjson
"""
import argparse, hashlib, json, os, pathlib, subprocess, sys, tempfile

SCRIPTS = pathlib.Path(__file__).resolve().parent
ENTRY, DRAW = 0xD2CC, 0xDA12        # the AI, and the loop's `add.b $6ab5`
FRAME = 160256
OPPONENT, INPUT_SEEDS, FRAMES = 18, range(1, 33), 1500
PROBES = ["--probe", hex(ENTRY), "0x6ab4", "0x6ab6",
          "--probe", hex(DRAW), "0x6ab4", "0x6ab6"]


def spins(path):
    """The calls of the probe file whose loop ran past 100 draws."""
    calls = []
    for line in open(path):
        try:
            r = json.loads(line)
        except json.JSONDecodeError:        # a run that stopped mid-write
            break
        mem = r["mem"]
        mem = bytes.fromhex(mem) if isinstance(mem, str) else bytes(mem)
        vbl = int.from_bytes(mem[:2], "big")
        if r["pc"] == ENTRY:
            calls.append({"vbl": vbl, "routine_at": r["cyc"] % FRAME,
                          "loop_at": None, "draws": 0})
        elif calls:
            c = calls[-1]
            if c["loop_at"] is None:
                c["loop_at"] = r["cyc"] % FRAME
            c["draws"] += vbl == c["vbl"]
    return [c for c in calls if c["draws"] > 100]


def wrapper(args):
    """Stand in for the oracle: the run as asked, then again with the probes."""
    real, into = os.environ["SPIN_ORACLE"], pathlib.Path(os.environ["SPIN_DIR"])
    code = subprocess.run([real, *args]).returncode
    if "--call" not in args:
        own, i = [], 0
        theirs = {"--probe": 3, "--probe-out": 1, "--trace": 1}
        while i < len(args):
            if args[i] in theirs:
                i += theirs[args[i]] + 1
                continue
            own.append(args[i])
            i += 1
        n = len(list(into.glob("*.probe")))
        subprocess.run([real, *own, *PROBES, "--trace", os.devnull,
                        "--probe-out", into / f"{n}.probe"], capture_output=True)
    sys.exit(code)


def main():
    from match_probes import from_setup
    from match_whole import script
    from oracle_timing import ST  # reports/main-loop-pacing.md section 7
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--seed", required=True)
    ap.add_argument("--training-seed", required=True)
    ap.add_argument("--oracle", default=str(SCRIPTS.parent / "oracle" / "disc-oracle"))
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    oracle = os.path.abspath(a.oracle)
    meta = json.load(open(a.seed + ".json"))
    ram, start_meta, extra = from_setup(open(a.seed, "rb").read(), meta, OPPONENT, True)
    rows = []
    with tempfile.TemporaryDirectory() as tmp:
        tmp = pathlib.Path(tmp)
        seed, sc, probe = tmp / "m.seed", tmp / "s", tmp / "p"
        seed.write_bytes(ram)
        pathlib.Path(f"{seed}.json").write_text(
            json.dumps(dict(start_meta, sha256=hashlib.sha256(ram).hexdigest())))
        for n in INPUT_SEEDS:
            sc.write_text(script(n))
            subprocess.run([oracle, *ST, *extra, "--seed", seed, "--script", sc,
                            "--permissive", "--frames", str(FRAMES), "--trace",
                            os.devnull, "--probe-out", probe, *PROBES],
                           check=True, capture_output=True)
            rows += [dict(recipe="opponent %d, input seed %d" % (OPPONENT, n), **c)
                     for c in spins(probe)]
        runs, made = tmp / "runs", tmp / "made"
        runs.mkdir()
        made.mkdir()
        env = dict(os.environ, SPIN_ORACLE=oracle, SPIN_DIR=str(runs))
        subprocess.run([sys.executable, SCRIPTS / "st_record.py", "--seed",
                        a.training_seed, "--oracle", os.path.abspath(__file__),
                        "--out", made, "training"],
                       env=env, check=True, stdout=subprocess.DEVNULL)
        seen = []
        for path in sorted(runs.glob("*.probe")):
            for c in spins(path):
                if c not in seen:           # a chain replays its first stages
                    seen.append(c)
        rows += [dict(recipe="st_record.py training", **c) for c in seen]
    with open(a.out, "w") as f:
        for r in rows:
            f.write(json.dumps(r, separators=(",", ":")) + "\n")
            print(r)


if __name__ == "__main__":
    if "SPIN_DIR" in os.environ and "--trace" in sys.argv:
        wrapper(sys.argv[1:])
    main()
