# result_fire.ndjson -- fire held from a one player match into what follows

bd discr-1e1.4.1.27 (menus10). Hatari only.

    SDL_AUDIODRIVER=dummy xvfb-run -a python3 scripts/result_fire_hatari.py --work DIR

The committed file was written from boots made a case at a time, in two
parallel processes (`--only CASE`), then put together by the same script with
`--work DIR --reuse`, which boots nothing.

- Hatari 2.6.1, `hatari.cfg` with a joystick from keys in each port
  (`menu0_hatari.py`'s configuration), plain ST, 1 MB, floppy write-protected,
  at most 33000 VBLs a boot
- disk sha256 `d4944108a45f2210ffd486f15a5d62850427402bb3e93108127d9dc53db1bf1b`
- `etos512us.img` sha256
  `167f5f148419a684a3646519ef12cd7be00e1a35e10040358184f4d471e27da9`
- `result_fire.ndjson` sha256
  `25d18c6e54f52a3cad31bf76086908fbba0aafeb01853496301ce8ebacd46fa6`

**Poked, not natural play.** While the match runs the two score words are
written and the clock run out (`win`: player 1's 5 to 1; `loss`: 1 to 5);
`victory` writes `$6c60` = 15 as well, `last` writes `$6c9e` = 2 (the third
training stage). `escape` presses the key, no poke.

A record: `type` is the taps right from TRAINING on the game types (0 training,
1 challenge, 3 championship); `pressed_on` says whether `keys` went down while
the match ran or once the result screen waited; `released` that they went up 8
VBLs later, else they stay down. `events` are `[name, $6c58, $6c59, $6ca0]`:
`match_left` `$97ea`, `result` `$9510` (waits from here, fading in),
`result_leaving` `$952a` (fire seen and faded in), `result_left` `$9534`
(black), `victory`/`victory_leaving` `$9602`/`$961c`, `game_types` `$91be` (its
row is read from here), `game_types_chosen` `$91c2`, `opponents` `$8d06`,
`versus`/`versus_leaving` `$93f6`/`$9410`, `match` `$9694`, `report` `$83b8`,
where the handler has just stored a joystick byte. `vbls` has one list a run, counted from
the first of `result_leaving`, `victory_leaving`, `match_left` after the
joystick is set up.

Two boots a case, alike in every event and byte. VBL counts differ by a few:
the host presses the keys, and the floppy's loads vary.

| case | what follows |
|---|---|
| `win_tap`, `loss_tap`, `victory_tap` | released before the screen is black: the game types wait |
| `win_held`, `loss_held`, `victory_held` | the game types take it at their first look: TRAINING, its match |
| `win_held_from_match` | the result screen leaves as soon as it has faded in (24 VBLs), then as `win_held` |
| `win_held_joy2` | joystick 2 leaves the result; the game types read `$6c58` alone and wait |
| `win_held_right` | right and fire: the pointer moves, then CHALLENGE, and the opponents' grid waits |
| `round_tap`, `round_held` | a championship match won: no result screen; the versus screen waits, or leaves at once and the match follows with `$6c58` still `$80` |
| `escape_tap`, `escape_held` | no result screen; the game types wait, or take it: TRAINING |
| `training_stage_held` | the next stage's match, no screen |
| `training_end_tap`, `training_end_held` | no result screen; the game types wait, or take it: TRAINING |

The result screen is black about 100 VBLs (208 after the victory picture)
before the game types are read, **with Hatari's fast floppy, which these boots
had on**; at the drive's own speed it is longer (`result_pause.ndjson`). A
button let go during that time is a report, and is not taken.
