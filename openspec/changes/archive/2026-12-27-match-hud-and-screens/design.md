## Context

`disc-app` draws a text menu (`Screen::Menu`) and, at the start of this change, a text HUD
from `hud.rs` (replaced by `status.rs`, see "Findings (groups 1 and 2)").

Confirmed for this design by disassembly (`disc-oracle --disasm`); offsets are into the
160-byte-line screen buffer at `$6aac`:

| Item | Routine | Source | Position (x, y) |
|---|---|---|---|
| Labels, meter frames | `$123be` | `$fe6` | (0,2), 320x16 |
| Names, 8 chars | `$9a1a`, `$15214` | records `$6d18`, `$6d96` | (0,2), (248,2) |
| Scores, 2 digits | `$9970`, `$151d4` | `$6d12`, `$6d92` | (56,2), (304,2) |
| Timer, 2+2 digits | `$998c` | `$6c7c`, `$6c7e` | (136,11), (168,11) |
| Life meters | `$99b8`, `$152b2` | words `$6d16`, `$6d94` | (0,13), (248,13) |
| Disc icons | `$99d4`, `$150ae` | counts `$6d0c`, `$6d8c` | from (0,20), (304,20) |
| Bonus indicator | `$9a36` | `$6d1c`, `$6d9a` | (72,2), (208,2) |

Glyphs are 8 bytes each at `$c00` (digits, then letters from index 10); meter pictures are
reached through `$1533c` (entries from `$d20`); the disc icon is at `$ed0`. All are in the
`$800` segment of `PROGRAM.HA`, so the "no font recovered" gap is closed by reading code;
the pixel check is in "Findings (groups 1 and 2)".

The timer counts down in the VBL handler (`$81dc`-`$822e`), 50 frames a step. In the seed it
reads 04:58, which does not fit the manual's 2.5-minute match; `round-rules` owns this.

**What can be measured how.** The oracle runs from a match seed and stops at any disk
access, so it covers the match display only. Intro, menus, selection and end screens need
Hatari (`scripts/collect.py`, new scenarios): screenshots, palette, RAM dumps and, where the
code is resident, a new seed. `navigate_to_match` already walks title, one/two players,
first character, then opponent and mode. Where the menu code lives is not established:
`PROGRAM.HA` holds a file-name table listing OPTIONS.DAT and HEADS.DAT, while
`LAUNCHER.HA` plays the NSQ files. Task 3.1 settles this.

## Goals / Non-Goals

Goals: original display and screen sequence, pixel equality on static screens.
Non-goals: new menus, settings or localisation; mode rules and progression; sound.

## Decisions

1. The display is drawn into the render module's 320x200 frame, from `disc-core` state.
   It decides no value.
2. Screens are a plain enum with one draw and one update function each, replacing
   `Screen::Menu`; no UI framework.
3. The NSQ decoder is ported from `nsq_decode_frame` into `disc-assets`; frames are checked
   against hashes from the Python decoder.
4. Reference screens: as in rendering, commit state or step plus frame hash, not pictures.
5. `DISC.PCH` is not used unless the owner asks: the adaptation's notes say it was made by
   the adapter's conversion tools, so it is not part of the original disk.

## Risks / Trade-offs

- Hatari screenshots are 2x overscan and need cropping and palette matching
  (`reports/part13-sprites.md`); prefer RAM screen dumps.
- Hatari sessions depend on timing; earlier captures missed their window. Record scripts
  and savestates.

## Findings (group 3, measured on Hatari)

Full account: `docs/disc-notes.md`, "The screens outside a match". Records:
`tests/fixtures/screens_*.ndjson`.

- `LAUNCHER.HA` plays the two NSQ files; `PROGRAM.HA` draws every other screen.
  `OPTIONS.DAT` holds the menu graphics, `HEADS.DAT` the eight player records
  (name, points, two picture pointers), `DECOR00.DAT` is the backdrop of all
  front screens.
- There are 15 opponents and the grid has 16 faces: the sixteenth is the
  player's, placed by rank.
- There is no options screen, no game-over picture besides the winner's screen,
  and no drawn result.
- The selection screens are lit and blink: a capture fixes the animation phase
  (`AT` in `scripts/screens_hatari.py`). The pointer has 8 animation frames of
  5 VBLs, the lit face alternates every 4.
- For `game-modes-and-progression`: the tournament is four matches (manual:
  eight), points and ranks as in the notes, `HEADS.DAT` is written back with
  them (code-read), abandoned and two-player matches give no points.
- For `disc-assets`: the original's `DECOR00` picture is what
  `backdrops.ndjson` hashes for opponent 0.

Not recorded: the dissolve transitions and fades between screens (group 5 and 6
will need them measured or ruled out of pixel equality), the knockout and fall
endings' own path to these screens, the disk-error screen (`$1558a`).

## Findings (groups 1 and 2, measured on the oracle)

Records: `tests/fixtures/hud_frames.ndjson`; the code is `disc-app/src/status.rs`.

- The whole display is bit plane 2 of lines 0-39. `$123be` (labels `TIME`, `:` and the
  meters' frames) and `$9a1a` (names) draw once at a round's start into both buffers;
  `$9970`, `$99b8`, `$998c`, `$99d4`, `$9a36` draw on every pass of the main loop.
- Retracted from the table above as first written: the right meter is at x 248, not 240;
  player 1's bonus picture at x 72, not 64.
- Disc icons are the discs a player **has** (`$6d0c`, `$6d8c`), not those held: a throw
  changes nothing. `$99d4` then blanks up to the two players' total.
- Bonus pictures are captions: POWER, SPEED, SPECIAL, SHIELD, MASTER. Nothing shows the
  time or uses left.
- **ST bug:** `$15214` takes `$37` from each character, so `7`, `8` and `9` would show as
  `0`, `1`, `2`. No name holds a digit.
- The recreation redraws the labels and names every frame. The original does not: were a
  sprite to cross them they would stay damaged until the next round. No recorded frame
  shows that.
- Not in the recreation: the game's title line (training stage, tournament match), which
  is not the original's, is now below the picture.

## Findings (group 4)

- All 86 frames decoded by `disc-assets` equal the screens recorded on Hatari and the
  Python decoder's. The logo is shown with the file's colours; the title with sixteen
  words of `LAUNCHER.HA` at `$2f32`, not with its own palette records.
- The group 3 times were taken at 60 Hz: the repository's TOS is a US build and
  `LAUNCHER.HA` never writes `$ff820a`. A European ST runs it at 50 Hz.
- Time on screen, measured flip to flip at 50 Hz (`screens_opening_flips.ndjson`): logo
  frame 0 10 VBLs, the rest 6; title frames 3 to 8, but frame 0 51 and frame 49 49, so
  a turn is 403 VBLs. The times of `screens_opening.ndjson` (end of one turn of the
  loop to the next) miss the long frames: they never timed title frame 0.
- The original holds the last logo frame about 1030 VBLs while it reads `50.NSQ` from
  the floppy, and loads again after the title. The recreation does not reproduce disk
  time.
- The requirement's seven credit cards are not in tasks 4.1-4.2 and are not drawn:
  they are `PROGRAM.HA`'s (`$9536`, `DISC.DAT`, `GENERIC.DAT`) with a dissolve. Leaving
  the title goes straight to the menu. (Group 4's state; group 5 draws them.)
- The opening is silent until original-audio group 5.

## Findings (group 5)

The layouts are in `docs/disc-notes.md`, "The front screens, decoded"; the code
is `disc-app/src/front.rs` and `front/show.rs`.

- Every recorded menu, grid, versus and credit screen is reproduced exactly
  (screen hash and palette), and the credit cards' dissolve step by step
  (`screens_dissolve.ndjson`, recorded for this group).
- The opponents' records from `$77de` are built at start-up (`$9810`), not
  stored: names at `$9852`, points at `$990a`, pictures by index.
- The fades between screens are the match's fade routine and are implemented
  from the code and `palette_fade.ndjson`; their length in the original's
  menus was not timed.
- The versus screen's and credits' decisions on input are code-read. On the
  credits a key or fire pressed during the dissolve takes effect at the hold
  (the original misses a tap released before it).
- The winner's screen is group 6's: until then a two player series, abandoned
  or won, ends on the front end's text banner.
- Escape while paused: the original's pause loop (`$1208a`) only ends on P, so
  Escape cannot act before it (code-read). The recreation abandons at once; not
  changed here. (Changed in group 6.)

## Findings (hatari2: endings)

`results_hatari.ndjson` (Hatari, poked endings) measures what group 3 had read
in the code only: a win not by time-up gives 1/4 of the opponent's points and a
knock-out or fall loss costs 1/8 of one's own, against 1/8 and 1/4 by time-up;
a championship loss costs nothing. If both floors go at once the first side
wins. `disc_core::career` already did all of this; nothing changed.

## Findings (group 6)

Records: `screens_{results,tournament,championship,two_players}.ndjson` (group
3), `screens_transitions`, `screens_pause_escape`, `end_frames`,
`results_hatari` (`energy_win`, `tournament_loss` added). Full account:
`docs/disc-notes.md`, "A match's end and the dissolves".

- The winner's screen (`$942c`) and the victory picture (`$95ac`) are the only
  screens after a match; every recorded one is reproduced. There is no game
  over picture. "Three" in task 6.2 is read as win, loss and the level match,
  which has no screen.
- "Fade" at a match's opening was wrong: the court dissolves in (`$12126`)
  while the colours fade, and is dissolved away on the exit (`$12092`).
- Task 6 needed no rule in `disc-core`.
- Escape does nothing while paused (measured; was code-read).
- A match's last frames equal the original's: a player whose end sequence is
  over is not drawn there either.
- Not timed: the fade out of the versus and result screens before what
  follows, and the floppy's loads (not kept).

## Open Questions

- Owner: include `DISC.PCH` (not original)? Offer any non-original keys (for example Esc
  from game over)?
- Owner: keep the floppy's pauses in the opening? (Not kept.)

## Findings (polish1: when the credits look at the controls, bd discr-1e1.4.1.20)

* `$9568` tests `$6c56` and bit 7 of `$6c58`/`$6c59` once a VBL, 200 times,
  from VBL 9 after the card's first dissolve step. `$6c56` is the scancode of
  the last key that went down and is cleared by any release, so both are
  levels and a tap that ends before VBL 9 is never seen
  (`credits_sampling.ndjson`, Hatari). The app latched such a tap; it no
  longer does.
* Differs from the original by construction: the app has no floppy load
  between the title and the credits, so a key held from the title for the
  first half second is not counted (the app's mirror starts empty).

## Findings (polish1: the fades between front screens, bd discr-1e1.4.1.21)

* Measured on Hatari (`front_fades.ndjson`, 19 changes of screen). The fades'
  steps were already the handler's; the app now also keeps the black of the
  changes where the original only draws (9, 3, 14, 13 VBLs), with the controls
  held back, and starts a front screen's first fade with the handler's counter
  at rest (2), which the app had at 0 (2 VBLs early).
* **Open (owner)**: the black of the changes that load from the floppy (96 to
  276 VBLs, varying between runs) is not reproduced, like the decision still
  open for the logo hold (bd discr-1e1.4.1.15).
* Seen, not changed: the match's opening dissolve starts its colour fade with
  the counter at 0 (`transition::Dissolve`), while the recording's changes into
  a match show the first step two VBLs after the flag.

## Findings (polish2: the length of the exit wipe, bd discr-1e1.4.1.22)

* Hatari (`wipe_hatari.ndjson`, 12 exits, six endings): 20 VBLs
  after a time-up, knock-out or fall with no sample left; up to 28 with a sample
  playing all through (Escape as a sound starts). A step takes 2 VBLs, 3 while
  the sample player interrupts it; the first comes at 3, or 4; the colours are
  cleared 3 after the last. The app models exactly this (`transition::Wipe`,
  `Sfx::busy`).
* Not modelled: another interrupt pushing a step over (once in the 12
  exits, after an Escape).
* The 26-27 of the ST-timing oracle recordings is not the original's on Hatari:
  the oracle counts a wipe step at just over two frames with no interrupt from
  the sample player. A difference in the oracle's CPU time, not looked into
  here.

## Findings (polish2: the opening dissolve's colour fade, bd discr-1e1.4.1.23)

* Not a bug; no behaviour changed. This retracts polish1's "Seen, not changed".
  Hatari (`dissolve_hatari.ndjson`): the flag is set, the colours first step 3
  VBLs later (the handler's two), and the first dissolve step, whose drawing
  takes as long, is swapped in 3 or 4 VBLs after the flag. The app's dissolve
  starts at that swap, so a counter already run down (0) puts the colour steps
  where the original has them when the swap is at 3; at 4 the original's are
  one VBL earlier. A counter of 2 would be 2 VBLs late.
* The seed is read 31 VBLs after the first swap in every run (`IN_VBLS`).

## Findings (polish2: what is held past the credits, bd discr-1e1.4.1.24)

Hatari (`credits_held.ndjson`). This retracts polish1's "a key held from the
title for the first half second is not counted" for what differed.

* A key held from the title is not counted by the original either: `$6c56` is
  only written when a key goes down.
* Joystick fire held from the title is: `$6c58` keeps `$80`, and the first card
  is left at its first look. The app had settled it away. A tap is not counted.
* The credits `btst` the fire bit and leave it, so a fire still down when the
  main menu reads it chooses ONE PLAYER. The app had consumed it.
* In the app Space is also a fire key. On the credits, and while held past them
  or the title, it is now a key only, as the ST's is.
* Seen on Hatari, not reproduced: a release during the load after the title is
  lost. Not measured: joystick 2; fire held from a result screen into the
  credits of a two player game (the app settles it, the code suggests the
  original would count it).

## Findings (misc8, bd discr-0pr): the opening's two screens

Disassembly of `LAUNCHER.HA` (its segment at `$1000` laid over a seed,
`disc-oracle --disasm 0x2c3e 160`): a turn of the logo loop calls `$1048` at
`$2cb4` into the hidden screen, swaps and flips (`$2cc8`-`$2cfa`), restores
the frame number (`$2d12`) and calls it again at `$2d32` into the other. The
title loop does the same (`$2dc0`, `$2e2e`). Both screens receive every frame
in order, so one screen decoded in order is what is shown; no frame k-2 deltas.
The buffer read at `$2d50`/`$2e32` is the one flipped to. All 36 logo and 50
title frames are compared with those Hatari hashes by
`disc-assets` `tests/nsq.rs::every_frame_matches_both_references` and, for what
the player draws, `disc-app`
`opening::tests::the_logo_and_the_title_play_with_the_original_s_timing`.

## Findings (misc8, bd discr-1e1.4.1.26): held controls

Hatari, a joystick in each port (`joy2_held.ndjson`): joystick 2's fire does
not leave the title (LAUNCHER keeps joystick 1's byte alone); held into the
credits it leaves card 0, the player count does not read it, and the second
player's grid takes it with no new report. A fire held from a two player result
screen leaves card 0 too, and joystick 1's then chooses ONE PLAYER. The app
took every held key as read when a menu screen opened, so neither a fire held
from the title nor from a result was seen: it now keeps the byte for the
credits (`Menus::open_with`). Open: the original's result screen leaves the fire
bit set for the menus after a one player match too (`$9514`); not measured, the
app still does not take it. The keyboard's port 1 takes either player's keys on
the menus, so player two's keys act there as joystick 1 as well.

A wipe with no sample: steps 1 to 7 end their drawing some 120 cycles before
the frame does, so one byte from the keyboard processor (any key or joystick,
down or up) makes the step three VBLs (`wipe_keys_st.ndjson`). The "off the
rule" Escape exit of 21 VBLs was Escape going up. `Wipe::vbl` takes the report.

## Findings (menus10, bd discr-1e1.4.1.27): fire held from a one player match

Hatari (`result_fire.ndjson`, 16 cases). The screens after a match test the
fire bit and leave it (`$93fa`, `$9514`, `$9606`), and no code between the
match and the menu clears it.

* Held from a result screen (win, loss, victory): the game types take it at
  their first look, so TRAINING starts with no new press. A direction is taken
  too (right and fire choose CHALLENGE). Let go before the game types are read
  (the floppy takes about 100 VBLs after the screen is black), they wait.
  Joystick 2's fire leaves the screen and is not taken: `$916c` reads `$6c58`.
* Held from the match: the result screen leaves once faded in; a versus screen
  between the matches of a game does too. Escape and the end of training lead
  to the game types, which take it; the next training stage just follows.
* The app settled the fire away on the menus and wanted a new press on the
  screens. It now does as above (`MatchState::poll_card`, `versus_left`,
  `menus_after`). A fire the match itself took stays taken: that the screens
  see the cleared bit is code-read (one byte), not measured on Hatari.
* **Open (owner)**: the app has no floppy load after a result, so a fire still
  down when its fade out ends (about half a second) starts TRAINING, where the
  original needs about two and a half. Reproducing the pauses is the decision
  already open for the logo hold.

## Findings (menus10, bd discr-1e1.4.1.29): the versus screen from the menus

Hatari (`versus_fire.ndjson`, one and two players, 8 cases). `$93fa` leaves the
fire bit set: held into the match, `$6c58` (or `$6c59`) still reads it on every
one of the first 120 iterations; let go before the screen is black, the byte is
0. Player one does nothing with it on entering or standing (with left held
too, no walk); what it does once a disc arrives was not recorded. The app
took the held keys as read when the screen was left, so the match began with an
empty byte. It now leaves the controllers alone there and follows them while
the screen is up (`MatchState::card_frame`).

## Findings (menus10, bd discr-1e1.4.1.25): the floppy's black after a result

Owner's decision: reproduce it after a result screen only.

* Hatari with the floppy at its own speed (`result_pause.ndjson`, 33 boots):
  winner's screen to game types 178 VBLs (175-184), victory picture 300
  (299-305), two player winner to the credits 276 (273-282). Medians. This
  retracts the 100 VBLs of the section above and of `result_fire.ndjson`,
  recorded with Hatari's fast floppy.
* Reports are stored through the load: a fire let go in it is not taken.
* In the app (`Menus::load`): the screen is black, nothing reads the controls,
  the frame counter runs and each byte follows its controller. A tap, or Escape
  pressed and let go, leaves nothing. No music or sound runs there to stop, and
  `Tab` is a match's key.
* Left as they were: the blacks where no result screen is shown (Escape 293,
  training 294, next versus screen 245 and 241) and before the result screen
  (about 242; 154 before the victory picture).
