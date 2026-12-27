#!/usr/bin/env python3
"""Run a trace recipe under either CPU timing (bd discr-1e1.1.2.13).

The recipes of the legacy recordings are either a capture script or a command
line in a provenance file.  This runs both kinds: the capture scripts with their
`oracle_timing.LEGACY` set to the chosen timing, the command lines from the
table below.  Under `st` every file is written to `--out` with `_st` added to its
name, so a legacy recording is never overwritten; under `legacy` the names are
unchanged, to compare with the committed files.

    python3 scripts/st_record.py --seed seeds/match_challenge.seed \\
        --oracle oracle/disc-oracle --work DIR --out DIR [--timing legacy] \\
        NAME...

NAME is a recipe of the table (`farhit`, `handover`, ...) or a capture script
(`edges`, `drops`, `shield`, `power`, `power_p1`, `match`, `training`,
`training_chain`, `training_side`; the training ones take the training seed).
"""
import argparse, hashlib, importlib, json, pathlib, shutil, subprocess, sys, tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
FIXTURES = ROOT / "tests" / "fixtures"
sys.path.insert(0, str(ROOT / "scripts"))
import oracle_timing  # noqa: E402  reports/main-loop-pacing.md section 7

# The columns the slimmed legacy recordings drop, less `gate_6e3c`: without it a
# replay counts the bonus gate from a fresh match's value instead of the poked
# `$7fff`, and rolls a barrier at row 140.
FALL_DROP = ("state_sha256", "rng_6c5d", "latch_id", "latch_prio",
             "mint_6e3a", "code_6d9e", "code_6d9c")

FAR = {0x6E3E: "0082", 0x6E42: "004e", 0x6E4F: "ff", 0x6D8A: "0000", 0x6D8C: "0003",
       0x6D0C: "0001", 0x6D0A: "0001", 0x75D8: "0001", 0x6E3C: "7fff"}
BOTH = {0x6DA0: "00", 0x6DA1: "00", 0x6E3C: "7fff"}
FALL_P1 = {**BOTH, 0x6E3E: "0060", 0x6E42: "0002", 0x6E44: "0000", 0x6E48: "fffd",
           0x6E4F: "00", 0x6D8A: "0001", 0x6D8C: "0004", 0x6D0C: "0000",
           0x6D0A: "0000", 0x7650: "0001"}
FALL_P2 = {**BOTH, 0x6E3E: "0032", 0x6E42: "004e", 0x6E4F: "ff", 0x6D8A: "0000",
           0x6D8C: "0003", 0x6D0C: "0001", 0x6D0A: "0001", 0x75C8: "0001"}
# struck_back_p2.provenance.md: `farhit`'s disc without the weak tile, the
# two-player dispatch and player 2 on the back row.
STRUCK_BACK = {**{k: v for k, v in FAR.items() if k != 0x75D8},
               0x6DA0: "00", 0x6DA1: "00", 0x6D26: "0032"}


def joys(*events):
    """A script holding player 1's stick: "frame byte" pairs."""
    return "".join("j %s 00\n" % e for e in events)


# The discs player 1 earns, shared by the p1_* recordings.
EARN = ("40 06", "80 00", "87 0a", "105 00", "159 06", "173 00", "222 09", "230 00",
        "800 84", "804 04", "818 00", "840 88", "844 08", "858 00", "880 81", "884 01",
        "898 00")

# name: recipe.  `pokes` are written into a copy of the seed, `script` is the
# input, `frames` the length, `args` further oracle arguments, `drop` the
# columns removed, `ai` the plan at row 0 the recording carries.
RECIPES = {
    "handover": dict(script="j 5 04 00\nj 30 00 00\n", frames=450),
    "farbank": dict(frames=295),
    "farhit": dict(pokes=FAR, frames=130),
    "fall_p1": dict(pokes=FALL_P1, frames=700, drop=FALL_DROP),
    "fall_p2": dict(pokes=FALL_P2, frames=700, drop=FALL_DROP),
    "rally": dict(args=["--autopilot", "11", "4", "10"], frames=240, ai="rally"),
    "double_damage": dict(args=["--autopilot", "11", "4", "10"], frames=245,
                          ai="double_damage",
                          # bd discr-1e1.1.2.19: searched so that player 2
                          # claims the power and lands it.
                          st=dict(args=["--autopilot", "16", "2", "10"])),
    "barrier_match": dict(pokes={0x6C5D: "1f"}, frames=200, args=["--permissive"],
                          ai="barrier_match"),
    "p1_throw": dict(script=joys(*EARN), frames=986),
    "match_idle": dict(frames=929, ai="match_idle"),
    "struck_back_p2": dict(pokes=STRUCK_BACK, frames=400, args=["--permissive"],
                           drop=FALL_DROP),
    # Not the legacy recipe, whose seed is gone (bonus_code1.provenance.md):
    # the generator and the autopilot searched again so that player 2 claims
    # code 1 and lands it on a tile (bd discr-1e1.1.2.21).
    "bonus_code1": dict(pokes={0x6C5D: "20"}, frames=300,
                        args=["--autopilot", "11", "4", "10"], ai="rally"),
}


def oracle_run(a, name, recipe, work, script=None, frames=None):
    """One run of the oracle; returns the trace's lines."""
    seed = pathlib.Path(a.seed)
    if recipe.get("pokes"):
        ram = bytearray(seed.read_bytes())
        for addr, value in recipe["pokes"].items():
            raw = bytes.fromhex(value)
            ram[addr:addr + len(raw)] = raw
        meta = json.loads(pathlib.Path(f"{seed}.json").read_text())
        seed = work / f"{name}.seed"
        seed.write_bytes(ram)
        meta.update(sha256=hashlib.sha256(ram).hexdigest(), ram=str(seed))
        pathlib.Path(f"{seed}.json").write_text(json.dumps(meta))
    trace = work / f"{name}.raw"
    cmd = [a.oracle, *oracle_timing.LEGACY, "--seed", seed, "--frames",
           str(frames or recipe["frames"]), "--trace", trace, *recipe.get("args", [])]
    text = script if script is not None else recipe.get("script")
    if text is not None:
        path = work / f"{name}.script"
        path.write_text(text)
        cmd += ["--script", path]
    done = subprocess.run(cmd, capture_output=True, text=True, check=False)
    # A finished match ends on the first floppy access.
    if done.returncode and "ff8606" not in done.stderr:
        raise SystemExit(f"{name}: {done.stderr[-2000:]}")
    return [x for x in trace.read_text().splitlines() if x.endswith("}")]


def thin(lines, drop):
    for line in lines:
        row = json.loads(line)
        for key in drop:
            row.pop(key, None)
        for disc in row["disc"]:
            disc.pop("sx", None)
            disc.pop("sy", None)
        yield json.dumps(row, separators=(",", ":")) + "\n"


def command_recipe(a, name, work, suffix):
    r = RECIPES[name]
    if a.timing == "st" and name == "p1_throw":
        # This script earns player 1 nothing under ST timing.
        raise SystemExit("p1_throw under st: scripts/p1_st.py records it")
    if a.timing == "st":
        r = {**r, **r.get("st", {})}
    drop = r.get("drop", ("state_sha256",))
    rows = list(thin(oracle_run(a, name, r, work), drop))
    if name == "p1_throw":
        rows = rows[799:]
    if name == "struck_back_p2":
        rows = rows[:268]
    (a.out / f"{name}{suffix}.ndjson").write_text("".join(rows))
    if "ai" in r:
        shutil.copy(FIXTURES / f"{r['ai']}.ai.json", a.out / f"{name}{suffix}.ai.json")
    print(f"{name}{suffix}: {len(rows)} rows")


def with_end_flags(full, thinned):
    """Add `e`, the players' `+$0b`..`+$0d`, on the rows where one is set:
    `$a55e` retires a disc whose holder is out, which the thinned columns do
    not otherwise show."""
    for line, short in zip(full, thinned):
        flags = json.loads(line)["end_flags"]
        if any(f[1] or f[2] for f in flags):
            row = json.loads(short)
            row["e"] = flags
            short = json.dumps(row, separators=(",", ":"))
        yield short + "\n"


def p2_recipe(a, name, work, suffix):
    """`match_p2*`: a script (or several runs of one file), thinned."""
    import thin_p2_trace
    text = (FIXTURES / f"{name}.script").read_text()
    runs = []
    if "# run " in text:
        for chunk in text.split("# run ")[1:]:
            head, body = chunk.split("\n", 1)
            runs.append((int(head.split("--frames")[1].split()[0]), body))
    else:
        runs.append((3000, text))
    out = ""
    for k, (frames, script) in enumerate(runs):
        lines = oracle_run(a, f"{name}{k}", {}, work, script=script, frames=frames)
        full, thinned = work / "full.ndjson", work / "thin.ndjson"
        full.write_text("".join(x + "\n" for x in lines))
        thin_p2_trace.main(full, thinned)
        out += "".join(with_end_flags(lines, thinned.read_text().splitlines()))
        print(f"  run {k}: {len(lines)} rows")
    (a.out / f"{name}{suffix}.ndjson").write_text(out)
    print(f"{name}{suffix}: {out.count(chr(10))} rows")


def match_traces(a, name, work, suffix):
    """`match_probes.py`'s replayable traces, without its call probes, which no
    timing affects."""
    import match_probes as m
    ram = pathlib.Path(a.seed).read_bytes()
    meta = json.loads(pathlib.Path(f"{a.seed}.json").read_text())
    out = lambda n: str(a.out / n.replace(".ndjson", f"{suffix}.ndjson"))
    try:
        m.score_trace(a, ram, meta, out("match_score.ndjson"))
    except AssertionError as e:        # the legacy score; the trace is written
        print(f"match_score{suffix}: score {e}")
    m.end_traces(a, ram, meta, out)
    with tempfile.TemporaryDirectory() as tmp:
        start_ram, start_meta, extra = m.from_setup(ram, meta, 15, a.timing == "st")
        m.run(a, start_ram, start_meta, 131, tmp, script="j 40 08 00\n",
              permissive=True, trace=out("match_entrance.ndjson"), extra=extra)


def script_recipe(a, name, work, suffix):
    """A capture script, into a scratch directory, then renamed."""
    modules = {"edges": "edge_probes", "drops": "depth_probes",
               "shield": "shield_probes", "power": "power_runs",
               "power_p1": "player_power_runs",
               "training": "training_traces", "training_chain": "training_traces",
               "training_side": "training_traces"}
    out = work / f"{name}.out"
    out.mkdir(exist_ok=True)
    module = importlib.import_module(modules[name])
    argv = ["--seed", a.seed, "--oracle", a.oracle]
    if name.startswith("training"):
        argv += ["--out", str(out)]
        if name != "training":
            argv.append("--" + name.split("_")[1])
    elif name in ("edges", "drops"):
        argv += ["--work", str(work), "--out", str(out)]
    elif name == "shield":
        module.FIXTURES = out
    else:
        argv += ["--seeds", str(work / "seeds"), "--out", str(out)]
        if name == "power_p1":
            shutil.copy(FIXTURES / "rally.ai.json", out / "rally.ai.json")
    if a.timing == "st" and name == "edges":
        module.DROP = FALL_DROP
    sys.argv = [name, *argv]
    module.main()
    for path in sorted(out.iterdir()):
        stem, ext = path.name.split(".", 1)
        if stem != "rally":
            shutil.copy(path, a.out / f"{stem}{suffix}.{ext}")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--seed", required=True)
    ap.add_argument("--oracle", default=str(ROOT / "oracle" / "disc-oracle"))
    ap.add_argument("--work", type=pathlib.Path)
    ap.add_argument("--out", type=pathlib.Path, required=True)
    ap.add_argument("--timing", choices=("legacy", "st"), default="st")
    ap.add_argument("names", nargs="+")
    a = ap.parse_args()
    # Before the capture scripts are imported: they bind the name.
    oracle_timing.LEGACY = oracle_timing.flags(a.timing)
    suffix = "_st" if a.timing == "st" else ""
    a.out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        work = a.work or pathlib.Path(tmp)
        work.mkdir(parents=True, exist_ok=True)
        for name in a.names:
            if name.startswith("match_p2"):
                p2_recipe(a, name, work, suffix)
            elif name == "match":
                match_traces(a, name, work, suffix)
            elif name in RECIPES:
                command_recipe(a, name, work, suffix)
            else:
                script_recipe(a, name, work, suffix)


if __name__ == "__main__":
    main()
