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
Behind the court the game SHALL show the original's backdrop picture for the current match, pixel for pixel.

Evidence: measured - DECOR03 palette and rows at $156FC in a challenge match; selection rule unknown

#### Scenario: Which backdrop
- **WHEN** matches against different opponents are recorded in the original
- **THEN** the backdrop in memory is committed as a fixture and this requirement is revised to state the selection rule

### Requirement: Palette splits and cycling
The colours SHALL change within a frame at the original's lines and between frames with the original's sequence, including the fades it performs.

Evidence: code-read - VBL $8198, Timer B $8320/$8362, fade $8250-$82F0

#### Scenario: Top band
- **WHEN** a match frame is shown
- **THEN** the top band and the court below it use their own colours for the same indices, as in the reference

### Requirement: Original projection
Players, discs and effects SHALL appear at the screen position and size the original derives from their three world coordinates.

Evidence: code-read - $a6b2, $12d30, tables $7abe, $59952, $5B252

#### Scenario: A disc crossing the court
- **WHEN** a recorded flight is rendered frame by frame
- **THEN** the disc's screen position equals the original's stored screen position on every frame

### Requirement: Player animation
Each player SHALL be drawn with the frame named by their current animation cell, with the original's transparency, anchoring and facing.

Evidence: measured - reports/part14-psprites.md (decode); placement code-read at $12d30

#### Scenario: Opponent moves
- **WHEN** the opponent walks or throws
- **THEN** the drawn frames change as the original's do in the same recording

### Requirement: Disc graphics
Discs SHALL be drawn with the original's disc pictures, choosing size and colour as the original does from position and ownership.

Evidence: unknown - DISC.DAT and DISC01.DAT not examined; manual states two owner colours

#### Scenario: Measure disc drawing
- **WHEN** the original is recorded with a disc changing owner while approaching each player
- **THEN** the recording is committed as a fixture and this requirement is revised to match it

### Requirement: Floor and back wall tiles
Each player's floor and back wall SHALL be drawn as two rows of four tiles at the original's positions. A destroyed wall tile and its floor tile SHALL disappear together.

Evidence: manual - INSTRUCT.TXT arena description; screen positions unknown

#### Scenario: Measure tile positions
- **WHEN** the original is recorded destroying each tile in turn
- **THEN** the changed screen areas are committed as a fixture and this requirement is revised to match it

### Requirement: Wall tile shapes
A wall tile SHALL show the shape for its remaining hits: pentagon 5, square 4, triangle 3, equals 2, circle 1; an indestructible tile shows the lemniscate. Shapes for higher counts are unknown.

Evidence: manual - INSTRUCT.TXT; the stored value to shape rule is unknown

#### Scenario: Measure the shape rule
- **WHEN** the original is recorded hitting one tile until it breaks
- **THEN** the stored tile values and drawn shapes are committed as a fixture and this requirement is revised to match it

### Requirement: Tile collapse animation
A destroyed tile SHALL disappear through the original's animation, with its pictures and timing, for each of up to four tiles collapsing at once.

Evidence: code-read - four slots $779E-$77CE, advance $a4bc; pictures unknown

#### Scenario: Measure a collapse
- **WHEN** the original is recorded from a destroying hit until the tile is gone
- **THEN** the frames are committed as a fixture and this requirement is revised to match it

### Requirement: Impacts and bonus icons
Hit effects and bonus icons SHALL appear where, when and for as long as the original shows them.

Evidence: unknown - IMPACT01, BONUS01, GENERIC formats not examined

#### Scenario: Measure effects
- **WHEN** the original is recorded with a wall hit, a body hit and a bonus placement
- **THEN** the frames are committed as a fixture and this requirement is revised to match it

### Requirement: Drawing order
Where pictures overlap, the game SHALL show the same one on top as the original.

Evidence: code-read - main loop $9698-$970C calls the draw routines in a fixed order

#### Scenario: Disc passes a player
- **WHEN** a recorded frame has a disc overlapping a player
- **THEN** the overlapping pixels equal the reference
