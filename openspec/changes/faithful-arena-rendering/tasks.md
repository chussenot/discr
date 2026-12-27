## 1. Reference frames and comparison

Implements: rendering / "Frame fidelity"
Depends on: offline-asset-pipeline#2
Validation: `cargo test -p disc-app`; the capture script run twice gives identical hashes

- [x] 1.1 Capture frame and state at `$9700` from the seed for a few states; write provenance
- [x] 1.2 Check one capture and the rebuilt palette bands against a Hatari screenshot; add an oracle palette log if they differ
- [x] 1.3 Add the headless index-frame type, the comparison (count and bounding box), and state + hash fixtures

## 2. Native canvas, backdrop and palette

Implements: rendering / "Native picture presentation"; rendering / "Arena backdrop"; rendering / "Palette splits and cycling"
Depends on: 1
Validation: `mise run app-check`; screenshot under Xvfb

- [x] 2.1 Measure the palette sequence over consecutive frames and the backdrop in memory for each reachable opponent
- [x] 2.2 Compose 320x200 with integer scaling and no interpolation
- [x] 2.3 Draw the backdrop and apply the palette bands, cycling and fades; bands equal the fixtures

## 3. Projection and players

Implements: rendering / "Original projection"; rendering / "Player animation"
Depends on: 2; live-opponent-animation
Validation: `mise run app-check`

- [x] 3.1 Record screen coordinates and player blits (`$a6b2`, `$12d30`) as a fixture with provenance
- [x] 3.2 Port the projection from the tables; equals the fixture on every record
- [x] 3.3 Draw both players with transparency, anchoring and facing; player areas equal reference frames

## 4. Floor and back wall tiles

Implements: rendering / "Floor and back wall tiles"; rendering / "Wall tile shapes"; rendering / "Tile collapse animation"
Depends on: 2
Validation: `mise run app-check`

- [x] 4.1 Find the tile draw routines (`--watch` on the screen buffers); record hits and a collapse; commit fixtures; revise the three requirements
- [x] 4.2 Draw floors and walls with the measured shape rule and positions; delete `tile_shape_for_hp` and the assumed geometry
- [x] 4.3 Draw the collapse, including two at once; tile areas equal reference frames

## 5. Discs, impacts and bonus icons

Implements: rendering / "Disc graphics"; rendering / "Impacts and bonus icons"
Depends on: 3; bonus-system
Validation: `mise run app-check`

- [x] 5.1 Disassemble the consumers of DISC, DISC01, IMPACT01, BONUS01, GENERIC; document formats; commit effect fixtures; revise requirements
- [x] 5.2 Decode and draw discs by size and owner colour
- [x] 5.3 Draw impacts and bonus icons with measured timing

## 6. Draw order and whole-frame gate

Implements: rendering / "Drawing order"; rendering / "Frame fidelity"
Depends on: 3, 4, 5; match-hud-and-screens#2
Validation: `mise run app-check` including all frame fixtures

- [x] 6.1 Fix the order from the measured call sequence; overlap fixtures pass
- [x] 6.2 Make whole-frame equality the gate over every fixture; list any excluded area with its reason
- [x] 6.3 Remove the remaining placeholder drawing and update README
