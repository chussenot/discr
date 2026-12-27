# backdrops.ndjson

What the original's own loader (`$154dc`) leaves at `$156fc` (32032 bytes:
sixteen colour words and a 32000 byte screen) for each value of `$6c60`, as
SHA-256. **No pixel is in this file.** Recorded with **Hatari** 2.6.1 (ST,
EmuTOS 512k 1.4 `etos512us.img`), not the oracle: the loader reads the disk.

    python3 scripts/backdrop_hatari.py --state tmp/match_challenge.sav

Savestate of the challenge match `seeds/match_challenge.seed` was minted from
(seed sha256 `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`),
disk image `Disc (1990)(Loriciel)[cr Exo-7].st`.

Shown (2026-12-27):

* numbers 1-15 cycle `DECOR01`-`DECOR04` (`((n-1) % 4) + 1`), 16-18 take
  `DECOR01`: the loaded bytes equal the depacked file exactly, as the table at
  `$67a6` says;
* number 0 (front screens) loads `DECOR00.DAT`: equal to the depacked file too.
  Until 2026-12-27 14572 bytes differed, because `disc-assets` and the Python
  decoder skipped the depacker's bit-plane pass (`$344`) for it
  (`crates/disc-assets/tests/reference_hashes.provenance.md`). The hashes in
  the fixture did not change.
