# arena-floor Specification

## Purpose
Defines the two tile banks, how a disc impact damages and destroys a tile, and how a destroyed tile leaves player 1's floor after its collapse.

## Requirements

### Requirement: Two banks of eight tiles, each held twice
The arena SHALL hold one independent bank per player, each of eight tiles as a damage record and a walk copy. Each entry SHALL have a type (0 = destroyed) and hit points. Disc impacts change the damage record; player movement reads the walk copy.
Evidence: measured - banks column of golden.ndjson and tile_damage.ndjson, $7616, $7596, $a3a6

#### Scenario: The banks are independent
- **WHEN** tile_damage.ndjson is replayed and a disc damages a tile of player 1's floor
- **THEN** no tile of player 2's floor changes

### Requirement: Impact cell from disc position
A wall impact SHALL strike the tile in column `1 + (x + 4) / 40` of the disc, taking the second row of four when the disc's height is above 70.
Evidence: measured - tile_damage.ndjson frames 70 and 208, $a24c

#### Scenario: Column boundaries sit four units left of 40
- **WHEN** discs at height 60 hit the wall at x = 35 and x = 36
- **THEN** they strike tiles 1 and 2 respectively

#### Scenario: A high disc strikes the second row
- **WHEN** a disc at x = 10 and height 81 hits the wall
- **THEN** it strikes tile 5

### Requirement: Tile damage and destruction
An impact SHALL subtract the disc's damage from the struck tile's hit points, clamped at 0. At 0 the damage record's type SHALL become 0. An impact on an entry whose type is already 0 SHALL change nothing.
Evidence: measured - tile_damage.ndjson frames 70, 119, 170, 208, $a2ec-$a354

#### Scenario: A surviving hit
- **WHEN** a disc with damage 3 strikes a tile with type 2 and 4 hit points
- **THEN** the tile has type 2 and 1 hit point

#### Scenario: A destroying hit
- **WHEN** a disc with damage 3 strikes a tile with 1 hit point
- **THEN** the tile has type 0 and 0 hit points

### Requirement: Collapse delays the loss of player 1's floor
When a tile of player 1's bank is destroyed, its walk copy SHALL keep its type until the 50th collapse step, the destroying frame's step counting first. Then the walk copy's type SHALL become 0 and its hit points stay. Specified for tiles 1 to 7 only.
Evidence: measured - tile_damage.ndjson frames 70 to 119, p1_walk.ndjson, $14ba4-$14bb8

#### Scenario: Delay at one step per frame
- **WHEN** a tile is destroyed on frame 70 and every following frame has one outer iteration
- **THEN** the walk copy reads type 1 through frame 118 and type 0 on frame 119

#### Scenario: Fewer steps than frames
- **WHEN** some frames after the destruction run no outer iteration
- **THEN** the walk copy is cleared correspondingly later

### Requirement: At most four collapses in flight
The game SHALL run at most four tile collapses at once. A destruction with all four busy SHALL still destroy the damage record but SHALL start no collapse.
Evidence: code-read - $a386-$a3b6; unit test only, no fixture has two collapses at once

#### Scenario: A fifth destruction
- **WHEN** a tile is destroyed while four collapses are running
- **THEN** its damage record reads type 0
- **AND** its walk copy is never cleared by that destruction

### Requirement: Far-wall impacts damage player 2's bank
A damaging impact on the wall behind player 2 SHALL apply the same cell and damage rules to player 2's bank. This requirement does not cover the collapse that follows.
Evidence: code-read - $a5d6, $9f5e; no committed fixture reaches this hit

#### Scenario: Player 1's disc hits the far wall
- **WHEN** a disc owned by player 1 with damage 1 reaches the far wall over a tile with 4 hit points
- **THEN** that tile of player 2's bank has 3 hit points

### Requirement: Indestructible tiles
A tile whose hit-point value is the original's indestructible value (7) SHALL NOT lose hit points from an ordinary disc.

Evidence: code-read - $9f98 and $a28a compare the hit-point word with 7

#### Scenario: Ordinary disc on an indestructible tile
- **WHEN** a disc with no bonus strikes a tile holding 7
- **THEN** the disc bounces and the tile keeps 7

### Requirement: Every tile has its own floor cell
Each side SHALL have eight tiles, each with a hit-point record and a separate
walkable record; all eight walkable records, the last included, SHALL be
readable and removable. A bank is addressed by cell numbers 1 to 16, with
number 0 unused.

Evidence: measured - seed memory at $7596/$7616, 17 entries of 8 bytes: index 0 unused, 1-8 hold hit points, 9-16 walk copies

#### Scenario: Last tile intact
- **WHEN** a player stands on cell 16 of an intact floor
- **THEN** the floor there counts as standable

#### Scenario: Last tile destroyed
- **WHEN** the eighth tile is destroyed and its collapse finishes
- **THEN** cell 16 is no longer standable

### Requirement: Collapse removes floor on the struck side
When a tile is destroyed, the floor that disappears SHALL be on the same side as
the wall that was hit, and the other side's floor SHALL be untouched.

Evidence: measured - tests/fixtures/farhit.ndjson (oracle, poked seed): $a15a claims $75d6+d5 in the far pool $775e; near claim at $a3a6 uses $7656+d5

#### Scenario: Far wall destroy
- **WHEN** the original is recorded destroying a far-wall tile and the recording is committed as a fixture
- **THEN** only the far floor cell under that tile disappears, on the same tick as in the recording
