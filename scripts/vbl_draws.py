#!/usr/bin/env python3
"""Where a VBL lands inside an update pass of an ST-timing recording.

A trace samples memory at the VBL, and `$6ab5`, the generator's stride, is the
low byte of the counter that VBL adds one to.  When it falls between two draws
of a pass, the row shows the generator part way, and the draws after it use the
next stride.  Where it falls is CPU time, which a replay does not have, so this
records it: for each such pass, the draws of `$d2cc` before the VBL.  The
counts come from probing the oracle's run, not from the generator's values.

A draw of the blind throw's spin is three instructions (`$da0e` load, `$da12
add.b $6ab5`, `$da16` store).  A VBL between the add and the store leaves that
draw its old stride while the sample holds the value from before it: the probes
at `$da12` and `$da16` then read different counters, and the entry says `mid`.

    python3 scripts/vbl_draws.py --seed seeds/match_training.seed \\
        --out tests/fixtures training training_chain
    python3 scripts/vbl_draws.py --seed seeds/match_challenge.seed \\
        --out tests/fixtures match_whole_st_spin:18:2:530

NAME is a recipe of scripts/st_record.py, or `FILE:OPPONENT:INPUT_SEED:ROWS`
(`:first` added: `--first-match`) for a whole match by scripts/match_whole.py,
whose trace is written too.  A trace
with such a pass gets `<trace>.vbl.json`: `[{"row": the trace row the pass is
counted in, from 0, "pass": its number in that iteration, "draws": before the
VBL}]`, with `"mid": true` when the VBL falls inside the next draw, after its
add.  The recipe's rows must equal the committed trace's.
"""
import argparse, json, os, pathlib, subprocess, sys, tempfile

SCRIPTS = pathlib.Path(__file__).resolve().parent
ENTRY = 0xD2CC
AI_DRAWS = 0xD07E, 0xD2FE, 0xDA12, 0xDF90      # the AI's `add.b $6ab5`
GATE_DRAWS = 0x9D28,                           # the bonus gate's first
STORE = 0xDA16                                 # the blind spin's `move.b D1,$6c5d`
# The columns of a row that say which oracle run it came from.
KEY = "frame", "vbl_6ab4", "rng_6c5d"


def wrapper(args):
    """Stand in for the oracle: the run as asked, then again with the probes."""
    real, into = os.environ["VBL_ORACLE"], pathlib.Path(os.environ["VBL_DIR"])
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
        for pc in (ENTRY, *AI_DRAWS, STORE, *GATE_DRAWS):
            own += ["--probe", hex(pc), "0x6ab4", "0x6ab6"]
        n = len(list(into.glob("*.trace")))
        subprocess.run([real, *own, "--trace", into / f"{n}.trace",
                        "--probe-out", into / f"{n}.probe"], capture_output=True)
    sys.exit(code)


def read(path):
    out = []
    for line in open(path):
        try:
            out.append(json.loads(line))
        except json.JSONDecodeError:        # a run that stopped mid-write
            break
    return out


def calls(path):
    """The `$d2cc` calls in order: (`$6ab4` at entry, the words its draws read,
    then those of the bonus gate that follows, and the numbers of the draws the
    counter moved inside, between the add and the store)."""
    out = []
    for r in read(path):
        mem = r["mem"]
        mem = bytes.fromhex(mem) if isinstance(mem, str) else bytes(mem)
        word = int.from_bytes(mem[:2], "big")
        if r["pc"] == ENTRY:
            out.append((word, [], [], set()))
        elif out and r["pc"] == STORE:
            if word != out[-1][1][-1]:
                out[-1][3].add(len(out[-1][1]) - 1)
        elif out:
            out[-1][1 if r["pc"] in AI_DRAWS else 2].append(word)
    return out


def straddled(rows, run):
    """The passes of `rows` a VBL falls inside, before a draw."""
    found = []
    opens = [(n, r["vbl_6ab4"]) for n, r in enumerate(rows) if r["outer"]]
    for (n, vbl), until in zip(opens, [v for _, v in opens[1:]] + [None]):
        # A run's last iteration has no next one to bound it.
        mine = [c for c in run
                if vbl <= c[0] < (until if until is not None else vbl + 2)]
        for k, (entry, draws, gate, mids) in enumerate(mine):
            if mids or any(w != vbl for w in [entry, *draws, *gate]):
                if mids or any(w != vbl for c in mine[k:] for w in c[1] + c[2]):
                    before = sum(w == vbl for w in draws)
                    # The draw the VBL is inside read the old counter too.
                    mid = before - 1 in mids
                    found.append({"row": n, "pass": k, "draws": before - mid,
                                  **({"mid": True} if mid else {})})
                break
    return found


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--seed", required=True)
    ap.add_argument("--oracle", default=str(SCRIPTS.parent / "oracle" / "disc-oracle"))
    ap.add_argument("--out", type=pathlib.Path, required=True)
    ap.add_argument("names", nargs="+")
    a = ap.parse_args()
    for name in a.names:
        with tempfile.TemporaryDirectory() as tmp:
            made, runs = pathlib.Path(tmp, "made"), pathlib.Path(tmp, "runs")
            made.mkdir()
            runs.mkdir()
            env = dict(os.environ, VBL_ORACLE=os.path.abspath(a.oracle),
                       VBL_DIR=str(runs))
            common = ["--seed", a.seed, "--oracle", os.path.abspath(__file__),
                      "--out", str(made)]
            if ":" in name:
                file, opponent, input_seed, keep, *first = name.split(":")
                cmd = [SCRIPTS / "match_whole.py", *common, "--timing", "st",
                       "--opponent", opponent, "--input-seed", input_seed,
                       "--rows", keep, "--name", file,
                       *(["--first-match"] if first == ["first"] else [])]
            else:
                cmd = [SCRIPTS / "st_record.py", *common, name]
            subprocess.run([sys.executable, *cmd], env=env, check=True,
                           stdout=subprocess.DEVNULL)
            probed = [([tuple(r.get(k) for k in KEY) for r in read(t)], t)
                      for t in runs.glob("*.trace")]
            for trace in sorted(made.glob("*.ndjson")):
                rows = read(trace)
                committed = a.out / trace.name
                if ":" in name:
                    committed.write_text(trace.read_text())
                elif committed.exists() and read(committed) != rows:
                    sys.exit(f"{committed}: this run differs from the committed trace")
                first = tuple(rows[0].get(k) for k in KEY)
                keys = [tuple(r.get(k) for k in KEY) for r in rows]
                run = next(((t, seen.index(first)) for seen, t in probed
                            if first in seen and keys ==
                            seen[seen.index(first):seen.index(first) + len(keys)]), None)
                if run is None:
                    continue    # a recording of several runs: none seen whole
                full, at = run
                # On the whole run's rows, so that the trace's last iteration
                # is bounded by the one after it.
                found = [dict(f, row=f["row"] - at)
                         for f in straddled(read(full), calls(full.with_suffix(".probe")))
                         if at <= f["row"] < at + len(rows)]
                side = a.out / f"{trace.stem}.vbl.json"
                if found:
                    side.write_text(json.dumps(found, separators=(",", ":")) + "\n")
                    print(f"{side.name}: {found}")
                else:
                    side.unlink(missing_ok=True)


if __name__ == "__main__":
    if "VBL_DIR" in os.environ and "--trace" in sys.argv:
        wrapper(sys.argv[1:])
    main()
