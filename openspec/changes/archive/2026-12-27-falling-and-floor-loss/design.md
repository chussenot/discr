## Context

disc-core has no handlers for states 13, 14, 22, 24-26, 28-31, nothing reads
the walk probe, `Collapse` carries no bank and `TILE_CELLS` is 16.

Confirmed for this change by disassembling `seeds/match_challenge.seed` and
reading its memory (code read unless noted):

- After the passes of each main-loop iteration, `$96d0`/`$96d4` run `$10f16`
  and `$c76c`: recompute the cell (+4 when row > 14 for player 1, <= 58 for
  player 2), skip states `$15`,`$16`,`$1d`-`$1f`, and if the walk copy's type is
  0 set state `$1f`, a falling sequence and a hook.
- `$10dda`/`$c69a` set the faller's down flag and the other's round-over flag,
  and at the end of the sequence add to the death count `$6c83` (`$10aba`).
  `$9746`-`$975c` ends the round on that count. This reconciles the notes: the
  "reset" seen in Hatari (training, one death ends it) is the round ending.
- Lateral walk into an empty cell: if not the side column and the next cell
  stands, jump (21 left, 22 right); else step back and stumble (13 left, 14
  right). 13/14 fall if the direction is still held and x is not 8 / 152. State
  14 is therefore not a "right+fire wind-up" as noted earlier.
- Depth: up clamps at 25 into state 24, down at 2 into 25; each falls if the
  direction is held. 29/30 move sideways and in depth together.
- `$d2` from the probe only holds the walk animation (see
  live-opponent-animation).
- Banks: `$7596` hp entries 0..16 = 0,5,4,4,5,4,4,4,4,1x8; `$7616` =
  1,5,4,4,5,4,1,4,4,1x8. Far entry 16 is the same word as near entry 0; near
  entry 16 is `$7696`. `$10f16` indexes `$761e + 8*(cell-1)`, so cell 16 is
  real. The earlier "17th word is not a tile" conclusion is wrong.
- bonus_code1 f42: player 1 stumbles (13) at x 8 and recovers.

## Goals / Non-Goals

Goals: holes matter, on both sides, as the original does.
Non-goals: round restart, score, winner screens (round-rules); side-wall impact
effect `$aae8` (faithful-arena-rendering); falling sound (original-audio);
destroying all tiles as a win condition unless it falls out of the above.

## Decisions

- Banks hold indices 0..16. Keep two arrays of 17; index 0 of near and 16 of
  far alias in the original. Make that alias explicit only if a recording shows
  a write through it.
- `Collapse` records its bank. The far claim site is read first; if the
  original really writes a near copy, follow the original and revise the spec.
- The floor check is a post-pass step in `tick_frame`, per outer iteration,
  before `collapse_step` in the original's order (`$96b6` then passes then
  `$96d0`).
- The death count and flags live where `down`/`round_over` already are; add only
  the counter. round-rules consumes them.
- Recordings: scripted oracle runs. Holes are made in play (player 2's side by
  player 1's discs needs player-one-offense; otherwise by editing the seed's
  walk copies in a local copy, noted in provenance).
- Traces gain the 17th entry; old 16-entry traces stay valid.

## Risks / Trade-offs

- The oracle stops at disk access; a round-ending fall may be traceable only up
  to the exit. That is enough for the fall itself.
- A poked seed is not natural play; confirm one fall in Hatari.
- Widening the banks touches every fixture reader and the front end's layout.

## Open Questions

- ~~Does the far-wall destroy claim a far walk copy?~~ Yes, see Findings (group 2).
- ~~What enters states 24/25 other than the limit clamp?~~ A hole, see
  Findings (group 5). What 28 does is still open; 26 is the winner's.
- ~~Which hook runs during a fall and does any of it affect game state?~~ See
  Findings (group 3).

## Findings (group 1)

- The shared words are stored once, as `tiles_far[16]`; `tiles[0]` is unused.
- They are written by match setup (`$9e92`, far entry 16) and, by code reading
  only, by the far-wall collapse of tile 8 (`$a15a` claims `$75d6 + 64`). No
  recorded run writes them. The second answers part of the first open question:
  the far claim targets `$75d6 + d5`, the far walk copy (group 2 to record).
- Cell 16 now exists, so until group 2 a far destroy of tile 8 clears the near
  bank's cell 16, as far destroys of other tiles already clear near copies.
- Traces with a 16-pair `grid` do not record near entry 16; they are seeded
  (1,1) while tile 8 stands. Group 3's fixtures need the 17-pair form.

## Findings (group 2)

- The far bank has its **own four slots**: `$a13a` claims `$775e`..`$778e` and
  stores `$75d6 + d5`; `$a1f0` advances them (`$96ae`, once per outer
  iteration, before the near advance at `$96b6`). The advance `$14980` is the
  same state machine as `$14ba4`. So a slot's bank is its pool:
  `GameState::collapse` (near) and `collapse_far`. Eight tiles can be
  collapsing at once, not four.
- `tests/fixtures/farhit.ndjson` (oracle only, poked seed) destroys far tile 8:
  the clear lands on `$7616`, `tiles_far[16]`. The alias needs nothing explicit:
  `tiles[0]` is still never written.
- Read, not modelled: a slot whose `+$02` word is non-zero takes `$14aa4`
  (far) / `$14c80` (near), which writes that word back into the walk copy. Both
  claims store 0. No other writer was found (discr-1e1.2.2.7): the only
  instructions in `$8000`-`$20000` of the seed that address either pool are the
  two claims (`$a13a`, `$a388`), the two advances (`$a1f0`, `$a4be`) and the
  round's clear of the busy bytes (`$a20a`). Code read and a word scan only; a
  write through a register pointing elsewhere would not show. Not modelled.

## Findings (group 3)

- `tests/fixtures/fall_p1.ndjson` and `fall_p2.ndjson` (oracle only, poked
  seeds): state 31 starts on the row the walk copy is cleared; the lost and won
  flags one row later; `finished` reaches 2 about 250 rows later.
- The hook is chosen by the faller's row (`$138e4`/`$1334a`,
  `$14324`/`$1455c`). All draw. Their one game effect is counting `+$0b` down
  from 2 to 0 after the end sequence, which stops the player being dispatched
  (`$10eb2`). Modelled as `Player::end_done`.
- A match ends on two finished sequences, so this group also had to model the
  winner's state 26 (`$f122` / `$abd0`); without it `finished` stops at 1.
- A dead player (state 23) whose floor then vanishes also enters state 31
  (the check does not skip state 23): code reading only, not recorded.
- The fall's sound cue (`$6c5c` priority 5 or 4) is not modelled.
- Confirmed once in Hatari (`tests/fixtures/fall_hatari.ndjson`,
  discr-1e1.2.2.8): state 31, the flags, then the two finished sequences, in
  the oracle's order. The gap recordings are still oracle-only.


## Findings (group 4)

- `tests/fixtures/gap_*.ndjson` (oracle only, poked seeds) agree with the code
  reading on every row, both players: a jump, a stumble and a fall out of a
  stumble. Not compared with Hatari.
- A jump is 72 units from the walk's first cell, 54 otherwise. Nothing tests the
  floor in states 21 / 22; the check runs again on landing.
- The fall out of a stumble is not the floor check's: the stumble moves the
  player 2 units over the edge and loads its own sequences. The won flag is
  still set only once the falling handler has run.
- A stumble at X 8 / 152 never falls (discr-1e1.2.2.6 is this change's).
- A disc hitting a jumper (21, 22) leaves the state; one hitting a stumbler
  (13, 14) knocks it down (`tests/fixtures/hit_*.ndjson`, discr-1e1.2.2.10), as
  `player::hit_test` already did.

## Findings (group 5)

- `tests/fixtures/drop_*.ndjson` (oracle only, poked seeds) replay to their last
  row. Not compared with Hatari.
- States 24 / 25 are entered by the row limit and by a hole straight ahead; the
  pass that enters them runs the tail (the sideways stumble's does not).
- Only the edge facing the opponent gives way: player 1 falls off row 25 and
  never off row 2, player 2 off row 50 and never off row 69.
- Diagonal jumps: 18 passes, 2 units of X each. Player 1 moves a row per pass,
  player 2 a row per cell of the sequence, without clamps.
- **ST bugs** kept: player 2's up-left test reads player 1's hp records 1 to 3
  (`cell + 3` for `cell - 5`); its down tests read its own hp records, not the
  walk copies; player 1's up-right from cell 12 or the far row stumbles sideways
  without asking whether only the row changed.
