## 1. Measure the schedule and stride

Implements: simulation-tick / "Catch-up after a slow iteration"; "Seeded randomness"
Depends on: none
Validation: `mise run core-check`

- [x] 1.1 Check on every committed trace that passes per iteration equal the previous iteration's frame span; commit the script as a test.
- [x] 1.2 Probe `$d2cc` calls across a match with two-pass frames and record each call's stride against the frame counter.
- [x] 1.3 Record pass and iteration counts on Hatari for one seed where available; write the comparison with the oracle to a report, or state that it could not be run.

## 2. The simulation paces itself

Implements: simulation-tick / "Standalone pacing"; "Catch-up after a slow iteration"
Depends on: 1
Validation: `mise run core-check`, `mise run app-check`

- [x] 2.1 Default schedule in `tick`; explicit iteration-span entry for replay; tests for a two-frame iteration.
- [x] 2.2 Own-pacing replay flag; gate golden and tile_damage with it.

## 3. Randomness and the opponent move inside

Implements: simulation-tick / "Seeded randomness"; opponent-ai / "The opponent decides inside each game pass"
Depends on: 2
Validation: `mise run core-check`, `mise run app-check`

- [x] 3.1 Move generator and AI state into the game state; serde round-trip test.
- [x] 3.2 Call the AI inside the pass between the two players; the AI call fixture still passes.
- [x] 3.3 Remove AI state and stride from the front end; headless match test still ends.

## 4. Replay computes the opponent

Implements: reference-validation / "Replay with a computed opponent"; "Replay with own pacing"
Depends on: 3; round-rules#1
Validation: `mise run core-check`

- [x] 4.1 Computed-opponent flag comparing opponent byte and random value per pass.
- [x] 4.2 Gate it on the full-match trace and `bonus_code1.ndjson` at the frame reached; record the first divergence and its cause.
- [x] 4.3 Update `docs/state-schema.md` and the notes; close discr-ovl.7 with what remains fed. (Docs done; closing the bead is left to the coordinator, with the fed list in `docs/state-schema.md`.)
