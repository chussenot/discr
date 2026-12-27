## Why

The front end shows text in a default font and a two-line text menu. The original has its
own in-match display and a sequence of screens before and after a match. A faithful
recreation needs those, in the original's order and appearance.

## What Changes

- The match display: names, scores, timer, life meters, disc icons and bonus indicator,
  with the original's glyphs and positions.
- The screens: logo and title animations, main menu and options, player and opponent
  selection, victory and game over, and the transitions between them.
- The substitute text HUD and text menu are removed.
- Measurement first for every screen: nothing outside a match has been recorded.

## Capabilities

### New Capabilities

- `game-ui`: the match display and the screens around a match.

### Modified Capabilities

None.

## Impact

- `crates/disc-app` (`hud.rs`, `main.rs`, new screen modules), `crates/disc-assets` (NSQ
  decoder), scenarios and fixtures, docs.
- Needs `offline-asset-pipeline` and the canvas of `faithful-arena-rendering`; score and
  timer values come from `round-rules`; what menu choices do comes from
  `game-modes-and-progression`; controls from `input-devices`.
