# Spec Delta

## ADDED Requirements

### Requirement: Game plays true file contents
Everything the game draws or plays SHALL come from each file's true contents: flag-1 files by the true-location rule, flag-0 files from their declared offset. The game MUST NOT use the declared-offset bytes of a flag-1 file.

Evidence: measured - 19 flag-1 files equal to seeds/match_challenge.seed RAM; docs/loriciel-formats.md

#### Scenario: A flag-1 sample
- **WHEN** the game plays the collision sound
- **THEN** it plays the bytes the original holds in memory during a match
- **AND** they differ from the bytes at the declared offset

#### Scenario: A flag-0 file
- **WHEN** an intro animation file is read
- **THEN** it is taken from its declared offset with exactly its declared size

### Requirement: Loaded content matches the original
Each loaded file SHALL be byte-identical to its reference hash, and, where the original holds the whole file in memory during a match, to that memory. This includes the sample files stored without a packed header.

Evidence: measured - 11 samples, 3 sprite and tile files and 5 others found whole in seed RAM

#### Scenario: Packed and raw samples
- **WHEN** all eleven sample files are loaded
- **THEN** the six packed and the five raw ones each equal their reference hash

#### Scenario: Damaged image
- **WHEN** a packed file in the image is cut short or altered in size
- **THEN** loading fails and names the file

### Requirement: Game program segments
The game data carried by the program file SHALL be laid out as its segment list states: each segment's length, load address and either its bytes or zero fill. Animation cells, frame blocks and HUD glyph data SHALL be read from that layout.

Evidence: measured - PROGRAM.HA segments $800, $8000, $156FC; 99.99% of $8000 segment equals seed RAM

#### Scenario: Three segments
- **WHEN** the program file is loaded
- **THEN** code is placed at $8000, a zero-filled area at $156FC and a data block at $800
- **AND** the segment list consumes the file exactly

#### Scenario: Animation data is present
- **WHEN** an animation frame of either player is looked up
- **THEN** its frame block and pixel data are found without any memory capture

### Requirement: Disk image is the only asset source
The game SHALL obtain all the graphics and sound it shows or plays from the disk image, with no emulator capture. If the image is missing or does not parse, the game MUST say so and MUST NOT silently substitute placeholder art or other bytes.

Evidence: measured - all loaded assets are recoverable from assets/disch/DSC

#### Scenario: Fresh checkout
- **WHEN** the game is started with only the files tracked in the repository
- **THEN** original tiles and sprites are drawn and original samples are played

#### Scenario: No image
- **WHEN** the configured image path does not exist
- **THEN** the game reports the path it tried and exits
