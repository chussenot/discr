# palette_sequence.ndjson

The sources of a match's colours at every `$9700` hit of two oracle runs
(`idle`, `play`: the input programmes of `scripts/capture_frames.py`).

    python3 scripts/palette_sequence.py      # or --check

Oracle only, seed `match_challenge.seed` (sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`). The runs
end where the oracle stops, at a disk access.

Shows: one value over every frame of both runs, so nothing cycles the palette
during play. The oracle discards palette register writes; the constant writes
of `$8198`, `$8320` and `$8362` are code-read and checked against a Hatari
screenshot in `frames.provenance.md`.
