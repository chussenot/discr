# screens_dissolve.ndjson -- the credit cards' dissolve, step by step

match-hud-and-screens 5 (bead discr-1e1.4.1.14). Hatari only, like the other
`screens_*` records, whose provenance (`screens.provenance.md`) gives the
emulator, disk image, TOS and the meaning of a record.

    python3 scripts/screens_hatari.py scenarios/screens_dissolve.yaml --work DIR

Two runs, the same screens and VBL counts.

- `card<c>_step<k>`: the shown buffer at `$12000`, after step `k` (0-7) of
  `$11fa0` for card `c` was flipped to the screen.
- `card0_off0`: at `$12070`, the card taken off again by `$12024`.
- `vbls`: VBLs since the record before: 1 a step, 202 from the last step to
  the card being taken off, 2 from there to the next card's first step: 211 a
  card, as `screens_opening.ndjson` has it.

The fades between screens were not recorded: they are the VBL handler's
(`$6c4c`, `$6c4d`), which `palette_fade.ndjson` records.
