#!/usr/bin/env python3
"""Write the reference hash file for crates/disc-assets.

    python3 scripts/asset_hashes.py assets/disch/DSC [SEED] > \
        crates/disc-assets/tests/reference_hashes.txt

One line per directory entry: name, length and SHA-256 of the file's true
contents, computed with loriciel_depack.py only (no Rust code involved):
flag 1 entries are read at declared offset + 404480, flag 0 entries at the
declared offset, and an `Ice!` container is depacked.  With SEED (a 1 MB RAM
image of a running match), a file found whole in it gets its address in the
last column; `-` means not found, or no SEED given.
"""
import hashlib
import sys

sys.dont_write_bytecode = True
import loriciel_depack as ld


def main(argv):
    if len(argv) not in (2, 3):
        sys.stderr.write(__doc__)
        return 2
    with open(argv[1], "rb") as f:
        dsc = f.read()
    ram = None
    if len(argv) == 3:
        with open(argv[2], "rb") as f:
            ram = f.read()

    print("# name length sha256 seed_ram_address")
    print("# made by scripts/asset_hashes.py; see reference_hashes.provenance.md")
    for e in ld._parse_directory(dsc):
        off = e["offset"]
        if e["flag"] == 1:
            off += ld.CONTAINER_OFFSET_DELTA
        data = dsc[off:off + e["byte_size"]]
        if data[:4] == ld.ICE_MAGIC:
            data = ld.depack_ice(data)
        at = ram.find(data) if ram is not None else -1
        print(e["name"], len(data), hashlib.sha256(data).hexdigest(),
              "$%05X" % at if at >= 0 else "-")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
