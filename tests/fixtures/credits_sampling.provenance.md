# credits_sampling.ndjson -- when the credit cards look at the controls

polish1 (bead discr-1e1.4.1.20). Hatari only (EmuTOS and disk image as
`screens.provenance.md`).

    xvfb-run -a python3 scripts/credits_sampling_hatari.py --work DIR

Each case is one boot: space leaves the title, then a key (ST space,
`hatari-event`) or joystick fire is pressed and released during card 0, timed
on the program's own instructions, at real speed. Both of two runs of every
case agreed on the result; the VBL of an input can differ by one.

Times are VBLs from card 0's first dissolve step (`$12000`, D5 = 7).
`down`/`up` are when the program's keyboard handler stored and cleared `$6c56`
(`$837c`, `$83b0`), or its joystick byte was stored (`$83b8`); `first_sample`,
`last_sample` and `samples` are the passes of `$9568` (D1 199 down to 0);
`card1` is the next card's first step; `left_at` the exit `$95a0`.

A card is looked at 200 times, once a VBL, from VBL 9 to 208, and `$6c56` and
the joystick bytes are levels: a tap that ended before VBL 9 is never seen.
