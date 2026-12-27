# Spec Delta

## ADDED Requirements

### Requirement: Depth movement
From idle with fire released, holding up or down SHALL move player 1 one row
per tick deeper or nearer, within rows 2 to 25, and release SHALL return the
player to idle. A sideways direction added to it SHALL move one unit of X per
tick, within 8 to 152.

Evidence: measured (oracle) - tests/fixtures/p1_depth*.ndjson

#### Scenario: Holding up
- **WHEN** player 1 holds up from the starting row
- **THEN** the row rises by one each tick until release or row 25

#### Scenario: Diagonal
- **WHEN** player 1 holds up and right
- **THEN** each tick adds one row and one unit of X

#### Scenario: Recording
- **WHEN** the recording is replayed
- **THEN** state, position, cell, cursor and hit box equal the original's on every frame

#### Scenario: Reaching a limit
- **WHEN** the row or X reaches its limit
- **THEN** the player is held there; the states the original enters (24, 25, 13, 14) belong to falling-and-floor-loss
