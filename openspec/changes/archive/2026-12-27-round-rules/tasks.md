## 1. Measure setup and match end

Implements: match-flow / "Fighters enter the arena"; match-flow / "End sequences and result"
Depends on: none
Validation: `mise run core-check`

- [x] 1.1 Add score, clock, end-flag and finished-count columns to the oracle trace and `docs/state-schema.md`; existing fixtures still pass.
- [x] 1.2 Commit the idle full-match fixture (`git add -f`) with a provenance file; verify frames 157..925 as listed in design.md.
- [x] 1.3 Probe setup routines for all opponents and strength classes, and the clock and end block with synthetic states; commit outputs with provenance.
- [x] 1.4 Record the entrance (oracle `--call` on the setup chain, or Hatari) and revise the entrance requirement; record time-to-control in design.md.

## 2. Set up a match

Implements: match-flow / "A match is one bout"; "Arena layout comes from the opponent"; "Discs and clock come from the opponent"; "Fighter strength sets starting values"; "Fighters enter the arena"; arena-floor / "Indestructible tiles"
Depends on: 1; main-loop-pacing#3; falling-and-floor-loss#1
Validation: `cargo test -p disc-core`, `mise run core-check`

- [x] 2.1 Generate the arena, cap/clock and strength tables from RAM with a committed script; tests compare against the 1.3 probes.
- [x] 2.2 Add the match record and `new_match`; tests for every opponent equal the probed floors, caps and clock.
- [x] 2.3 Entrance sequence; test against the 1.4 recording.
- [x] 2.4 Indestructible tiles in the damage path; test from a probe of `$9f98`.

## 3. Score and health

Implements: match-flow / "One point per body hit and per destroyed tile"; "Losing by elimination"
Depends on: 2
Validation: `mise run core-check`

- [x] 3.1 Count points at the body-hit and tile-destroyed sites; add score to compared columns.
- [x] 3.2 A down or fallen fighter loses; training gate on the wall transfer; unit tests from probes.

## 4. Clock, end and result

Implements: match-flow / "Match clock"; "Time-up and sudden death"; "End sequences and result"; "Abandoning a match"
Depends on: 3; live-opponent-animation#3; falling-and-floor-loss#3
Validation: `mise run core-check`

- [x] 4.1 Clock and pause, driven once per video frame; test against the `$81e2` probe.
- [x] 4.2 Time-up, tie, abandon and finished-sequence count; tests from the `$9746` probes.
- [x] 4.3 Gate the full-match fixture in `mise.toml` with a `--min-agree` that reaches the furthest frame achieved; record the first divergence if any.

## 5. Front end uses the simulation's match

Implements: match-flow / "A match is one bout"; "End sequences and result"
Depends on: 4
Validation: `mise run app-check`

- [x] 5.1 Delete the round policy, fresh-state constants and revive from `disc-app`; show clock, scores and result from the simulation.
- [x] 5.2 Headless test: an unattended challenge match ends with a result; update `docs/` and close discr-nz3 notes.
