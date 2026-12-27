# pacing_hatari.ndjson -- provenance

openspec `main-loop-pacing` task 1.3 (bd discr-1e1.1.2.1). Game passes
(`$a4ea`) and loop iterations (`$96b6`) per value of `$6ab4`, 568 frames of an
idle CHALLENGE round on **Hatari** v2.6.1, EmuTOS 1.4, plain ST, 1 MB.

    python3 scripts/pacing_hatari.py --state <copy of tmp/match_challenge.sav> \
        --workdir <scratch> --out tests/fixtures/pacing_hatari.ndjson

* **Start**: savestate `match_challenge.sav` (gitignored), sha256
  `c7d7ebad779642dbc0af457a31552036c76d36eafa90381cd0c9342bcb31a634`, then 15
  frames of settle; the seed captured there has sha256
  `bcaa76f768ea1c3730238acd3b4b6a5056509b90b16996a205b8c78c6a49e00e`, `$6ab4`
  7224.
* **sha256** of the fixture:
  `fa522efafd144797b2cc2017dc007f965564c894aceace248467be1f4a12db4b`.
* **Method**: non-stopping debugger breakpoints (`:trace :quiet :file`) print
  `$6ab4` at each hit. They take no emulated time.
* The settle wait is timed by the host, so another run may start a few frames
  off and record different numbers.

## Seed status (2026-12-27)

The savestate and the captured seed named above are not in `seeds/`, and
`seeds/MANIFEST.md` has no recipe for them (bd discr-1e1.8). No replay uses
this fixture's seed: it has no player columns.
