# frames.ndjson

Reference frames for disc-app's renderer: the state of a match and the SHA-256
of the picture the original draws from it. **No pixel is in this file.**

## Regenerate

    make -C oracle
    python3 scripts/capture_frames.py            # writes this fixture
    python3 scripts/capture_frames.py --check    # or only compares

Seed: `seeds/match_challenge.seed` (or `DISCR_SEED` / `--seed`), sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
Two runs give byte-identical output. The pictures go to `tmp/frames/*.scr`
(32000 bytes of ST screen each, original art, never commit them).

The oracle command per input programme is

    disc-oracle --timing legacy --seed S --script P --frames N --trace /dev/null --probe-out F \
        --probe 0x969e 0x6a00 0x7800  --probe 0x9700 0x6a00 0x7800 \
        --probe 0x9700 0x156fc 0x1571c --probe 0x9700 0x1571c 0x1d41c \
        --probe 0x9700 0x70600 0x80000

## Records

`seed` is the finished frame already in the seed's displayed buffer `($6ab0)`.
The others are the first `$9700` hit at or after the frame in the name, of the
programme `idle` (no input) or `play` (in `script`), taken from the drawn
buffer `($6aac)`.

| field | meaning |
|---|---|
| `frame`, `vbl_6ab4` | oracle frame and the game's VBL counter at the hit |
| `buffer` | address of the screen buffer |
| `state` | hex of RAM `$6a00..$7800` at `state_lo`, at `$9700` |
| `state_draw` | the same window at `$969e`, before the frame's first draw call (absent for `seed`) |
| `palette_156fc`, `colour15_6c54` | the sources of the colours |
| `index_sha256` | over 64000 colour indices `0..15`, row by row, one byte each |
| (players, discs, ...) | the gate (`disc-app/src/compose/gate.rs`) draws each frame from `state`, the far bank of `state_draw` as the banks of the iteration before, and the display's values in `state` |
| `restore_sha256` | over the 64000 indices of the restore buffer `$1571c`: the backdrop with the tiles, nothing on them |
| `palette_sha256` | over 200 lines x 16 big-endian colour words, masked to `$0777` |

The main loop draws some things before the simulation (`$969e`-`$96b6`) and
others after it (`$96d8`-`$96e8`), so a renderer needs both states.

## Colours

`palette_sha256` is taken from the program's own palette writes, recorded by the
oracle (`--palette-out`, `scripts/oracle_palette.py`, `oracle/README.md`): the
registers during the video frame after the one the picture was finished in
(`seed`: video frame 0). It came to the same hashes as the rule below, which
`palette_156fc` and `colour15_6c54` are the sources of.

## Palette rule

Lines 0-39: colours 4-7 and 12-15 are `$0752` (VBL handler `$8198`), the rest
from the table at `$156FC`. Lines 40-124: the table, colour 15 from `$6c54`
(Timer B `$8320`). Lines 125-199: the table (`$8362` restores colour 15). The
capture refuses a state with a fade running (`$6c4c`/`$6c4d`), in which the
record's two palette sources would not give the colours.

## Compared with Hatari

`python3 scripts/check_frames_hatari.py --state tmp/match_challenge.sav`
(Hatari 2.6.1, ST, EmuTOS 512k 1.4 `etos512us.img`), run twice with the same
result on 2026-12-27:

* screen buffers, oracle against Hatari from a seed minted in the same
  session: 0 bytes differ at +1, 2, 4, 8, 16, 32 and 64 VBLs; 534 differ at
  +120;
* screenshot of the paused match against buffer and palette rule: 0 of 64000
  pixels differ;
* sixteen-colour stripes over the whole screen: 1 of 64000 pixels differs,
  line 40 x 15, still the top band's colour 15. The handler writes colour 15
  last, partway into line 40 (seen between pixel 17 and 31 across
  screenshots). The rule gives line 40 the new colour.

Limits: the fixture frames themselves are **oracle-only**. Replayed in Hatari
from the savestate the seed was minted from, `idle_001` was equal and
`idle_160`, `300`, `400` were not: the two runs' main-loop pacing parts after a
few dozen frames (`$6ab6`/`$6ab8` differ first). Each oracle frame is still the
program's own drawing of the oracle's own state.

# end_frames.ndjson

The idle match's last frames, written by the same run (same records, same
oracle command): `end_850` and `end_904`, two and more than fifty frames before
the loop is left (frame 906). Player 1 has been knocked out, its end sequence
has run (`$6cab` = 0) and the original draws it no more (`bd
discr-1e1.4.1.16`); the opponent is still up. Oracle only.

The oracle commands above pass `--timing legacy`: the timing this recording was
made under (`reports/main-loop-pacing.md` §7). Its game rules are the
original's; its schedule of long iterations is not a real ST's.
