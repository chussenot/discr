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

One record is off the rule: `escape` of run 1 has no sample and takes 21. It
is Escape going up, measured below.

## wipe_keys_st.ndjson -- the keyboard's interrupts in a wipe

bd discr-1e1.4.1.26 (misc8). The same script and emulator, three times each:

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/wipe_hatari.py --keys \
        --work DIR --out tests/fixtures/wipe_keys_st.ndjson --runs 1 --repeats 3

`escape` as above; `keys`, a match ended by the clock with the A key going down
and up all through the wipe; `joystick`, the same with joystick 1's right.
Also in a record: `keys`, `[steps swapped before, frame]` of every byte handled
at `$8370`; `joy`, of every joystick byte (`$83b2`); `slack`, the cycles from
each step's swap to the VBL it then waits for.

With no sample, steps 1 to 7 have 104 to 144 cycles of slack (the first has
some 60000): one byte of the keyboard processor during the drawing and the
step takes three frames. Escape goes up in frame 8 and the wipe takes 21; with
reports all through it takes 27. A step takes three at most.
