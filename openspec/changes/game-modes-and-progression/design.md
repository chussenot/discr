## Context

`disc-app` has `Mode::{Training, Challenge}` and an invented round/best-of flow. The
original's flow is main loop `$805a`-`$8072`: menus `$8c10`, setup `$116ac`, match
`$9628`, progression `$11782` (returns non-zero to go back to the menus).

State: `$6c96` two players; `$6ca0` type (1 training, 2 challenge, 3 tournament, 4
championship, 0 two players); `$6c60` opponent (1 WEIRD .. 15 EAGLE, 16-18 training);
`$6d18`/`$6d96` character records (32 bytes, name, rating word at +8); `$6c9e` stage;
`$6c84` tournament match; `$6c86` drawn opponents; `$6c98`/`$6c9a` series wins;
`$6cad` player one won; `$6c82` time expired.

Confirmed for this change (disassembly of `seeds/match_challenge.seed`): every address
above; tables `$6716`, `$6296` (EAGLE row matches the wall values seen in recorded
matches), `$11542`, `$77de`, `$79be`, `$990a`; menu labels rendered from depacked
OPTIONS.DAT. Nothing here has been run: the flow is code-read.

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
- Validation uses `disc-oracle --call` on `$116ac`, `$11684`, `$9e92`, `$11744`,
  `$11512`, `$cd7c` and `$11782` with synthetic `$6ca0`/`$6cad`/`$6c82`/ratings. The
  end branches of `$11782` enter a screen that waits for an interrupt; the rating is
  written before that, so the dumped window should still hold it (to confirm in 1.1).
  Fixture `tests/fixtures/modes.*` plus provenance.
- Manual versus executable: follow the executable. INSTRUCT.TXT also says "Exit to
  DOS", so it likely describes another version.
- Until the original screens exist, the app shows plain text menus with the same
  choices.

## Risks / Trade-offs

- Code-read only: a branch could be misread. Mitigation: call-level fixtures first.
- A copy of the game other than this dump (the original floppy) could differ.
- `round-rules` also reads the strength table ("Fighter strength sets starting values");
  one constant, owned by whichever group lands first.

## Open Questions

- Who writes `$6d14` (player one `+$74`), added to the rating after training stages?
- Where the eight player characters' initial data differ besides the name (portraits
  only, per the manual and records).
- Owner: keep ratings across app restarts (not original)?
- Owner: offer the manual's 8-match variants? Recommendation: no.
