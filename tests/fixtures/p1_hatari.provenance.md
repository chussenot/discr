# `p1_hatari.ndjson` -- provenance

bd discr-1e1.2.1.11. **Hatari** 2.6.1 (ST, EmuTOS 1.4 512k US) against
disc-oracle on the twelve runs of `p1_catch.ndjson` and `p1_run.ndjson`.

    cp tmp/match_challenge.sav "$W"/
    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/p1_hatari.py \
        --state "$W"/match_challenge.sav --work "$W" \
        --disk "Disc (1990)(Loriciel)[cr Exo-7].st" \
        --tos emutos-512k-1.4/etos512us.img --out tests/fixtures/p1_hatari.ndjson

Seed `seeds/match_challenge.seed`, sha256
`e0132ceb5b8d9273f21ce7f1cf00867c01ba3885f3a46206323cfb045633cbdf`; savestate
`tmp/match_challenge.sav`, sha256
`c7d7ebad779642dbc0af457a31552036c76d36eafa90381cd0c9342bcb31a634` (neither
committed). Before writing anything the script checks that the oracle run it
compares is the committed fixture, column for column.

## Method (`scripts/hatari_replay.py`, shared by the drop and power runs)

At its first VBL handler entry Hatari is given the seed itself, 1 MB of RAM and
the registers, so both start from the same bytes. The joystick is tied to the
update pass: at pass k `$6c58`/`$6c59` are written with what the oracle's pass k
read. **The joystick path is therefore not tested.** `$6a00-$77ff` is read on
both sides at every pass (`$a4ea`). Three modes, which differ in what else is
written at each pass, after the read:

| mode | written | why |
|---|---|---|
| `natural` | nothing | Hatari's own pacing |
| `clocked` | `$6ab4`, the oracle's | the counter is the generator's stride |
| `synced` | `$6ab4` and `$6e3c` | the gate's countdown, a pass late after a barrier's removal |

## Rows

Per run and mode, a summary: passes, `$6ab4` drift, the first differing fields
as `[first pass, oracle frame, oracle, Hatari, passes]`. Then, `synced` only and
only on the fixtures' frames, Hatari's state where something changed (`p` is
`[x, y, state, cell, energy, discs_out]`, `discs` is
`[slot, wx, wy, wz, act, own]`), and per mode how player 1 and its discs compare
on the covered passes.

## Result

* **`synced`: player 1 and its discs equal at every covered pass, 501 of 501**,
  in all twelve runs: every catch, commit, miss and own-disc hit of
  `p1_catch`, and the running throws left (runs 1-3) and right (runs 4-6).
* What differs anywhere in `synced` runs is what follows the video frame or the
  main loop rather than the pass, for a few passes each: a fighter's cell
  (written from x by the VBL handler, `$10f32`), the countdown byte of a retired
  disc slot, the frames left of a timed power, the walk copy a collapse zeroes
  (`$14bb8`), and an object's removal byte with the countdown behind it.
* `clocked`: 11 runs of 12 as above. `run_right_noroom` parts at frame 989 (a
  barrier removed one pass later, so a later roll and then player 2 differ) and
  none of its 32 covered passes agree; `catch4` agrees on 63 of 85.
* **`natural`: not confirmed as recorded.** A frame is lost at pass 39, the
  generator differs from pass 40, player 2 from pass 105, and the match loop
  ends at pass 527, before the first row either fixture keeps. This is the known
  pacing difference (`reports/main-loop-pacing.md`): the computer opponent turns
  it into another game. Nothing suggests the oracle's rules are wrong.
