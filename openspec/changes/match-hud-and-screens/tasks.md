## 1. Names, meters, discs and bonus indicator

Implements: game-ui / "Match display layout"; game-ui / "Display glyphs and names"; game-ui / "Life meters and disc icons"; game-ui / "Bonus indicator"
Depends on: faithful-arena-rendering#2; offline-asset-pipeline#2; bonus-system
Validation: `mise run app-check`

- [x] 1.1 Record the display area and source values at `$9700` over life loss, disc exchange and each bonus; commit fixture and provenance; revise requirements
- [x] 1.2 Decode glyphs, meters and icons from the program data
- [x] 1.3 Draw names, meters, discs and indicator; areas equal the fixture

## 2. Score and timer

Implements: game-ui / "Match display layout"; game-ui / "Display glyphs and names"
Depends on: 1; round-rules
Validation: `mise run app-check`

- [x] 2.1 Add fixtures with non-zero scores and a timer digit roll-over
- [x] 2.2 Draw score and timer from core state; remove the text HUD in `hud.rs`

## 3. Record the screens outside a match

Implements: game-ui / "Opening sequence"; game-ui / "Main menu and options"; game-ui / "Player and opponent selection"; game-ui / "End of match screens"; game-ui / "Pause and abandon"
Depends on: none
Validation: each scenario runs twice with the same screen hashes

- [x] 3.1 Establish which program draws the menus and where OPTIONS.DAT, HEADS.DAT and DECOR00 are used
- [x] 3.2 Add Hatari scenarios for boot to menu, every menu path, selection, pause, and won, lost and drawn matches; commit hashes and provenance
- [x] 3.3 Write the measured flow into `docs/disc-notes.md` and revise the requirements

## 4. Opening sequence

Implements: game-ui / "Opening sequence"
Depends on: 3; faithful-arena-rendering#2
Validation: `cargo test -p disc-assets && mise run app-check`

- [x] 4.1 Port the NSQ decoder; all 86 frames match reference hashes
- [x] 4.2 Play logo then title with measured timing and skip behaviour

## 5. Menus and selection

Implements: game-ui / "Main menu and options"; game-ui / "Player and opponent selection"; game-ui / "Pause and abandon"
Depends on: 3, 4; game-modes-and-progression; input-devices
Validation: `mise run app-check`

- [ ] 5.1 Decode the menu and selection graphics found in 3.1
- [ ] 5.2 Implement menu and selection screens; frames equal references; a scripted input run reaches the same match setup as the original
- [ ] 5.3 Pause and abandon; remove the text menu

## 6. End of match screens

Implements: game-ui / "End of match screens"
Depends on: 3, 5; round-rules; game-modes-and-progression
Validation: `mise run app-check`

- [ ] 6.1 Draw victory, game over and any intermediate screens; frames equal references
- [ ] 6.2 Wire the measured follow-on for each result; scripted runs cover all three
