# asset-formats Specification

## Purpose
Defines how the project's tools read the original disk container, unpack its files and decode its graphics and sound samples.

## Requirements

### Requirement: Disk directory
The tools SHALL read the game filesystem from a directory at byte 0x200 of 32-byte big-endian records (name, flag, start track, 1-based sector, sector count, byte size), locating a file at `(track * 10 + sector - 1) * 512`. Overlapping files are legal.
Evidence: measured - docs/loriciel-formats.md ss3 and ss6, 34 entries of assets/disch/DSC

#### Scenario: Known anchors
- **WHEN** the hard-disk image is verified
- **THEN** LAUNCHER.HA is at 0x1400 with 8394 bytes, DISC.ALL at 0x3600 with 316786 and 50.NSQ at 0x50C00 with 69428

#### Scenario: Malformed record
- **WHEN** a record's size exceeds its sectors or its span exceeds the image
- **THEN** the tool reports the record and does not crash

### Requirement: True location of packed files
For the hard-disk image, the tools SHALL extract a flag-1 file from its declared offset plus 404480 bytes, depacking it if it starts with the packed magic and copying it otherwise. This rule does not apply to the raw floppy image.
Evidence: measured - 23 entries with matching sizes, reports/part14-containers.md

#### Scenario: Extracting a packed graphic
- **WHEN** DALLES01.DAT is extracted from the hard-disk image
- **THEN** 31664 bytes are written with a SHA-256 starting 99a876e8

### Requirement: Ice! depacking
The tools SHALL depack a container of magic `Ice!`, packed length (header included) and unpacked length into exactly the unpacked length, and SHALL fail with an error on a bad magic, truncation or out-of-bounds reference.
Evidence: measured - four live RAM captures, reports/part13-codec.md

#### Scenario: Proof files
- **WHEN** PLAYER01.DAT, ENEMY01.DAT and DECOR00.DAT are extracted
- **THEN** 152360, 63070 and 32032 bytes match the SHA-256 values captured from the running game

#### Scenario: Truncated input
- **WHEN** fewer bytes than the packed length are given
- **THEN** depacking fails and writes no output

### Requirement: NSQ animation decoding
The tools SHALL decode an NSQ file (magic `NSEQ`, frame count, 3-byte frame offsets) frame by frame as a tile-bank stream followed by blits onto a persistent 320x200 screen, with an optional 16-colour palette per frame. Empty frames SHALL leave the screen unchanged.
Evidence: measured - strict accounting of 50.NSQ and LORI.NSQ, reports/part14-nsq.md

#### Scenario: Every frame is accounted for
- **WHEN** both NSQ files are checked
- **THEN** 50 of 50 and 36 of 36 frames pass, 9 of the latter being empty

### Requirement: Planar bitmaps and palette
The tools SHALL decode low-resolution bitmaps as big-endian bitplane words interleaved per 16 pixels, leftmost pixel in the top bit, plane 0 as index bit 0, and palette words as 3 bits each of red, green and blue.
Evidence: code-read - front-end decoders with synthetic-image tests, reports/part13-sprites.md

#### Scenario: Short input
- **WHEN** the input is shorter than width, height and plane count require
- **THEN** decoding yields no image

#### Scenario: Palette word
- **WHEN** the palette word 0x0411 is converted
- **THEN** the colour is (145, 36, 36)

### Requirement: Wall tile icons
The tools SHALL read six 32x16 four-plane wall icons from the depacked tile file, starting at pixel row 48 and 16 rows apart, in the order equals, triangle, square, pentagon, circle, lemniscate.
Evidence: measured - rendered images, reports/part13-sprites.md; DALLES01.DAT

#### Scenario: Last icon
- **WHEN** the lemniscate icon is decoded
- **THEN** it is taken from rows 128 to 143

### Requirement: Masked sprite frames
The tools SHALL decode a sprite frame from its frame block as rows of 16-pixel groups, each the plane words followed by one mask word where a set bit is transparent: 16 pixels wide with four planes, or 32 with three, as the block selects.
Evidence: measured - 453 opaque pixels of the idle frame match Hatari, reports/part14-psprites.md; the 32-pixel form is code-read

#### Scenario: Transparent pixel
- **WHEN** a mask bit is set
- **THEN** that pixel is transparent whatever the plane bits hold

#### Scenario: Bad frame block
- **WHEN** a block claims a height of zero or less, or more data than exists
- **THEN** no image is produced

### Requirement: Sample export
The tools SHALL export each `.SPL` entry, headerless signed 8-bit mono PCM, as a 16-bit WAV file at a chosen rate, 8000 Hz by default. The default rate is a playback choice, not a measured property of the game.
Evidence: code-read - filesystem tool samples command

#### Scenario: Exporting samples
- **WHEN** samples are exported without a rate
- **THEN** each WAV declares 8000 Hz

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
