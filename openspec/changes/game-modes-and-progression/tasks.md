## 1. Record setup and progression from the original

Implements: game-modes / "Opponent decides the difficulty"; game-modes / "Rating changes"; game-modes / "Training raises the rating"; game-modes / "Strength follows rating"
Depends on: none
Validation: `mise run oracle`; fixture regenerates byte-identical

- [x] 1.1 Script `disc-oracle --call` over `$116ac`, `$11684`, `$9e92`, `$11512`, `$cd7c`, `$11744`, `$11782`; commit fixture and provenance; confirm ratings are readable from the branches that end in a screen
- [x] 1.2 Find the writer of `$6d14` with `--watch` in a training seed (capture one with Hatari); update the spec scenario "Training gain" (`$9938`: player one's points; now "Training raises the rating")

## 2. Roster, ratings and opponent choice

Implements: game-modes / "Strength follows rating"; game-modes / "Opponent decides the difficulty"; game-modes / "Character rating"
Depends on: 1; round-rules#2
Validation: `mise run core-check`

- [x] 2.1 Transcribe the roster and `$11542`; test against fixture bytes
- [x] 2.2 Feed `round-rules`' match set-up with an opponent number and two ratings, and select AI table and arena; test all 18 opponent numbers against the fixture

## 3. Progression and the one-player game types

Implements: game-modes / "Challenge"; game-modes / "Tournament"; game-modes / "Championship"; game-modes / "Rating changes"; game-modes / "Training raises the rating"; game-modes / "Abandoned match"
Depends on: 2; round-rules#4
Validation: `mise run core-check`; `mise run app-check`

- [x] 3.1 `Career` state machine; test every branch against the 1.1 fixture
- [x] 3.2 Replace `disc-app` `Mode`/`Match` flow; challenge, tournament and championship playable end to end in a headless test

## 4. Selection flow

Implements: game-modes / "Player count"; game-modes / "Character selection"; game-modes / "One-player game types"; game-modes / "Character rating"; game-modes / "Challenge"
Depends on: 3
Validation: `mise run app-check`

- [x] 4.1 Text menus: player count, character, continue/reset, type, ranked opponent list; tests for unavailable entries and back-out

## 5. Training

Implements: game-modes / "Training stages"; game-modes / "Training targets"; game-modes / "Training protects energy"; game-modes / "Racket points in training"
Depends on: 3; 1; bonus-system
Validation: `mise run core-check`; `mise run app-check`

- [x] 5.1 Record one Hatari run of the three stages (no opponent, disc holders, targets) as the reference
- [x] 5.2 Stages 16-18 with AI tables 17/18 and target marks; compare with 5.1

## 6. Two-player series

Implements: game-modes / "Two-player series"; game-modes / "Character selection"
Depends on: 3; 4; input-devices#5
Validation: `mise run app-check`

- [x] 6.1 Series with side and joystick exchange until a two-win lead; headless test of win orders, compared with `$11976` fixture records
