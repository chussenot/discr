# result_pause.ndjson -- the black after a result screen, floppy at its own speed

bd discr-1e1.4.1.25 (menus10). Hatari only.

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/result_pause_hatari.py \
        --work DIR --only CASE     # each case, up to three at once
    python3 scripts/result_pause_hatari.py --work DIR --reuse

- Hatari 2.6.1, `hatari.cfg` with a joystick from keys in each port, plain ST,
  1 MB, floppy write-protected, at most 60000 VBLs a boot. The harness starts
  with `--fastfdc on`; the script sends `hatari-option --fastfdc off` while the
  match runs, before it is ended.
- disk sha256 `d4944108a45f2210ffd486f15a5d62850427402bb3e93108127d9dc53db1bf1b`
- `etos512us.img` sha256
  `167f5f148419a684a3646519ef12cd7be00e1a35e10040358184f4d471e27da9`
- `result_pause.ndjson` sha256
  `2b6c0314cbb157c1bd68fc733989c3b761f6e504a14a813090b923e21f4fc261`

Matches are ended by the pokes of `result_fire.provenance.md` (or Escape).
Three boots a case, alike in every event and byte; the VBL counts are the
floppy's and differ, so all three lists are kept.

A record: `stick` is what the joystick does (`held` from the result screen on;
`let_go` 50 VBLs into the black; `press` tapped on the result screen and down
again 50 VBLs into the black; null: nothing), `events` `[name, $6c58, $6c59]`
from the last match's end to the next screen's first read (`two_round` and
`round`: the first match's end to its versus screen): `match_left` `$97ea`,
`wiped` `$980e` (colours black), `result`/`result_left` `$9510`/`$9534`,
`victory`/`victory_left` `$9602`/`$9626`, `game_types_fade`/`game_types`
`$91b0`/`$91be`, `credits_fade` `$11f94`, `credits_look` `$9564`, `versus`
`$93f6`, `report` `$83b8`. `vbls` counts from the screen black (`result_left`,
`victory_left`, or `wiped` where there is no result screen), one list a boot.

| from black to the next fade in | boots | VBLs | median |
|---|---|---|---|
| winner's screen, to the game types | 12 | 175-184 | 178 |
| victory picture, to the game types | 3 | 299-305 | 300 |
| two player winner, to the credits | 6 | 273-282 | 276 (first look 306-315) |
| Escape, to the game types (no screen) | 3 | 292-294 | 293 |
| training ended (no screen) | 3 | 290-295 | 294 |
| championship match won, to the versus screen | 3 | 243-245 | 245 |
| two players, to the second versus screen | 3 | 240-246 | 241 |

Not recorded: a tournament's winner screen (the same routine as the others), an
abandoned two player series.
