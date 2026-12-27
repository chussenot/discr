## 1. Walk-cell hold

Implements: player-movement / "Walk animation holds beside a drop"
Depends on: none
Validation: `mise run core-check`; `cargo test -p disc-core --test anim_measure`

- [x] 1.1 Record player 1 walking to both edges with the oracle; commit the trace and provenance
- [x] 1.2 Apply the hold in the walk for both players and directions; player 1's new trace matches on the cursor
- [x] 1.3 With player 2 temporarily unfed, p1_walk passes f135 and bonus f144; record the next divergence, if any, in the report

## 2. States the opponent can reach

Implements: player-movement / "Opponent animation runs in live play"; combat / "Uncommitted intercept ends"
Depends on: 1
Validation: `mise run core-check`

- [x] 2.1 Record a long match of the original opponent; commit the trace, provenance and the list of states and sequence bases seen
- [x] 2.2 Transcribe each missing sequence and exit seen there; list unseen states in `docs/disc-notes.md`
- [x] 2.3 End the intercept and state 19 poses at the sequence end; unit test from the recording

## 3. Retire the feed

Implements: reference-validation / "Opponent animation is compared, not fed"
Depends on: 2
Validation: `mise run core-check`; `mise run app-check`

- [ ] 3.1 Remove the restore in `step` and player 2's fields in `feed_disc_inputs` together
- [ ] 3.2 Every gate holds or rises; raise the numbers that improved
- [ ] 3.3 Make `anim_measure.rs` assert both players; update `docs/state-schema.md`; note closure of discr-rxx.2 and discr-tun for the coordinator

## 4. Throw release in live play

Implements: combat / "Opponent throw releases from its animation"
Depends on: 3
Validation: `mise run core-check`; `mise run app-check`; play one match

- [ ] 4.1 Check running-throw releases against the recording from 2.1; add only confirmed entries
- [ ] 4.2 Add a core test: AI-driven ticks from a seeded state produce a serve with no fed field
- [ ] 4.3 Delete `serve_workaround` and its tests from the front end; take the serve cue from the event
