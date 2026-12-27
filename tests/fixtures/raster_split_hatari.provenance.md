# raster_split_hatari.ndjson -- are the raster splits ever a line late?

bd discr-1e1.3.2.18. **Hatari 2.6.1** (ST, cycle-exact as `replay` runs it) and
the oracle (`--timing st`), from the same seed, no input, 600 frames by the
game's counter.

    cp tmp/match_challenge.sav "$W"/
    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/raster_split_hatari.py \
        --state "$W"/match_challenge.sav --work "$W" \
        --out tests/fixtures/raster_split_hatari.ndjson

Seed `seeds/match_challenge.seed`, sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`; disk image
and TOS as `hatari_replay.py`'s defaults. One line per emulator:
`past_line_start` holds, per frame, the cycles from the start of display line 40
and of line 125 to the instruction after the handler's last write (`$8344`,
colours up to 15; `$836e`, colour 15). A line's picture ends at cycle 376, so a
larger figure is a write that shows from the next line.

| | frames | line 40 late | line 125 late | largest (40, 125) |
|---|---|---|---|---|
| Hatari | 630 | 5 | 23 | 392, 528 |
| oracle | 599 | 9 | 22 | 404, 548 |

**The machine does it too.** The handler waits for the instruction it
interrupts. The oracle's median write is 4 to 16 cycles later than Hatari's,
which is why it crosses the line 40 threshold a few frames more often.

Limits: this is the register write's time, not a screenshot; and the idle match,
not the inputs of the 12 captures `frames_st.provenance.md` lists.
