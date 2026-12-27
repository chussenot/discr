# The whole-frame captures under ST timing

The recipes of the legacy frame fixtures, run with `disc-oracle --timing st`
instead of `--timing legacy` (bd discr-1e1.1.2.21). **No pixel is in these
files.** Oracle only: none of them has been compared with Hatari.

## Regenerate

    make -C oracle
    python3 scripts/st_capture.py --seed seeds/match_challenge.seed            # writes
    python3 scripts/st_capture.py --seed seeds/match_challenge.seed --check    # compares

Seed: `seeds/match_challenge.seed`, sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`.
Made with the oracle as of commit 693afe3. Two runs give identical output.
The pictures go to `tmp/<name>_st/` (never commit them).

| fixture | recipe, and its legacy provenance | frames (legacy) |
|---|---|---|
| `frames_st`, `end_frames_st` | `capture_frames.py`, `frames.provenance.md` | 8 + 2 (8 + 2) |
| `effect_frames_st`, `overlap_frames_st` | `capture_effect_frames.py`, `effect_frames.provenance.md` | 92, 39 (95, 41) |
| `tile_frames_st`, `tile_restore_st` | `capture_tile_frames.py`, `tile_frames.provenance.md` | 55, 7 (55, 7) |
| `exchanged_frames_st` | `capture_exchanged_frames.py` | 31 (31) |
| `body_frames_st` | `capture_body_frames.py`, `body_frames.provenance.md` | 61 (61) |
| `players_st` | `capture_players.py`, `players.provenance.md` | 72 (85) |
| `hud_frames_st` | `capture_hud.py`, `hud_frames.provenance.md` | 30 and 68 calls (37 and 68) |

## Where the recipes differ from the legacy ones

The discs move fewer times in a VBL under this timing, so the challenge seed's
matches end sooner: with no input at VBL 630 instead of 926.

* `capture_frames.py`: frames past the end are taken at the same place in the
  match (seed VBL 7198; player 1 ends at VBL 654 legacy, 373 ST; `finished`
  becomes 2 at 906 legacy, 610 ST). `idle_700` is VBL 419 (46 after player 1
  ends), `end_850` 554 and `end_904` 608 (56 and 2 before `finished` = 2).
* `capture_players.py`: `idle` stops at VBL 624 and `walk` at 680, hence 13
  frames fewer.
* `capture_effect_frames.py`: a name holds the VBL asked for; an iteration
  ends at other VBLs, so some names differ and there are 3 frames fewer. The
  ten overlapping pairs the legacy overlap frames show are all in these too.
* `capture_hud.py`: the idle match passes through fewer states, so the frames
  lack the disc counts 2/2 and 3/1. The 68 routine calls, and the legacy
  frames, have them.

## The raster splits

In 12 pictures (`walk_052`-`055`, `depth_054`, `depth_057`, `gap_p2_061`,
`break_052`, `break_055`, `two_053`, `two_054`, `two_056`) Timer B's writes at
line 40 or 125 are dated one line later, all of them or colour 15 only: the
interrupt waits for the instruction it lands in, and the oracle gives a whole
line to the colours of the write. `compose::gate` accepts either edge one line
late, for the `_st` recordings only; every other line, and every pixel, is
compared exactly.

**Checked on Hatari** (bd discr-1e1.3.2.18, `raster_split_hatari.provenance.md`):
on the idle match the real handlers' writes also land after the line's picture,
on line 40 in 5 of 630 frames and on line 125 in 23. The 12 pictures themselves
were not compared.
