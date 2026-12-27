# dissolve_hatari.ndjson -- the phase of the opening dissolve's colour fade

bd discr-1e1.4.1.23 (polish2). Hatari 2.6.1 only (ST cycle-exact, EmuTOS and
disk image as `screens.provenance.md`).

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/dissolve_hatari.py \
        --work DIR --out tests/fixtures/dissolve_hatari.ndjson

A CHALLENGE against DOUGH from the floppy; three boots, one line each. `vbl`
counts VBLs from the one in which the fade in flag is set (`$12142`):
`colour7` is a new value of colour 7 seen after the handler's fade step
(`$82f4`), `swap` the dissolve's step k being swapped in (`$121aa`; it is on
screen from the next VBL), `seed` the frame counter being read (`$968a`).

The colours step at VBLs 3, 6, .. 18. The first step is swapped in at VBL 3 or
4 (it is chance: the step's drawing ends about on a frame's end), then one
every 4; the seed is 2 VBLs after the last, so 31 after the first swap in every
run.
