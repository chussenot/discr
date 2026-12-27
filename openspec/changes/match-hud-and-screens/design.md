## Context

`disc-app` draws `hud.rs` strings in the default font and a text menu (`Screen::Menu`).

Confirmed for this design by disassembly (`disc-oracle --disasm`); offsets are into the
160-byte-line screen buffer at `$6aac`:

| Item | Routine | Source | Position (x, y) |
|---|---|---|---|
| Names, 8 chars | `$9a1a`, `$15214` | records `$6d18`, `$6d96` | (0,2), (248,2) |
| Scores, 2 digits | `$9970`, `$151d4` | `$6d12`, `$6d92` | (56,2), (304,2) |
| Timer, 2+2 digits | `$998c` | `$6c7c`, `$6c7e` | (136,11), (168,11) |
| Life meters | `$99b8`, `$152b2` | words `$6d16`, `$6d94` | (0,13), (240,13) |
| Disc icons | `$99d4`, `$150ae` | counts `$6d0c`, `$6d8c` | from (0,20), (304,20) |
| Bonus indicator | `$9a36` | `$6d1c`, `$6d9a` | (64,2), (208,2) |

Glyphs are 8 bytes each at `$c00` (digits, then letters from index 10); meter pictures are
reached through `$1533c` (entries from `$d20`); the disc icon is at `$ed0`. All are in the
`$800` segment of `PROGRAM.HA`, so the "no font recovered" gap is closed by reading code;
no pixel check has been made.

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

## Open Questions

- Owner: include `DISC.PCH` (not original)? Offer any non-original keys (for example Esc
  from game over)?
