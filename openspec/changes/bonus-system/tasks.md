## 1. Measure what no trace shows

Implements: bonuses / "Mid-court barrier"; "Barrier deflection"; "Bonus roll"
Depends on: none
Validation: `mise run core-check`

- [x] 1.1 Probe the roll (`$9d24`) and each effect site with `--call`; commit inputs, outputs and provenance.
- [x] 1.2 Capture one match window with a barrier and a disc crossing it; revise its requirement.
- [x] 1.3 Resolve the early re-mint with `--watch` on `$6e16` and record the answer in design.md.

## 2. Place and expire bonus tiles

Implements: bonuses / "Bonus roll"; "Bonus tile"
Depends on: 1; main-loop-pacing#3; round-rules#2
Validation: `mise run core-check`

- [ ] 2.1 Gate, roll, marking and expiry in the simulation; test every roll value against 1.1.
- [ ] 2.2 Mask the mark in damage and walk code; add gate, code and mark columns to compared fields.

## 3. Claim and hold a power

Implements: bonuses / "Claiming a bonus"; "Power duration"
Depends on: 2; round-rules#3
Validation: `mise run core-check`

- [ ] 3.1 Claim on both walls with point and replacement; `bonus.ndjson` and `farbank.ndjson` pass their pickup frames.
- [ ] 3.2 Use counts and frame countdowns; reset at match setup and the training shield.

## 4. Damage powers

Implements: bonuses / "Double damage"; "Tile breaker"; "Shield"
Depends on: 3
Validation: `mise run core-check`

- [ ] 4.1 Wire the three into tile and body damage; remove the unused multiplier helper if replaced.
- [ ] 4.2 Gate `bonus_code1.ndjson` in `mise.toml` at the frame reached; probe cases as unit tests.

## 5. Throw, reach and the opponent

Implements: bonuses / "Fast throw"; "Long reach"; "The opponent sees the bonus"
Depends on: 3; main-loop-pacing#3
Validation: `mise run core-check`, `mise run app-check`

- [ ] 5.1 Fast throw at every live throw site (player 1's arrive with player-one-offense) and long reach; probe tests.
- [ ] 5.2 Feed the AI its bonus inputs from the simulation; existing AI call fixture still passes.
- [ ] 5.3 Front end marks bonus tiles and held powers with placeholder shapes.

## 6. Mid-court barrier

Implements: bonuses / "Mid-court barrier"; "Barrier deflection"
Depends on: 1, 2
Validation: `mise run core-check`, `mise run app-check`

- [ ] 6.1 Barrier lifetime and disc deflection; test against the 1.2 recording; placeholder drawing.
