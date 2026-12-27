# Spec Delta

## ADDED Requirements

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
