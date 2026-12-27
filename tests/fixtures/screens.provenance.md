# screens_*.ndjson -- the screens outside a match, recorded on Hatari

match-hud-and-screens group 3 (bead discr-1e1.4.1.3). Hatari only: all of
these screens touch the floppy, where disc-oracle stops, so nothing here has a
second witness. No picture or dump of the game is committed: hashes and small
facts.

## How

    python3 scripts/screens_hatari.py scenarios/screens_<name>.yaml --work DIR

Each scenario boots from the floppy image, drives the game with joystick 1
(XTEST), ST keys (control socket) and, for the second player, writes to
`$6c59`. Each scenario ran twice, in two Hatari processes, and the fixture was
written only because both runs gave the same screens.

- Hatari 2.6.1, `hatari.cfg` of this repository, `--machine st --memsize 1`
- disk `Disc (1990)(Loriciel)[cr Exo-7].st`, sha256
  `d4944108a45f2210ffd486f15a5d62850427402bb3e93108127d9dc53db1bf1b`
  (a cracked image: the EXO-7 text screen before LORI.NSQ is the crack's, not
  the game's)
- TOS `etos512us.img` (EmuTOS 1.4), sha256
  `167f5f148419a684a3646519ef12cd7be00e1a35e10040358184f4d471e27da9`
- floppy write-protected, so HEADS.DAT is never written back

## A record

- `tag`: the step of the scenario.
- `screen`: sha256 of the 32000 bytes of the shown buffer (`$6ab0`; in
  LAUNCHER, the buffer in `$12a4`), taken when the program reached a chosen
  instruction (`AT` in the script), not after a delay.
- `palette`: the 16 ST colour words the screen is shown with, once any fade has
  ended (`$156fc`; in LAUNCHER, at `($2e8a)`). A match frame also has the two
  other line bands (see the frames fixtures): not recorded here.
- `state`: `$6ca0` mode, `$6c96` two players, `$6c60` opponent, `$6c84` round,
  `$6c9e` training stage, `$6c9a`/`$6c98` two-player wins, the names and point
  words of the two records `$6d18`, `$6d96`.
- `vbls` (opening only): VBLs since the capture before, one value per run.
  They agree within one.

## screens_opening_flips.ndjson

    python3 scripts/opening_flips_hatari.py --work DIR

Same emulator, image and TOS as above, except that the script writes 2 to
`$ff820a` once LAUNCHER runs: the US TOS leaves 60 Hz, a European one 50 Hz, and
LAUNCHER does not set it. The other screens_opening/skip records were taken at
60 Hz; screens and palettes do not depend on it, `vbls` does. A breakpoint on each flip of the logo
and title loops (`$2cfa`, `$2df6`: the palette copy after the wait for the VBL)
prints the frame and the VBL count. `vbls` is how long the frame stayed on
screen: two values for a logo frame (one per run), four for a title frame (two
turns of the loop in each of two runs). `logo35_to_title00` is the time the last
logo frame stays up while `50.NSQ` is read, one value per run. The script writes
the file only if each frame's values are within one VBL of each other.

`vbls` of screens_opening.ndjson is something else: the VBLs between the ends of
two turns of a loop.

## Pokes

| scenario | written | why |
|---|---|---|
| results, tournament, championship, two_players | scores `$6d12`/`$6d92`, clock `$6c7c`/`$6c81` at `$969e` | ends the match by time-up; no scripted input wins one |
| training | clock only | as above |
| tournament, championship | `$6c60`, `$6d96` at `$9628` | the tournament draw is random; championship jumps from opponent 2 to 15 |
| pause | `$6c57` at `$969e` | freezes the same frame in every run |
| two_players | `$6c59` | joystick 2 |

Endings by a knock-out or a fall, and the points of a lost match, are in
`results_hatari.ndjson` (its own provenance).

## What each shows

| fixture | shows |
|---|---|
| `screens_opening` | the 36 LORI.NSQ frames, the 50 50.NSQ frames, the 7 credit cards, with timing |
| `screens_skip` | what skips logo (nothing), title (Space, fire) and credits (a key) |
| `screens_menus` | main menu and cursor limits, each of the 8 characters lit and chosen, the mode row, Escape |
| `screens_opponents` | each of the 15 opponents lit, each versus screen, Escape from a match |
| `screens_results` | CHALLENGE won, lost, drawn; the ranked grid; CONTINUE / RESET |
| `screens_tournament` | four rounds, their versus screens, won and lost |
| `screens_championship` | first two versus screens, lost, last match, victory picture |
| `screens_training` | three stages and the return to the mode row (no screens of their own) |
| `screens_two_players` | both selections, versus with ADVANTAGE, winner, split pair, abandon; a series won by the second player, and abandoned level (0-0, 1-1) |
| `screens_pause` | the frozen frame, keys that do not resume it, abandon |

`screens_dissolve.ndjson` has its own provenance file.

## screens_transitions.ndjson

match-hud-and-screens group 6 (beads discr-1e1.4.1.7 and .8): the dissolve that
opens a match (`$12126`) and the wipe that closes it (`$12092`), a challenge
against DOUGH ended by the clock at its first loop iteration.

    python3 scripts/screens_hatari.py scenarios/screens_transitions.yaml --work DIR

A record at `$121aa` (`in_stepN`) or `$12104` (`out_stepN`) is step N just
flipped to; `seeded0` is the first loop iteration, `exit0` the loop left
(`$97ea`), `after0` the return from the wipe (`$11782`). `vbls` is the VBL
count since the record before, one value per run. `shown` is the sixteen colour
registers at the hit; `palette` is the table they are faded to. The hit is at
an arbitrary raster line, so `shown` of a match frame may hold a band's colours
(`exit0`). `exit0` has no screen hash: the opponent's place at the exit differs
between runs.

Shows: the dissolve's eight steps of 4 VBLs, fading in from black by itself (the
match is seeded 2 VBLs after the last); the wipe's first step 3 VBLs after the
exit, a step every 2, the last black, and the colours cleared 3 VBLs after it,
20 after the exit.

## screens_pause_escape.ndjson

    python3 scripts/screens_hatari.py scenarios/screens_pause_escape.yaml --work DIR

(bd discr-1e1.4.1.19) Escape pressed while paused: `paused_after_escape` is the
pause loop `$1208a` still, and after P the match loop runs on (the clock of
`after_resume` is behind that of `before_resume`, the mode byte is set). The key
is neither acted on nor kept. The match frames' hashes are left out or not used.
