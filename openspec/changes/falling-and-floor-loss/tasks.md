## 1. Seventeen-entry banks

Implements: arena-floor / "Every tile has its own floor cell"
Depends on: none
Validation: `mise run core-check`; `mise run app-check`

- [x] 1.1 Commit a memory extract of both banks with provenance as the expected layout
- [x] 1.2 Widen both banks, the seed/trace readers and the oracle's trace output; old fixtures still load
- [x] 1.3 Test that tile 8's collapse clears cell 16; correct `docs/disc-notes.md`; all gates hold

## 2. Collapse on the struck side

Implements: arena-floor / "Collapse removes floor on the struck side"
Depends on: 1
Validation: `mise run core-check`

- [x] 2.1 Read the far claim path and record a far-wall destroy; commit fixture and provenance
- [x] 2.2 Give a collapse its bank and advance it against that bank
- [x] 2.3 Gate the fixture

## 3. Falling

Implements: player-movement / "Falling when the floor vanishes"
Depends on: 1, 2
Validation: `mise run core-check`; `mise run app-check`

- [ ] 3.1 Record the floor vanishing under each player, and the round's end; commit fixtures
- [ ] 3.2 Add the post-pass floor check, state 31, its sequences, flags and death count
- [ ] 3.3 Gate the fixtures; update the state 31 notes; a fall in the app leaves the player down

## 4. Gaps and edges, sideways

Implements: player-movement / "Jumping a one-tile gap"; player-movement / "Stumbling at an edge"
Depends on: 3, live-opponent-animation#1
Validation: `mise run core-check`

- [ ] 4.1 Record one-tile and two-tile gaps each way, released and held, both players; commit fixtures
- [ ] 4.2 Implement states 13, 14, 21, 22 entry from the walk, with sequences
- [ ] 4.3 Gate the fixtures

## 5. Drops in depth and diagonally

Implements: player-movement / "Drops in depth and diagonally"
Depends on: 4, player-one-offense#1
Validation: `mise run core-check`

- [ ] 5.1 Disassemble the rest of states 5, 6, 24, 25, 29, 30 and record each case; commit fixtures
- [ ] 5.2 Revise the requirement, then implement
- [ ] 5.3 Gate the fixtures
