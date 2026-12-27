# reference_hashes.txt

One line per directory entry of `assets/disch/DSC`: name, length of the true
contents, their SHA-256, and the address at which a running match holds the
whole file (`-`: not found whole).

Command (repository root):

    python3 scripts/asset_hashes.py assets/disch/DSC seeds/match_challenge.seed \
        > crates/disc-assets/tests/reference_hashes.txt

* disk image SHA-256: `66d2f5cd0e8843d69e6f837294967e28acabee039c924c6a50c14d3dffb0df22`
* seed SHA-256: `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`
  (not committed)

The hashes come from `scripts/loriciel_depack.py` alone; no Rust code made
them, so they are an independent check of `disc-assets`.

What is compared with the original, and what is not:

* 19 files carry an address: they are whole and byte-identical in the RAM of
  the seed (8 graphics files, 11 samples).
* DALLES01, PLAYER01, ENEMY01 and DECOR00 also equal live Hatari captures taken
  at the depacker's exit (`reports/part13-codec.md`, "The four proof pairs").
* The other files (`-`) rest on the Python decoder only.
