# Provenance: `exchanged_frames.ndjson`, `screens_two_palette.ndjson`

The colours of a two-player match (discr-1e1.3.2.5).

```sh
python3 scripts/capture_exchanged_frames.py \
    --seed seeds/match_challenge.seed --oracle oracle/disc-oracle
python3 scripts/screens_hatari.py scenarios/screens_two_palette.yaml \
    --work tmp/two_palette
```

* `exchanged_frames.ndjson`: 31 whole frames from `match_challenge.seed`
  (sha256 `e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`)
  poked to two players with `$6c96 = $6c97 = $ff`, `$6da0 = 0`, the discs of
  two `effect_frames` programmes and a hit on far tile 8 (`flash`, the tile
  flash in two-player play, discr-1e1.3.2.14). **Oracle only, a state set by
  hand.** As recorded in group 5 (22 frames), with player 2's discs painted as
  without the exchange all differed.
* `screens_two_palette.ndjson`: **Hatari**, from the floppy (conditions as in
  `screens.provenance.md`), two runs equal. `m1` and `m2` are `$156fc` at
  `$9700` of the first two matches of a series; `$6c97` is set in the second.
  Their screen hashes are left out: the arena is drawn by chance.

Compared in `crates/disc-app/src/compose/gate.rs` (the frames) and
`backdrop.rs` (the colours). No pixel of the
game is in either file.

`$115d4` with `$6c96` set copies the table at `$11644` (`$11664` when
exchanged) over `$156fc` and then goes on as for one player (`bra $11610`):
colour 15 of the table becomes `$6c54` and `$1571a` gets `$200`.

## Colours of `exchanged_frames.ndjson` (`palette_sha256`)

Recorded from the program's palette writes (`disc-oracle --palette-out`,
`scripts/oracle_palette.py`). The seed is poked to two players without running
the match's set-up, so the capture also does what `$115d4` does to the palette
(the table at `$11664` over `$156fc`, its colour 15 to `$6c54`, `$200` to
`$1571a`); before that the recorded colours were the one-player table's.
Oracle only. Body frames (`body_frames.ndjson`) get theirs the same way as the
effect frames.
