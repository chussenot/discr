# players.ndjson -- provenance

faithful-arena-rendering group 3 (discr-1e1.3.2.3): where the original puts
discs and players on the screen, and what its player areas look like.
**No pixel is in the file.**

**Oracle-only**, not compared with Hatari (the oracle's screen memory was, in
`frames.provenance.md`).

    make -C oracle
    python3 scripts/capture_players.py            # writes this fixture
    python3 scripts/capture_players.py --check    # or only compares

Seed: `seeds/match_challenge.seed`, sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
Input programmes (`PROGRAMMES` in the script): `idle` (900 frames, no input),
`play` (300, the one of `frames.ndjson`), `walk` (700: both directions along
and into the court, with fire). Pictures of each frame record go to
`tmp/players/*.idx` (colour indices; original art, never commit them).

## Records

| kind | from | contents |
|---|---|---|
| `proj` | `$a6b2` (disc), `$12d9a`, `$140d8` (players) | world `x`, `y` (height), `z` (depth) and screen `sx`, `sy`; one per distinct input |
| `blit` | `$12da6`, `$140e4` | a player's frame block (`$6ce4` pixels, rows, offsets, `+$14`, `+$15`) and the picture's top left; one per distinct block and position |
| `frame` | `$9700` | player bytes `$6ca0..$6d90`, `state` = `$7596..$77de`, the status display's values, the far bank of the iteration before where it differs, the rectangles of both shadows and pictures, the SHA-256 of the colour indices inside them (`sha256`) and of the whole screen (`index_sha256`) |

The `frame` records named `idle_*`, `play_*`, `walk_*` are from a copy of the
seed with `RTS` at `$aa98` (discs), `$12438` (barrier), `$ab98`, `$ab42`,
`$ab64`, `$a484` (effects of hits): **not natural play**. `ref_seed` is the
seed's own displayed buffer, its projected points looked up by the script in
the seed's tables, with its `objects` (`$6e00..$7340`) since it shows a disc.
Every record is compared over the whole screen by `disc-app`'s gate
(`compose/gate.rs`).

Frames where a player's draw hook was not `$12d30`/`$14072` would be skipped;
in these runs none was.

## What it shows

* The projection of discs and players is the same code and tables.
* Player 1's blits show every width: 16, 32 and 48px, 3 and 4 planes. Player
  2's are 16 or 32px by `+$14`.
* The player areas are backdrop, floor and wall tiles, shadow and picture;
  nothing else.

## Colours (`palette_sha256`)

The SHA-256 of the colours of each line under the picture (big-endian words,
masked to `$0777`), from the program's own palette writes as the oracle records
them (`disc-oracle --palette-out`, `scripts/oracle_palette.py`,
`oracle/README.md`), taken in the run that records the frame (`ref_seed`: video frame 0 of a run from the seed), for the video frame after the one the
picture was finished in. Oracle only.
