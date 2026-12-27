# Spec Delta

## Purpose

Define how a match looks: the original's 320x200 sixteen-colour court, its palette, projection, sprites, tiles and effects, and how a recreated frame is checked against the original.

## ADDED Requirements

### Requirement: Frame fidelity
For a recorded match state the recreated frame SHALL have the same colour index at each of the 320x200 pixels, and the same sixteen colours on each line, as the original's completed frame for that state. Differences MUST NOT be accepted by tolerance.

Evidence: measured - screen buffers $70600/$78300 are readable from RAM; sampling point $9700

#### Scenario: Compare a recorded state
- **WHEN** the recreation renders a fixture state
- **THEN** its frame equals the original's, or the check reports the differing pixel count and bounding box

### Requirement: Native picture presentation
The game SHALL compose its picture at 320x200 with at most sixteen colours per line and SHALL enlarge it only by whole factors without smoothing. Motion SHALL advance in the original's steps, without interpolated positions.

Evidence: code-read - 160-byte lines, buffer swap at $9700-$9712

#### Scenario: Large window
- **WHEN** the window is 1100 by 700
- **THEN** the picture is shown at three times its size, centred, with plain borders

### Requirement: Arena backdrop
Behind the court the game SHALL show the backdrop picture the original loads for the opponent's number, pixel for pixel: numbers 1 to 15 take the pictures 01, 02, 03, 04 in turn and the training opponents (16 to 18) take picture 01.

Evidence: measured - table $67a6 and loader $154dc; Hatari, tests/fixtures/backdrops.ndjson

#### Scenario: Which backdrop
- **WHEN** a match against a given opponent number is shown
- **THEN** the picture loaded is the one the original loads for that number

#### Scenario: A reference match
- **WHEN** the recreation renders the state of a reference frame
- **THEN** every pixel the original draws nothing over equals the reference

### Requirement: Palette splits and cycling
In a match the colours SHALL change within a frame at lines 40 and 125 as the original's do, and SHALL NOT change from frame to frame. At a match's opening the colours SHALL fade in from black, one level per gun every third display frame, with no split.

Evidence: measured - VBL $8198, Timer B $8320/$8362 (Hatari screenshot); fade $8250-$82f2 (oracle, tests/fixtures/palette_fade.ndjson); no cycling over 1445 frames (tests/fixtures/palette_sequence.ndjson); the opening's fade is code-read ($12142)

#### Scenario: Top band
- **WHEN** a match frame is shown
- **THEN** the top band and the court below it use their own colours for the same indices, as in the reference

#### Scenario: A match opens
- **WHEN** a match is started
- **THEN** its picture brightens from black in the original's steps, and the game starts once the fade has ended

### Requirement: Original projection
Players, discs and effects SHALL appear at the screen position and size the original derives from their three world coordinates.

Evidence: measured - $a6b2, $12d9a, $140d8, tables $59952, $5B252; tests/fixtures/players.ndjson (discs and both players)

#### Scenario: A disc crossing the court
- **WHEN** a recorded flight is rendered frame by frame
- **THEN** the disc's screen position equals the original's stored screen position on every frame

### Requirement: Player animation
Each player SHALL be drawn with the frame last copied from their animation cell, with the original's transparency, anchoring and facing, over the original's shadow on the floor.

Evidence: measured - $12d30, $14072, $13f34, $14868; tests/fixtures/players.ndjson. The pictures of a struck and of a falling player are code-read and not drawn

#### Scenario: Opponent moves
- **WHEN** the opponent walks or throws
- **THEN** the drawn frames change as the original's do in the same recording

### Requirement: Disc graphics
Discs SHALL be drawn with the original's disc pictures, choosing size and colour as the original does from position and ownership, with the two trail pictures and the floor shadow, in the original's depth order among players and barrier.

Evidence: measured - `tests/fixtures/effect_frames.ndjson` (oracle only, one backdrop); design.md, findings of group 5

#### Scenario: Recorded frames
- **WHEN** a recorded state with discs of both owners at every depth is drawn
- **THEN** the frame equals the original's at every pixel outside the status bar

### Requirement: Floor and back wall tiles
The game SHALL draw both floors and the far player's back wall as two rows of four tiles each, with the original's pictures at the original's positions. A floor tile SHALL be shown for as long as it can be stood on. The near player's back wall, behind the viewer, has no tiles.

Evidence: measured - $121d0 and its tables; tests/fixtures/tile_restore.ndjson, tile_frames.ndjson

#### Scenario: A round's tiles
- **WHEN** the recreation draws banks of either tile type, any hit points and any gaps
- **THEN** every pixel equals what the original's tile routine draws

### Requirement: Wall tile shapes
A wall tile SHALL show the picture of its type and remaining hits: circle 1, equals 2, triangle 3, square 4, pentagon 5, hexagon 6, and the lemniscate at 7, which is indestructible. A hit that a tile survives, or that strikes an indestructible tile, SHALL flash it for four steps of the main loop, after which it shows its new picture.

Evidence: measured - table $501c, flash lists $5088, $14eb6; tests/fixtures/tile_restore.ndjson, tile_frames.ndjson

#### Scenario: A tile is hit
- **WHEN** a recorded hit leaves a tile standing
- **THEN** the old picture, four frames of the flash and the new picture appear as the original's

### Requirement: Tile collapse animation
A destroyed wall tile SHALL break through five pictures of eight steps each while its floor tile dissolves over 48 steps, both starting on the step after the hit, for each of up to four tiles at once on a floor. A step is one iteration of the original's main loop.

Evidence: measured - $14f38, $14980, $14ba4, mask lists at $a18c/$a3ec; tests/fixtures/tile_frames.ndjson

#### Scenario: A collapse from the hit to the end
- **WHEN** the recreation draws recorded states from a destroying hit until the tile is gone, with two tiles collapsing at once
- **THEN** every pixel outside the status bar equals the original's

### Requirement: Impacts and bonus icons
Wall marks, the near wall's flash and the bonus icon SHALL appear where, when and for as long as the original shows them: a mark for 15 iterations, a flash for 4.

Evidence: measured - `tests/fixtures/effect_frames.ndjson` (oracle only); design.md, findings of group 5

#### Scenario: Recorded frames
- **WHEN** a recorded state with wall hits, a player pushed into a side wall or a bonus placement is drawn
- **THEN** the frame equals the original's at every pixel outside the status bar

#### Scenario: Recorded passes
- **WHEN** the simulation runs a recorded disc pass that reaches a wall
- **THEN** it makes the original's mark or flash, or none

### Requirement: Drawing order
Where pictures overlap, the game SHALL show the same one on top as the original.

Evidence: code-read - main loop $9698-$970C calls the draw routines in a fixed order

#### Scenario: Disc passes a player
- **WHEN** a recorded frame has a disc overlapping a player
- **THEN** the overlapping pixels equal the reference
