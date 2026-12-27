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

## Findings (group 1, discr-1e1.1.1.1)

- The `d2` hold is the whole cause of the recorded drift. With player 2 unfed
  and the hold in place, `anim_measure` matches all three player-2 animation
  fields on every tick: p1_walk 274/274 (was stopping at f135), bonus to f151
  (was f144), golden, tile_damage, and handover and farbank to their existing
  non-animation boundaries. No later animation divergence appeared.
- Player 1's right walk (`$2936`) and right turn (`$2f74`) were not transcribed
  at all; they are now.
- **ST bug**, kept: a hold that expires on a walk's last cell reloads the count
  from past the terminator (0), which then wraps to `$ffff`.
- Cell 16 is past the 16-cell bank and reads 1 in the seed (`$7696`, or
  `$7616` for player 2), so `walk_probe` treats it as floor. banks17
  (discr-1e1.2.2.1, 9ea405b) makes it a real 17th entry; take that at merge.
- Walking past X 8 or 152 is not a clamp on the ST: `$f6ee` / `$f902` set X and
  enter state 13 / 14 (player 2: `$b0ce` / `$b2e4`). disc-core still clamps and
  keeps walking. Belongs to falling-and-floor-loss.
- `docs/disc-notes.md` was leased by another agent; "The walk probe is not a
  gate" (Part 11d) still needs a line saying its consumer is the cursor store.

## Findings (group 2, discr-1e1.1.1.2)

Measured on `tests/fixtures/match_p2*.ndjson`: player 2, computed from frame 0
with no feed, matches state, position, `$6d29`, grid cell, animation cursor, X
delta and hit box on all 4,431 frames (`crates/disc-core/src/player/replay.rs`).

* A disc on player 2's right is **state 19**, not 18 (`$cc98`, hook `$a88a`,
  `$463e`). This answers the state 19 question. Player 1 has the same split
  (`$1145c`, hook `$a7cc`, `$2c2a`) and disc-core still sends it to 18.
* The shields (7-10) are what the AI reaches with fire+down, so the live
  opponent no longer skips them. Their deflection for player 2 (`$c87e`) came
  with them: without it a shielded opponent let discs through, and a disc
  outside the box goes to the body box. Player 1's shield and its deflection
  are untouched (player-one-offense groups 5 and 6 can reuse `opponent.rs`).
* Player 2's grid cell uses `world_y <= $3a` for the far row on every frame.
* **Not modelled**: states 13, 14, 21, 22 (seen rarely in 2,000 random
  runs), 24, 25, 28, 29, 30 (never seen). States 5/6 clamp at `$45`/`$32`
  instead of entering 24/25, and a struck player 2 rising past `$32` does not
  enter another state. State 31 is the floor check of
  `falling-and-floor-loss`, merged while this group ran.
* For group 3: with player 2 unfed, `tracecheck` on `handover` stops at frame
  15 (state 17 expected, 15 got), 14 ticks against a gate of 21. The same
  happens at the commit before this group, so it is not a sequence this group
  added.

## Findings (group 3, discr-1e1.1.1.3)

* The feed and the restore are gone, and every gate holds or rose: `handover`
  bare 21 -> 222, `bonus` bare 22 -> 150, `bonus_code1` bare 17 -> 46.
* Two player 2 gaps remain that are not animation (resyncing its animation
  fields gives the same stops): `match_score` bare, `world_x` at frame 105
  (92 expected, 100 got, on the entry to state 16); `input_latch_*`, the turn
  (state 20) starts at frame 30, one before the original's.
* The `match_score` gap is closed (bd discr-1e1.1.1.9): the walk entries write
  `player+$08`, and `disc-core` did not. All 232 ticks agree with nothing waived.
* The frame 15 stop on `handover` (discr-1e1.1.1.7) was the replay's seed, not
  `disc-core`: frame 0 is mid-throw and player 2 was seeded with cell 0 and no
  hold. `seed_from` now takes both players' cell and hold from the recording.
* For group 4: the core's release can now fire live, but the front end's
  `serve_workaround` still fires first, on the throw's first tick.


## Findings (group 4, discr-1e1.1.1.4)

* All four of player 2's releases are confirmed by the `match_p2*.ndjson`
  recordings, cell and X offset: the running throws are state 3 at `$4754`
  (`x - 11`) and state 4 at `$471a` (`x + 4`, one release, `match_p2` frame
  1018). `disc::THROW_STATES` already held both (player-one-offense group 2),
  so nothing was added. `player/replay.rs` now requires a release, and the
  recorded disc, on exactly the frames the recording has one.
* Nine of those releases carry kind -5, not the thrower's -3: player 2 holds
  bonus code 2 (`$c094 cmp.w #2,$6d9a`). The simulation applies it from the
  held power (`powers::throw_speed`, `bonus-system` task 5.1); the recordings
  have no `$6d9a` column, so the replay expects the thrower's own kind there.
* `serve_workaround` is gone. With it, about one start value in 64 reached game
  over within 6,000 ticks of an idle challenge match; without it all of 0..64
  do, and the headless test asks for all of them again (bd discr-1e1.2.3.6,
  whose other half, gating `match_idle`, is untouched).
* The open question about other release sites stays open: the recordings show
  no release outside states 3, 4, 15 and 16.

## Findings: the hit-box copy (discr-1e1.1.1.5)

* `$cd54` and `$ce3c` are two copies of one loop inside `$ccba`, player 2's
  match setup, which `$9672` calls once per match. Opponents 1-15 reach
  `$cd54`; 16-18 branch at `$ccd2` and reach `$ce3c`. Each copies `+$0C..+$13`
  of 219 frame blocks, `$161e`.. over `$3032`.. (step `$16`, player 2's block
  is player 1's plus `$1a14`).
* Oracle, `--call 0xccba` on `seeds/match_challenge.seed` (sha256
  `e0132ceb...`) with those eight bytes zeroed in all 219 blocks and `$6c60`
  set to 15, 16, 17 and 18 (`--call-window 0x6c60 0x6c62 --call-window 0x3032
  0x4304`): every block comes back with player 1's box, the window equal to the
  seed's. No seed from before setup exists, so this stands in for it.
* `--watch 0x3032 0x4304` over the 1388 frames of `match_p2.script`: no write.
* `disc-core` assumes the copy has happened, for every opponent, which is what
  the original does: all 253 cells of its 46 player 2 sequences carry the box
  of the block in the seed's RAM. Nothing to change in the simulation.

## Findings (core2: knocked off the back, bd discr-1e1.1.1.8)

The transition is modelled since 469b470 (`struck_up`, both players). Proven for
player 2 by `tests/fixtures/struck_back_p2.ndjson` (oracle only, poked seed):
struck upward at y 50, `$bea0` takes them to 49 and state 31 with sequence
`$49ce`; the recording replays to the exit.

## Findings (core2: the fast throw, bd discr-1e1.1.1.11)

The `match_p2*` recordings carry `$6d9a` (`h`), and `player/replay.rs` compares
the released disc's depth speed with no exemption: the nine -5 releases are the
simulation's own.

## Findings (polish1: the x = 9 reads, bd discr-1e1.1.1.15)

* Set-up leaves `$7718`, `$7738` and `$76d6` as the match before left them
  (`carried_renderer.ndjson`, `--call` on the set-up chain): `Carried::drawn`.
* The walk to cell 47's centre tests the floor of cell 39, whose "hp" at
  `$76d8` is the low word of the fourth tile flash slot's list pointer
  (`$5e34`..`$5e58` once used): `effects::flash_fourth_used`
  (`ai_calls_flash.ndjson`: with the slot used player 2 walks where it stood).
* Oracle only, synthetic states. This closes the two limits noted under misc3's
  heading in `game-modes-and-progression/design.md`.

## Findings (core4: the `$da0e` spin, bd discr-1e1.1.1.16 and discr-1e1.1.2.22)

What ends the spin is the VBL interrupt: `$8198 addq.w #1,$6ab4` moves the
stride byte `$6ab5`. Probes on the AI's four `add.b $6ab5` sites, `--timing st`:

| run | row / frame | stride | draws before the VBL |
|---|---|---|---|
| `training_stage3_st` | 489 | `$20` | 1,749 |
| training chain, stage 3 (past the trace's cut) | frame 2218 | `$40` | 1,787 |
| opponent 18 from set-up, input seeds 1, 2, 4, 8 | frame 513 | `$20` | 1,698, 1,657, 1,705, 1,698 |
| `ai_spins_st`, 34 patched calls | | 16 values | 985 to 1,899 |

* Sweep: opponents 1-18 with input seeds 1-8 (144 matches of up to 4,000
  frames) spun 4 times, all opponent 18. The other committed `*_st` recipes
  (training, the capture scripts, the command recipes, `match_p2*`, the three
  whole matches, the two window runs) show no spin with a computed opponent
  beyond the two training ones.
* The loop is 80 cycles a draw, so the count is (cycles left in the frame,
  less interrupts) / 80: the cost of everything drawn since the VBL. It is not
  computable without a cycle model finer than the oracle's own agreement with
  Hatari (-280..+352 cycles, four draws either way).
* Modelled: the VBL itself (stride + 1 for every later draw of the frame, the
  lost frame), and the count as declared timing for replays.
* The same declaration covers a VBL between any two draws of a pass, so the
  generator needs no overwrite from a recording and no next-row tolerance.
  `<trace>.vbl.json` comes from `scripts/vbl_draws.py`; a re-recorded trace
  needs it made again.
* Retracted: ai.rs's "stride + 1 lives only as long as the call" (pacing3,
  discr-1e1.1.2.5). It is restored at the next frame by the frame counter, not
  at the call's end.

## Findings (tools5, bd discr-1e1.1.1.17): the spin's draw count

The count is what is left of the frame when the loop starts:
`(160,256 - loop_at) / 80`, less 4 or 5 draws of interrupts, on all five spins
in play recorded in `spins_in_play_st.ndjson` (opponent 18 from set-up, input
seeds 1, 2, 4, 8; the training recipe's stage 3): 1,657, 1,698, 1,698, 1,705,
1,746. `loop_at` is the cost of everything run since the VBL, which the
simulation does not compute, so `SPIN_DRAWS` is one value: their median, 1,698
(it was 256, chosen). A game with no recording now draws what the ST draws in
the middle case; a replay still declares its own count.
