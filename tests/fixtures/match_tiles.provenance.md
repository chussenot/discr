# match_tiles.ndjson -- provenance

round-rules 2.4. Command: see `match_setup.provenance.md` (the same script
writes this file).
sha256 `2608f831a88edc41c4ae5307a78ceff857301ce795b721c02379f91c0b1acf40`. Seed: `seeds/match_challenge.seed` (gitignored),
sha256 `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.

Each record runs one wall routine (`$a24c` near bank, `$9f5e` far bank)
with `--call` on a disc over cell 1, whose type is 1. Inputs: the cell's hit
points, the disc's damage (`disc+$16`) and the bonus code word (`$6d9a`
near, `$6d1c` far). Output: the cell's two words and both scores.

What it shows: a cell holding 7 loses nothing, except under bonus code 3.
**Oracle only**, not compared with Hatari.
