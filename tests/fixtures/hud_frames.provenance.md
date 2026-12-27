# hud_frames.ndjson

What the original's status display shows during a match: the values it is
drawn from and the SHA-256 of the colour indices of lines 0-39. **No pixel is
in this file.** Oracle-only: not compared with Hatari here (the oracle's screen
buffers were compared with Hatari's for `frames.ndjson`, see its provenance).

## Regenerate

    make -C oracle
    python3 scripts/capture_hud.py            # writes this fixture
    python3 scripts/capture_hud.py --check    # or only compares

Seed: `seeds/match_challenge.seed` (or `DISCR_SEED` / `--seed`), sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`
(challenge match, MACDO against EAGLE, backdrop of opponent 15). The lines of
each frame record are left in `tmp/hud/` (never committed).

## Records

`names` are the eight bytes the pointers `$6d18`/`$6d96` lead to; `score`
`$6d12`/`$6d92`; `energy` `$6d16`/`$6d94`; `discs` `$6d0c`/`$6d8c`;
`discs_out` `$6d0a`/`$6d8a` (not drawn); `bonus` `$6d1c`/`$6d9a`; `clock`
`$6c7c`-`$6c7f`; pairs are player 1's first. Values are taken at `$9700`, the
clock at `$998c`, where it is drawn: the VBL handler may count it down in
between.

### `frame` (37)

The picture at `$9700`, lines 0-39.

* `idle_*`, `walk_*`: the first frame of each new (score, energy, discs, bonus)
  state, up to 14 a programme, with `capture_players.py`'s scripts. Player 1's
  energy goes 5, 2, 0; discs pass from one side to the other; player 2 scores,
  holds codes 1 and 2 (picked up in play) and loses them.
* `roll_*`: a frame at which the clock has just carried.
* `bonus_A_B_*`: code A poked for player 1 and B for player 2 (`pokes`, with
  0x1388 frames and 5 uses left, so it is still held).
* `scores_*`: 47 and 09 poked; the next point makes 10.
* `minute_*`: 01:00 poked, then 00:58.

### `call` (68)

One routine run by `--call` over lines 0-39 of the front buffer filled with
colour 15, so that bits it clears show as well as bits it sets: the labels
(`$123be`), the names of all 8 characters, 15 roster opponents and the training
opponent (`$9a1a`), scores (`$9970`), clock (`$998c`), meters for energy 0-15
on both sides (`$99b8`), disc icons (`$99d4`) and bonus pictures (`$9a36`).

## What it shows

* The display is bit plane 2 alone.
* The disc icons are drawn from `$6d0c`/`$6d8c`, the discs a player has, held
  or in flight: `$6d0a` changes without the picture changing.

## Colours (`palette_sha256`)

The SHA-256 of the colours of each line under the picture (big-endian words,
masked to `$0777`), from the program's own palette writes as the oracle records
them (`disc-oracle --palette-out`, `scripts/oracle_palette.py`,
`oracle/README.md`), taken in the frame records, lines 0 to 39 only (the call records have none), for the video frame after the one the
picture was finished in. Oracle only.
