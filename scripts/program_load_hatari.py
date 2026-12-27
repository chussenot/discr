#!/usr/bin/env python3
"""Where and in what form the game loads PROGRAM.HA (bd discr-zg4).

LAUNCHER asks the disk's loader to execute PROGRAM.HA at $40000 (`$2e68`-
`$2e7e`, `ExFl`); the loader's copy loop then moves each of its segments home
(`$30c`).  This boots from the floppy, leaves the title, and as that loop is
about to copy the byte for $a4ea reads what it copies from: the hash of the
file's size of memory at $40000, and the source pointer.

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/program_load_hatari.py \\
        --work /some/scratch/dir

Two boots; the fixture is written only if both read the same.  No memory image
is kept.
"""
import argparse, hashlib, json, os, re, sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import collect
import screens_hatari as sh
import loriciel_depack as ld

OUT = os.path.join(sh.ROOT, "tests", "fixtures", "program_load_hatari.ndjson")
# The size the disk's directory gives PROGRAM.HA.
SIZE = 80340
BASE = 0x40000
AT = "pc = $30c && a2 = $a4ea"
# Over two minutes of emulated time: the boot and the title take far less.
RUN_VBLS = 40000


def hard_disk_copy():
    """PROGRAM.HA as `assets/disch/DSC` holds it, at its true position."""
    with open(os.path.join(sh.ROOT, "assets", "disch", "DSC"), "rb") as f:
        dsc = f.read()
    e = {e["name"]: e for e in ld._parse_directory(dsc)}["PROGRAM.HA"]
    # docs/loriciel-formats.md: flag 1 files sit this much further on.
    at = e["offset"] + 404480
    return dsc[at:at + e["byte_size"]]


def run(work, disk, tos):
    s = sh.Session(work, disk, tos, run_vbls=RUN_VBLS)
    image = os.path.join(s.work, "load.bin")
    with s.h.start():
        s.h.cmd("hatari-option --frameskips 0")
        s.h.fast_forward(True)
        s.boot()
        hit = s.arm(AT, ["evaluate #810001", "evaluate a1",
                         "evaluate #810002",
                         "savebin %s $%x $%x" % (image, BASE, SIZE)])
        title = s.arm("pc = $2e32 && d0 & $ffff = 5", [])
        s.wait_file(title, 0x100, "the title")
        s.key(57, 100)  # space leaves the title
        s.wait_file(hit, 0x100, "the loader's copy of $a4ea")
    with open(os.path.join(s.work, "hatari.log"), errors="replace") as f:
        log = f.read()
    a1 = log.split("#810001 (dec)", 1)[1].split("#810002", 1)[0]
    source = int(collect.Hatari._DEC.search(a1).group(1))
    with open(image, "rb") as f:
        data = f.read()
    os.unlink(image)
    other = hard_disk_copy()
    differs = [[i, b] for i, (a, b) in enumerate(zip(other, data)) if a != b]
    return {"at": "$30c", "a2": 0xA4EA, "a1": source, "base": BASE,
            "size": len(data), "sha256": hashlib.sha256(data).hexdigest(),
            "differs_from_dsc": differs}


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--work", required=True)
    ap.add_argument("--out", default=OUT)
    a = ap.parse_args()
    disk, tos = sh.asset(collect.DEF_DISK), sh.asset(collect.DEF_TOS)
    runs = [run(os.path.join(os.path.abspath(a.work), "run%d" % i), disk, tos)
            for i in (0, 1)]
    if runs[0] != runs[1]:
        sys.exit("program_load_hatari: the runs disagree: %r" % runs)
    with open(a.out, "w") as f:
        f.write(json.dumps(runs[0], separators=(",", ":")) + "\n")
    print(runs[0])


if __name__ == "__main__":
    main()
