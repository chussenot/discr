## Context

`player::step` (crates/disc-core/src/player.rs) snapshots `anim_cursor`,
`x_delta` and `hit_box` for player 2 and restores them after `step_inner`.
`feed_disc_inputs` (crates/disc-tools/src/main.rs) supplies them from the
previous trace record. `GameState::update` gates the serve on
`players[1].anim_cursor` against `disc::THROW_STATES`, so live play never
serves. reports/part12-p2anim.md: unfed, player 2 reconstructs fully on golden
and tile_damage and diverges at p1_walk f135 and bonus f144.

Confirmed for this change by disassembling `seeds/match_challenge.seed` and
reading the fixtures:

- `$b1d8` (walk right) probes x+24 and sets `d2` when that cell is neither the
  current one nor standing (or x+24 > 152). At `$b386`, `d2` set returns without
  storing the advanced cursor, after the hold was reloaded. Player 1 does the
  same at `$f78e` (left) and `$f9a4` (right).
- p1_walk f131-135: x goes 122 to 134, cursor stays `$4350`. bonus f141-145: x
  126 to 138, cursor stays `$434a`. Both start holding once x+24 > 152.
- The rest of `$b1d8` handles a missing cell under the new position (jump or
  edge stumble). That belongs to falling-and-floor-loss; the floor is whole in
  both diverging windows.
- `$c196`'s tail ends the sequence into idle (`$ac78`).

So the recorded blocker is very likely the `d2` hold, not the hole or wall
mechanic as a whole. It is not proven until the gates run.

## Goals / Non-Goals

Goals: player 2's animation live and compared; release in core; no workaround.
Non-goals: AI changes; jumps and falls; player 1's throws; roster values for
`throw_dir_kind`, `throw_damage` and `reach` (still set by the front end and fed
in replay); main-loop pacing.

## Decisions

- Implement the hold in the shared walk. `walk_probe` already computes the
  flag's condition; give it its consumer rather than a second probe.
- Enumerate reachable opponent states from the original, not from the Rust AI:
  a long oracle run of the real opponent, listing the states and cursor bases
  seen in `$6d2e`/`$6d5a`. Missing sequences are transcribed from RAM.
- `intercept`/`catch19` act on the end of the sequence.
- Remove the snapshot wrapper and the feed in one commit, so there is never a
  state where the fields are neither fed nor compared.
- Release stays where it is (`GameState::update` on the previous cursor). Add
  the running-smash entries only as far as a recording confirms them.
- Front end: delete `serve_workaround`, its cooldown and its tests; emit the
  serve cue from the core's `DiscServed` event.

Validation: `mise run core-check`, `mise run app-check`;
`crates/disc-core/tests/anim_measure.rs` turned into asserting checks for both
players; a new oracle recording (seed + script) with provenance.

## Risks / Trade-offs

- A second cause of drift may exist past the current divergence frames. Then the
  feed stays and the group records the frame and address.
- Unfeeding can expose disc or hit-test differences later in handover or
  farbank; those gates must not drop.
- A 900-frame recording may miss rare states (19, 8-10). Unseen states are
  listed, not guessed.

## Open Questions

- Are there release sites besides states 3, 4, 15, 16? Six `$a972` call sites
  in `$abb2` are unread (docs/disc-notes.md).
- Player 2's shield states (`$af50` enters 8, 9, 10) are reachable by AI input;
  their behaviour is specified in player-one-offense. Until then, does the live
  opponent skip them? (Current behaviour: it does.)
- Is state 19's entry (`$cc98`, hook `$a88a`) needed here? farbank reaches it
  at frame 48, beyond that fixture's gate.
