## Why

The front end draws two flat floor bands, no back walls, no backdrop, squares for discs and
a motionless opponent, in floating-point world units. The original is a 320x200, 16-colour,
first-person court. Visual fidelity is a first-class requirement: the goal is a faithful
retro recreation, not a reinterpretation.

## What Changes

- A reference method: the original's own frame (screen memory and per-line palette) for a
  recorded game state, compared pixel by pixel with the recreation's frame.
- The front end composes a 320x200 indexed-colour frame and shows it with integer scaling,
  without filtering or interpolation.
- Backdrop, palette splits and cycling, original projection, players, discs, floor and
  back-wall tiles with their shapes and collapse, impacts and bonus icons, drawn in the
  original's order.
- The display-only heuristics go: assumed floor geometry, hit-count-to-shape guess, flat
  rectangles.

## Capabilities

### New Capabilities

- `rendering`: how a match state appears on screen.

### Modified Capabilities

None.

## Impact

- `crates/disc-app` (`main.rs` drawing, `gfx.rs`, new render module), a state-to-frame test
  and fixtures, possibly a palette log option in `oracle/disc-oracle.c`, docs.
- Needs `offline-asset-pipeline`. Uses state owned by `live-opponent-animation` and
  `bonus-system`. The HUD belongs to `match-hud-and-screens`.
