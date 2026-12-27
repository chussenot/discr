#!/usr/bin/env python3
"""Write the reference hashes of the frames of LORI.NSQ and 50.NSQ.

    python3 scripts/nsq_hashes.py assets/disch/DSC > \
        crates/disc-assets/tests/nsq_hashes.txt

One line per frame: the tag screens_opening.ndjson gives it, the SHA-256 of the
32000 byte screen, and the sixteen colour words of the frame's own palette
record (`-` if it has none), from loriciel_depack.py only (no Rust code).
"""
import hashlib
import sys

sys.dont_write_bytecode = True
import loriciel_depack as ld


def main(argv):
    if len(argv) != 2:
        sys.stderr.write(__doc__)
        return 2
    with open(argv[1], "rb") as f:
        dsc = f.read()
    files = {e["name"]: e for e in ld._parse_directory(dsc)}
    print("# tag screen_sha256 palette")
    print("# made by scripts/nsq_hashes.py; see reference_hashes.provenance.md")
    for name, tag in (("LORI.NSQ", "logo"), ("50.NSQ", "title")):
        e = files[name]
        data = dsc[e["offset"]:e["offset"] + e["byte_size"]]
        bank = bytearray((0x800 + 16) * ld.NSQ_TILE_BYTES)
        screen = bytearray(ld.NSQ_SCREEN_BYTES)
        for n in range(data[4]):
            palette = ld.nsq_decode_frame(data, n, bank, screen)
            print("%s%02d" % (tag, n), hashlib.sha256(screen).hexdigest(),
                  palette.hex() if palette else "-")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
