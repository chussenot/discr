## 1. Depth movement and walk-right animation

Implements: player-movement / "Depth movement"
Depends on: none
Validation: `mise run core-check`

- [x] 1.1 Record up, down, diagonals and a long right walk; commit trace and provenance
- [x] 1.2 Give player 1 states 5 and 6 (rows, clamps, sideways drift) and the right-walk sequence
- [x] 1.3 Gate the fixture; edge and hole exits stay with falling-and-floor-loss

## 2. Standing throws

Implements: combat / "Player 1 standing throw"; disc-flight / "Discs launched by player 1"
Depends on: none
Validation: `mise run core-check`; `mise run app-check`

- [x] 2.1 Record a wall transfer followed by throws left, right and up; commit fixture
- [x] 2.2 Implement the throw choice and states 15/16 for player 1
- [x] 2.3 Release for both players through one path; gate the fixture and play it in the app

## 3. Running throws

Implements: combat / "Player 1 running throw"; disc-flight / "Discs launched by player 1"
Depends on: 1, 2
Validation: `mise run core-check`

- [ ] 3.1 Record fire during each walk, with and without room ahead; commit fixture
- [ ] 3.2 Transcribe the two sequences; implement chooser, slide, lunge and release
- [ ] 3.3 Gate the fixture

## 4. Catching and own-disc hits

Implements: combat / "Catching your own disc"; combat / "Own disc does no damage"
Depends on: 2
Validation: `mise run core-check`

- [ ] 4.1 Record a catch, a missed catch and an own-disc hit; commit fixture
- [ ] 4.2 Add the three catch windows and the own-disc branch to player 1's hit test
- [ ] 4.3 Gate the fixture

## 5. Shield stance

Implements: combat / "Shield stance"
Depends on: live-opponent-animation#3
Validation: `mise run core-check`

- [ ] 5.1 Record player 1 holding each shield side with and without an incoming disc, and an AI shield by player 2; commit fixtures
- [ ] 5.2 Transcribe sequences; implement entry, hold, swing choice and exit for states 7-10
- [ ] 5.3 Gate the fixtures

## 6. Shield deflection

Implements: combat / "Shield deflection"
Depends on: 5
Validation: `mise run core-check`; `mise run app-check`

- [ ] 6.1 Record deflections by each player of own and opposing discs; commit fixtures
- [ ] 6.2 Implement the deflect box, velocity change, transfer and push-back; emit the block event; drop unused `reflect`
- [ ] 6.3 Gate the fixtures and update `docs/state-schema.md`
