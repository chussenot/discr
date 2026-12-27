#!/usr/bin/env python3
"""Record the original's frames of a two-player match with the sides exchanged.

Two of capture_effect_frames.py's programmes, with discs and trails of both
owners, on the seed poked to two players (`$6c96`, `$6da0`) with `$6c97` set:
player 2's discs are then painted by other routines. Same records.

    python3 scripts/capture_exchanged_frames.py            # regenerate
    python3 scripts/capture_exchanged_frames.py --check    # compare only
"""
import argparse, json, os, sys, tempfile

sys.dont_write_bytecode = True
import capture_frames as cf
import capture_effect_frames as fx
from capture_tile_frames import poked

# The last three are what a two-player match's set-up does to the palette
# ($115d4): the table at $11664 (sides exchanged) over $156fc, its colour 15
# to $6c54, $200 to $1571a.
EXCHANGED = [(0x6C96, "ff"), (0x6C97, "ff"), (0x6DA0, "00"),
             ("copy", 0x156FC, 0x11664, 32), ("copy", 0x6C54, 0x11682, 2),
             (0x1571A, "0200")]


def programmes():
    """Discs of both owners, and a far tile that flashes (player 1's disc
    reaches a tile at 5 hit points) in a two-player match."""
    flash = (fx.LEDGER + fx.disc(0, 130, 81, 76, owner=0xFF)
             + [(0x75D8, "0005")], [], [3, 4, 5, 6, 7, 8, 9, 12])
    return {"fly": fx.PROGRAMMES["fly"], "walls": fx.PROGRAMMES["walls"],
            "flash": flash}


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", default=os.environ.get(
        "DISCR_SEED", os.path.join(cf.ROOT, "seeds", "match_challenge.seed")))
    ap.add_argument("--oracle",
                    default=os.path.join(cf.ROOT, "oracle", "disc-oracle"))
    ap.add_argument("--out", default=os.path.join(
        cf.ROOT, "tests", "fixtures", "exchanged_frames.ndjson"))
    ap.add_argument("--dump", default=os.path.join(cf.ROOT, "tmp", "exchanged"),
                    help="colour indices per frame record (never commit these)")
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    for path in (a.seed, a.oracle):
        if not os.path.exists(path):
            sys.exit("capture_exchanged_frames: missing %s" % path)
    oracle, seed = os.path.abspath(a.oracle), os.path.abspath(a.seed)
    frames = []
    with tempfile.TemporaryDirectory() as tmp:
        for base, (pokes, script, wanted) in programmes().items():
            name = "exchanged_" + base
            path, _ = poked(seed, fx.clean() + fx.IDLE + EXCHANGED + pokes,
                            tmp, name)
            sha = fx.redrawn(oracle, path, tmp)
            got, _, _ = fx.record_programme(oracle, path, name, script,
                                            wanted, tmp)
            for record, index in got:
                record["seed_sha256"] = sha
                frames.append((record, index))
    os.makedirs(a.dump, exist_ok=True)
    for record, index in frames:
        with open(os.path.join(a.dump, record["name"] + ".idx"), "wb") as f:
            f.write(index)
    text = "".join(json.dumps(r, separators=(",", ":")) + "\n"
                   for r, _ in frames)
    if a.check:
        with open(a.out) as f:
            if f.read() != text:
                sys.exit("capture_exchanged_frames: %s differs" % a.out)
    else:
        with open(a.out, "w") as f:
            f.write(text)
    print("capture_exchanged_frames: %s: %d frames, %d bytes"
          % (a.out, len(frames), len(text)))


if __name__ == "__main__":
    main()
