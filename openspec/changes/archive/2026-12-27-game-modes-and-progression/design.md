## Context

`disc-app` has `Mode::{Training, Challenge}` and an invented round/best-of flow. The
original's flow is main loop `$805a`-`$8072`: menus `$8c10`, setup `$116ac`, match
`$9628`, progression `$11782` (returns non-zero to go back to the menus).

State: `$6c96` two players (set at `$90a6`); `$6ca0` type (1 training, 2 challenge,
3 tournament, 4 championship; 0 once a match was abandoned); `$6c60` opponent (1 WEIRD .. 15 EAGLE, 16-18 training);
`$6d18`/`$6d96` character records (32 bytes, name, rating word at +8); `$6c9e` stage;
`$6c84` tournament match; `$6c86` drawn opponents; `$6c98`/`$6c9a` series wins;
`$6cad` player one won; `$6c82` time expired; `$6d14` player one's points in the
current match, in binary.

Read for this change (disassembly of `seeds/match_challenge.seed`): every address
above; tables `$6716`, `$6296` (EAGLE row matches the wall values seen in recorded
matches), `$11542`, `$77de`, `$79be`, `$990a`; menu labels rendered from depacked
OPTIONS.DAT. The progression and in-match training rules have since been run (see
Findings); the menus have since been checked on Hatari (Findings, task group 4).

## Goals / Non-Goals

**Goals:** the original's modes, settings and progression, deterministic in `disc-core`.

**Non-Goals:** screen appearance (`match-hud-and-screens`); round and match end rules
(`round-rules`); saving ratings to disk (no such code found).

## Decisions

- New `disc_core::career` (name free): roster, the four tables, a `Career` state
  machine `next(match_result) -> Option<MatchSetup>`. The front end only shows it.
  The per-opponent tables `$6716`/`$6296` and match set-up belong to `round-rules`; this
  change only chooses the opponent number and ratings passed to it.
  `disc-app/src/round.rs` `Mode`, `GAME_OVER_ROUND_WINS` and `Match` policy go.
- Roster and strength table are transcribed constants, as `ai/tables.rs`, checked by a
  test against bytes dumped from the original's RAM.
- Random draws (`$11716`, `$11744`) take the PRNG byte and stride as inputs, as the AI
  does: `$6c5d += $6ab5`, `& 15`, reject 15 and already drawn.
- Validation is against `tests/fixtures/modes*` (`scripts/mode_probes.py`):
  `disc-oracle --call` on the choice, strength, progression and training routines,
  and one whole training session. The end branches of `$11782` enter a screen
  (`$942c`, `$95ac`) that the probe stubs out; the rating is written before it.
- Manual versus executable: follow the executable. INSTRUCT.TXT also says "Exit to
  DOS", so it likely describes another version.
- Until the original screens exist, the app shows plain text menus with the same
  choices.

## Findings (task group 1)

Fixtures `tests/fixtures/modes{,_training}.ndjson`. Oracle only. The `$116ac`,
`$11684` and `$9e92` set-up per opponent was already recorded (`match_setup`).

- **Confirmed**: tournament is four matches, drawn without repeats; championship
  is opponents 1..15 (WEIRD to EAGLE) until a loss; training runs opponents 16,
  17, 18 whatever the results; strength follows `$11542` on both sides; arenas
  repeat every four opponents.
- **`$6d14` is player one's points** of the match: `$9938` is
  `addq.w #1,$6d14` before the two-digit score. Setup clears it (`$1150e`),
  `$11782` adds it to the rating after each training stage. It was the only
  writer in a three-stage run.
- **A loss costs rating only in challenge.** Tournament and championship leave
  at `$11846` / `$118e0` when `$6cad` is clear; their penalty branches
  (`$11886`, `$11920`) are unreachable. The spec had said otherwise.
- **Champion** is rating `$4010` (16400): above the range, so matches skip it and
  the tournament bonus does not apply. Training caps at `$3fff` and so takes the
  title away (**ST bug**).
- **Training protection**: `$9a52` gives both sides code 4 with 5000; `$81dc`
  counts it down only while the clock runs and not after time-up. Hits score
  but take no energy. A claimed mark gives no code, so it keeps the protection.
  A fall still ends a stage.
- **Racket point** (`$110d6`): training, stage index 2, the opponent's disc.
- **Marks** (`$9c52`): stage index 0 only; code 10, one of the eight cells, 250
  frames, flagged on both walls. Other stages spawn nothing and draw no random
  number.
- **Two players draw a random opponent** (`$11716`); it sets arena and clock.
  The second record pointer is the second player's character (`$9022`,
  code-read). This refutes round-rules' "two players use opponent 1": that
  probe ran mode 0 with `$6c96` clear. `disc_core::match_setup` carries the
  same error and group 2 or 6 has to correct it.
- The draw advances `$6c5d` by `$6ab5` until the low four bits are a free
  number, so it never ends if `$6ab5` is 0 and the value is taken (retracted below).

## Findings (task group 2)

- **Player 2's strength with two players is measured** (`two_player_setup` in
  `modes.ndjson`): with `$6c96` set and the second character's record at
  `$6d96`, `$ccba` takes that record's rating, speed negated. The drawn
  opponent gives the arena, disc caps and clock. That `$9022` is what puts the
  record there is still code-read (menus are not run).
- `disc_core::career` holds the roster names (ratings and `$11542` were already
  generated into `match_setup::tables`) and the draw. `MatchConfig` keeps its
  fields; `opponent` now counts with two players, and in training 17 and 18
  select the later stages (before, training always gave 16).
- `match_setup.ndjson`'s mode 0 case is the `$6c96`-clear fallback
  (`$1170e`); the test passes it opponent 1 explicitly. The fixture is
  unchanged.

## Findings (task group 3, 3.1)

- `disc_core::career::Career` is the state machine: `start_*` returns a
  `MatchConfig`, `finish(result, rng, stride)` returns the next one, if any,
  and the screen to show. It runs every `progress` record, the two-player
  series of group 6 included.
- The result is read from `MatchRecord` (`MatchResult::from_record`); the
  binary points `$6d14` are player one's two-digit score.
- `rng` and `stride` at progression time (`$6c5d`, `$6ab5` as the match left
  them) come from the caller.

## Findings (task group 3, 3.2)

- **When `$11782` draws** (oracle, idle match from `match_challenge.seed`,
  `--probe 0x97ea 0x6ab4 0x6ab6`, `--probe 0x11782 0x6ab4 0x6ab6`, the same
  for `0x6c5c 0x6c5e`): `$97ea` is reached on frame 906 with `$6ab4` =
  `$1fa9`, `$11782` on frame 926 with `$1fbd`, and `$6c5d` = `$3e` at both.
  So `stride` is the frame counter at the exit plus 20 (the wipe at
  `$97ee`-`$980e`) and `rng` is what the match left. The front end passes
  exactly that (`disc-app/src/flow.rs`). One lost challenge only; the same
  code path leads to a tournament's draw (code-read, `$11838`-`$118a2`: no
  screen in between). The simulation's generator itself is not compared with
  the original's at the end of a whole match.
- **Retracted**: "the draw never ends if `$6ab5` is 0 and the value is taken".
  `$11744` rereads `$6ab5` each turn and the VBL interrupt advances it
  (code-read), so it ends some frames later. `draw_opponent` still returns
  `None` for one stride; the front end retries with the next.
- **Front-end choices**: one 50 Hz frame counter runs through menus and
  matches and seeds each match (`$968a`); a draw from the menu uses the byte
  the last match left, 0 before the first (what the ST holds there then is not
  measured). The character and the opponent are the menus' (task group 4). A
  two player series is not offered (input-devices#5).

## Findings (task group 6)

* `tests/fixtures/series.ndjson` chains `$11782` over every state of a series
  of up to eight matches (oracle only). The front end plays every order of wins
  against it: side, joystick port, wins and the name shown. `Career` needed no
  change.
* After the series `$6d18`/`$6d96` are back in starting order and the result
  screen shows `$6d18`'s character only if they have more wins (`$11a24`,
  `$9496`): a series abandoned level shows the second player (**ST bug**, kept
  in the result line).
* The result line and the key help name characters: the sides are exchanged
  after every match, so "player 1" means nothing there. TWO PLAYERS is offered
  (group 4's note that it is not is out of date).
* The winner shown was then compared with Hatari (hatari2,
  `screens_two_players`, six series): a series led by the second player shows
  them, and one abandoned level, at 0-0 and at 1-1, shows the second player
  too. The **ST bug** is the original's.

## Findings (task group 4)

The menu rules were checked against the Hatari recordings of
`match-hud-and-screens` 3.2 (`screens_menus`, `screens_opponents`,
`screens_results`, `screens_two_players`) and the disassembly (`$8c10`-`$92b4`).
None contradicts the requirements above; they add what is now "Moving through
the menus" and the order of the ranked list.

- ESC leaves the game type menu only. The row loop `$91ea` reads `$6c56` when
  `D4` is set, which `$916c` alone does; the grid loop `$8dd0` never does. So a
  challenge cannot be called off once chosen.
- The ranked list is also shown, without a highlight, above the game types
  (`$916c` calls `$8d32`).
- The player stands before the first opponent not rated above them (`$8d60`):
  at 128 MACDO is above NUT.
- After a one player game the game types return with TRAINING highlighted;
  after two players the credits and the player count.
- The faces and the grid carry rank titles (`$11e68`, table `$11e9a`: the
  strength thresholds), no numbers. All eight were seen on versus screens: 0
  NOVICE, 256 APPRENTICE, 512 DISCIPLE, 1024 INITIATED, 2048 VETERAN, 4096
  CHAMPION, 8192 MASTER, 16384 GREAT GUIDE (read from the pictures; the
  fixtures hold their hashes). The text menus show the rating number instead.
- The front end (`disc-app/src/menu.rs`, pure; `menu_view.rs` draws) shows TWO
  PLAYERS and does not let it be chosen: there is no second input device
  (input-devices#5) and no exchange of sides (group 6). The two player path of
  the menus is built and tested; group 6 turns it on.
- The credits cards the original shows between these menus are left to
  `match-hud-and-screens`; the step through them is kept (Findings, hatari2).

## Findings (task group 5)

Fixtures `training_stage{1,2,3}.ndjson` (oracle, whole stages) and
`training_hatari.ndjson` (Hatari, the three stages, no input and random input).

- **The three stages reproduce.** Stages 2 and 3 set up by
  `GameState::new_match` play every row of the original, opponent and `$6c5d`
  included; stage 1 does from its trace's first row. Against Hatari the set-up
  agrees, and an idle stage 1 or 2 lasts the same number of frames.
- **The stage is the opponent number** less 16 (`$6c9e` and `$6c60` move
  together), so the match record needs no stage field.
- **A mark has no countdown** (`$9d0c`): training goes to `$9d8a` whenever
  nothing is showing, and only stage 1 draws a position. With no input a new
  mark follows every 260 frames. `$6e3a` reads 10 in every stage.
- **Player 2 claiming a mark** (no stage lets them) would read a "power" from
  the code after the table: uses `$1038`, frames `$6c5d` (**ST bug**, kept).
- **Not training's, found on the way**: a session in which player 1 was hit at
  the far edge (state 24) diverged, the original pushing them over it (`$105a4`
  to state 31). The back-edge fall added by `original-audio` closes it; that
  session then replays in full.

## Findings (hatari2: the menus against the fixtures)

- The menu tests read `screens_*.ndjson`; the rules that still rest on code
  reading are listed in `disc-app/src/menu.rs`.
- **Corrected**: the front end went from Escape on the game types, and from the
  end of a two player series, straight to the player count. The original shows
  the credits first (`credits_from_modes*`, `two_credits*`), left by fire or a
  key. `menu::Page::Credits` is that step, with a line of text for the cards.
  It also follows the title at the start.
- Checked and unchanged: a tournament is four matches, a level score at time-up
  goes on (`drawn_still_playing`), and abandoning goes to the game types with
  one player (`modes_after_abandon`) and to the winner's screen with two.

## Risks / Trade-offs

- Menu branches not reached by a recording are code-read and could be misread.
- A copy of the game other than this dump (the original floppy) could differ.
- `round-rules` also reads the strength table ("Fighter strength sets starting values");
  one constant, owned by whichever group lands first.

## Open Questions

- Where the eight player characters' initial data differ besides the name (portraits
  only, per the manual and records).
- Owner: keep ratings across app restarts (not original)?
- Owner: offer the manual's 8-match variants? Recommendation: no.

## Findings (core2: set-up's own frame, bd discr-1e1.5.1.13)

- The original runs its first loop iteration (`$969e`-`$96cc`) straight after
  set-up, with no VBL handler in between. `GameState::new_match` now says so
  (`in_setup_frame`): the first tick counts neither `$6ab4` nor the clock and
  shields. The entrance recording (`match_entrance.ndjson`, rows 39 on) replays
  from `new_match` with clock, frame counter, opponent bytes and `$6c5d`.
- That was the seven frames of training stage 3 (3115 against 3122 on Hatari):
  the stride of every draw was one off. All three idle stages now last what
  Hatari's do, and stage 3's serves fall on the same frames.
- **Set-up leaves player 2's last side (`$6d28`, `threw_left`) as the match
  before left it** (and, code-read, player 1's `$6ca8`). Oracle only: an idle
  stage 3 following stage 2 (training seed, no input, 3122 frames) replays from
  `new_match` to its last row only when `threw_left` is carried into it; without
  that the first serve is state 15 where the original has 16 (row 79).
  `new_match` cannot know it and `Career` does not carry it: follow-up.
- In all four recorded set-ups the first iteration lasts two video frames (one
  pass, none, then two). `tick` does not model that; a replay declares it.

## Findings (core2: the generator over a whole match, bd discr-1e1.5.1.11)

- **The generator agrees to the end.** Challenge matches against opponent 15 set
  up by `new_match` and driven with the recorded joystick and timing keep
  `$6c5d` on every row, and at the exit hold what `$11782` finds, with the
  stride 20 frames after the exit (`match_whole.ndjson`, oracle only). This
  closes 3.2's "not compared at the end of a whole match". Without recorded
  timing it cannot hold: the passes of a long iteration draw other strides.
- Locally, 25 such matches (input seeds none and 1..24) were replayed: 20 to the
  exit as recorded. Three (6, 11, 21) part at a frame whose two passes record
  different joystick bytes (`pass_joy` is not what the dispatcher read there)
  and replay to the exit when the earlier byte is used; one (22) is the retired
  disc's count of a long iteration (`reports/main-loop-pacing.md` section 6);
  one (10) holds player 1's left-walk cell at `$2a90` (10896) ten frames where
  the simulation advances after four: unexplained, follow-up.

## Findings (core3: what a match leaves to the next, bd discr-1e1.5.1.16)

- Measured: the set-up chain (`$116ac`-`$99a8` and `$9682`-`$9698`) run by
  `--call` once for each byte of `$6a00`-`$7a60` with that byte inverted, then
  again with its low bit flipped; a byte that comes through changed is one
  set-up does not write. What the simulation holds among them: both last sides
  (`$6ca8`, `$6d28`), the position word `$6e36`, and each disc record except
  its Y (`$52`), live and owner bytes (`$aa50`). All three are now
  `match_setup::Carried`: `Career::carried`, `Career::keep` and
  `Career::set_up`; `GameState::new_match` is a program that has played none.
- Also left as they were, and not carried: what the pictures draw from (disc
  trails `$704e`, wall marks, the far wall's hit slots `$769e`), and the
  opponent's plan `$6dac` and watched disc `$6e00`, which only a latch reads;
  set-up does clear the latch `$6da6` and its priority. `$6da1` is cleared by
  `$d2cc` before it is read. Player fields such as the shield's box (`$6cc4`)
  and the jump step (`$6cd4`) are written by the state that reads them.
- `tests/fixtures/training_chain{1,2,3}.ndjson` (oracle only) is one session's
  three stages; `computed::training_stages::each_stage_inherits_what_the_one_
  before_left` sets stages 2 and 3 up from the simulation's own stage before.
  Without `$6e36` or the discs it fails at stage 2's first row, without player
  2's side at stage 3's row 78. Player 1's side does not show in this session:
  carried on the measurement above alone.
- The paragraph above that says `Career` does not carry the last side is
  superseded.

## Findings (oracle2: the byte the dispatcher read, bd discr-1e1.4.2.11)

- The three matches of 25 that parted on a two-pass frame (input seeds 6, 11,
  21) had a joystick report land while the dispatcher ran: the trace's
  `pass_joy` held the new byte, the player had read the old one. The oracle now
  adds `pass_read` to such a frame and `tracecheck` replays from it; all three
  replay to their exit (`match_report.ndjson` gates one, seed 376). Input seed
  22 still parts, on the retired disc's count.

## Findings (misc3: the x = 9 reads, bd discr-rxx.8; the carried side, bd discr-1e1.5.1.17)

* At disc x = 9 the column is past the table and the "cells" read are renderer
  memory: cell 47's hp is the high word of `$7718` (the near wall's first flash
  slot, `near_address_set`), cell 51's is `$7738` (the third slot's routine,
  `near_third_used`). With both modelled the fuzzed `$d2cc` calls all
  reproduce; with them forced false 25 of 66,538 fail.
* Limits: `near_third_used` is not carried from one match to the next, and the
  walk to cell 47's centre also reads tile flash slot 3 (`$76d8`), which is not
  modelled once that slot has been used.
* A `$da0e` draw with a stride that is a multiple of 16 spins (1,344-2,008
  draws measured) with stick 0 and low nibble 0, as the model ends. How many
  draws fit before the VBL is CPU time (bd discr-1e1.1.2.5).
* `training_side1/2.ndjson`: a second stage now shows player 1's side carried
  from the first. With the carried value forced false, stage 2 parts at row
  104. This replaces the core3 note that the side does not show in a session.
