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

## credits_held.ndjson -- what is still down when the credits are left

bd discr-1e1.4.1.24 (polish2). Same emulator and script:

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/credits_sampling_hatari.py --held --work DIR

`pressed` is `title` (the press that leaves the title) or `hold` (card 0 held);
`held_vbls` null means never released. `result` and `left_at` as above (VBLs
from card 0's first step), `then` which screen came: `characters` means the
menu took the same press (ONE PLAYER) with no further input. Two runs a case,
same `result` and `then`.

Joystick fire held from the title is seen at the first look; a tap on the title
is not. Space held from the title is not. The credits test the fire bit without
clearing it. `$6c58` was watched in two further runs (not kept): written once,
`$80`, at the press on the title, and a release while the program loads was
never written. Joystick 2 (`$6c59`) was not measured.
