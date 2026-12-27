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
* DALLES01, PLAYER01 and ENEMY01 also equal live Hatari captures taken at the
  depacker's exit (`reports/part13-codec.md`, "The four proof pairs").
* DECOR00 to DECOR04 equal what the game's own loader leaves at `$156fc` in
  Hatari (`tests/fixtures/backdrops.provenance.md`).
* All 23 `Ice!` files equal the output of the game's own depacker (`$31a`, from
  the seed) run on the oracle's CPU, with `A0` the container and `A1` the
  destination. This needs more than the 2,000,000 cycles `--call` allows, so it
  was run once with a scratch build of the oracle and is not a gate.
* The other files (`-`) not named above rest on the Python decoder only.

**Changed 2026-12-27: DECOR00.DAT**, from `39414af0...` to `6b3f14df...`. The
old value was the output of both decoders with one bit misread: the game leaves
the token loop only at `$3b4`, after a literal run, so when the last token is a
match it still reads that empty run's flag, and the bit `$33e` tests is the one
after. Reading the flag as that bit skipped the bit-plane pass (`$344`) for the
one file that asks for it. No other line changed.
