# versus_fire.ndjson -- the fire that leaves a versus screen, in the match

bd discr-1e1.4.1.29 (menus10). Hatari only. The versus screens here are reached
from the menus (the one after a match is `result_fire.ndjson`'s `round_*`).

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/versus_fire_hatari.py \
        --work DIR --only CASE     # each case, up to three at once
    python3 scripts/versus_fire_hatari.py --work DIR --reuse

- Hatari 2.6.1, `hatari.cfg` with a joystick from keys in each port
  (`menu0_hatari.py`'s configuration), plain ST, 1 MB, floppy write-protected,
  at most 33000 VBLs a boot
- disk sha256 `d4944108a45f2210ffd486f15a5d62850427402bb3e93108127d9dc53db1bf1b`
- `etos512us.img` sha256
  `167f5f148419a684a3646519ef12cd7be00e1a35e10040358184f4d471e27da9`
- `versus_fire.ndjson` sha256
  `fc07bf9b9a33bf5e4c4b1ced0342e1ee4c32ecfbf51ce6cb9a8455b77057d14e`

Two boots a case, run in parallel with other cases, alike in every event. Two
further lone boots of `one_held_left` and `one_held_joy2` gave the same events
as the parallel ones (not kept).

A record: `two` two players, `keys` pressed once the versus screen waits,
`released` let go 8 VBLs later (before the screen is black). `events`:
`versus` `$93f6`, `report` `$83b8` (the handler has stored port 1's byte; a
change of port 0's makes none here), `versus_leaving` `$9410`, `match` `$9694`,
each `[name, $6c58, $6c59]`; `pass` is the top of the match loop (`$969e`),
`[name, $6c58, $6c59, [x, y, state, discs out]]` of player one, one where any of
these changed among the first 120 iterations. `vbls` counts from `match` and
`iterations` numbers the `pass` rows, one list a boot: the entrance can end an
iteration apart. Against the computer the loop is cut at 120 because its
disc reaches player one from about iteration 140 on, not alike in two boots.

| case | port bytes in the match | player one |
|---|---|---|
| `one_tap`, `two_tap` | `00 00` | enters and stands |
| `one_held`, `two_held` | `80 00`, all 120 iterations | enters and stands |
| `one_held_left` | `84 00` | enters and stands: no walk |
| `one_held_joy2` | `00 80`, player 1 does not see it | enters and stands |
| `two_tap_joy2` | `00 00` | enters and stands |
| `two_held_joy2` | `00 80`, the second player's | enters and stands |

The second player's record is not kept: what that player does with the byte is
not measured.
