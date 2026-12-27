#!/usr/bin/env python3
"""One whole challenge match from its set-up to its exit, for the replay from
`GameState::new_match` (crates/disc-tools/src/computed.rs): the seed resumed at
match set-up as in match_probes.py, random joystick input from the entrance on,
rows from set-up's own frame to three past the one that stops the clock.
Columns no replay reads are dropped. `match_whole.progression.json` holds `$6c5d`
and `$6ab4` as `$11782`, progression, finds them.

`--input-seed N --rows N --name X` writes the first N rows of another input seed's
match to `X.ndjson`, with no progression file (`match_walk`: 10, 230;
`match_report`: 376, 258, a joystick report landing in the dispatcher).
`--first-match` clears both fighters' stored cells, as a boot leaves them.
`--opponent` picks another computer player than 15 (`match_spin_st`: 18).

Under ST timing set-up is entered as the game enters it
(`match_probes.from_setup`) and, in a whole match, the stick is centred from the
frame the loop is left, so that the wipe has no report in it.

    python3 scripts/match_whole.py --seed seeds/match_challenge.seed \
        --oracle oracle/disc-oracle --out tests/fixtures
"""
import argparse, hashlib, json, os, random, subprocess, tempfile

from match_probes import Ram, from_setup
import oracle_timing  # reports/main-loop-pacing.md section 7

OPPONENT = 15
SCRIPT_SEED = 19                # the shortest of seeds 1..24
FRAMES = 4000
PROGRESSION = 0x11782
POOL = (0, 0, 1, 2, 4, 8, 0x80, 0x81, 0x82, 0x84, 0x88, 0x80, 0x89, 0x85)


def script(seed):
    r = random.Random(seed)
    lines, f = [], 40
    while f < 6000:
        lines.append("j %d %02x 00" % (f, r.choice(POOL)))
        f += r.randint(3, 25)
    return "\n".join(lines) + "\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", required=True)
    ap.add_argument("--oracle", default="./oracle/disc-oracle")
    ap.add_argument("--out", default="tests/fixtures")
    ap.add_argument("--input-seed", type=int, default=SCRIPT_SEED)
    ap.add_argument("--rows", type=int, help="keep the first ROWS rows only")
    ap.add_argument("--name", default="match_whole")
    ap.add_argument("--opponent", type=int, default=OPPONENT)
    ap.add_argument("--first-match", action="store_true",
                    help="enter set-up as the first match after a boot does: "
                         "no cell stored for either fighter ($6cb0, $6d30)")
    oracle_timing.add_argument(ap)
    a = ap.parse_args()
    meta = json.load(open(a.seed + ".json"))
    ram, meta, extra = from_setup(open(a.seed, "rb").read(), meta, a.opponent,
                                  a.timing == "st")
    if a.first_match:       # setup_state_hatari.provenance.md
        m = Ram(ram)
        m.pw(0x6CB0, 0)
        m.pw(0x6D30, 0)
        ram = bytes(m.m)
    with tempfile.TemporaryDirectory() as tmp:
        seed, sc, tr, pr = (os.path.join(tmp, n) for n in ("p.seed", "s", "t", "p"))
        open(seed, "wb").write(ram)
        json.dump(dict(meta, sha256=hashlib.sha256(ram).hexdigest()),
                  open(seed + ".json", "w"))
        open(sc, "w").write(script(a.input_seed))
        run = [a.oracle, *oracle_timing.flags(a.timing), "--seed", seed, "--script", sc,
               "--permissive", "--frames", str(FRAMES), "--trace", tr, *extra,
               "--probe", hex(PROGRESSION), "0x6ab4", "0x6c5e", "--probe-out", pr]

        def play():
            subprocess.run(run, check=True, stdout=subprocess.DEVNULL)
            with open(tr) as f, open(pr) as g:
                return [json.loads(x) for x in f], [json.loads(x) for x in g]

        def ends(rows):
            start = next(i for i, r in enumerate(rows) if r["player"][0]["state"] == 0x1C)
            return start, next(i for i, r in enumerate(rows)
                               if i > start and not r["clock_run"])

        rows, probes = play()
        # A report that lands during the wipe can make a step of it take a
        # third frame.  Under ST timing the stick is left alone from the frame
        # the loop is left, as when Hatari measured the wipe at 20 VBLs
        # (tests/fixtures/wipe_hatari.ndjson); the legacy recipe plays on.
        if a.timing == "st":
            left = rows[ends(rows)[1]]["frame"]
            kept = [x for x in script(a.input_seed).splitlines()
                    if int(x.split()[1]) < left]
            with open(sc, "w") as f:
                f.write("\n".join(kept + ["j %d 00 00" % left]) + "\n")
            rows, probes = play()
    start, stop = ends(rows)

    m = probes[0]["mem"]        # $6ab4 to $6c5d
    m = bytes.fromhex(m) if isinstance(m, str) else bytes(m)

    path = os.path.join(a.out, a.name + ".ndjson")
    kept = rows[start:stop + 4][:a.rows]
    with open(path, "w") as f:
        for r in kept:
            r.pop("state_sha256", None)
            for d in r["disc"]:
                del d["sx"], d["sy"]
            f.write(json.dumps(r, separators=(",", ":")) + "\n")
    print(path, os.path.getsize(path), "rows", len(kept))
    if a.rows:
        return
    # A file of its own: the pacing test reads every line of a trace as a frame.
    with open(os.path.join(a.out, a.name + ".progression.json"), "w") as f:
        json.dump({"rng_6c5d": m[0x6C5D - 0x6AB4],
                   "vbl_6ab4": int.from_bytes(m[:2], "big")}, f)
        f.write("\n")


if __name__ == "__main__":
    main()
