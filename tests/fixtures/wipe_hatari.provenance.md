# wipe_hatari.ndjson -- how long the wipe after a match is

bd discr-1e1.4.1.22 (polish2). Hatari 2.6.1 only (ST cycle-exact, EmuTOS and
disk image as `screens.provenance.md`).

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/wipe_hatari.py \
        --work DIR --out tests/fixtures/wipe_hatari.ndjson --runs 2 --repeats 1

CHALLENGE against DOUGH from the floppy, MACDO idle; two boots (`run`), one
match per ending in each. `time_up`, `knock_out_win`, `fall_win`, `fall_loss`
poke the ending at the first loop iteration (`results_hatari.py`); `escape`
presses Escape a few seconds in; `escape_in_a_sound` writes what Escape writes
as a sample starts (`$a6e4`).

VBLs count from the loop's exit (`$97ea`): `steps`, the VBL each of the eight
steps is swapped in (`$12100`; it is on screen from the next, the same count as
`screens_transitions`); `clear`, the colours cleared (`$9802`); `next`,
`$11782`. `samples` is the sample player's interrupts (`$83d2`) in each
interval (exit to step 0, step to step, step 7 to the clear), `cycles` the
cycles from the exit to step 0 and from step to step.

A step's drawing fits in two frames (320512 cycles) with little to spare, so it
takes three when the sample player interrupts it. 20 VBLs with no sample, 28
with one all through. The poked endings have no sample left at the exit.

One record is off the rule: `escape` of run 1 has no sample and takes 21. One
step is 3 frames: the keyboard's interrupt, probably Escape going up while the
wipe runs (not traced). The app does not model it.
