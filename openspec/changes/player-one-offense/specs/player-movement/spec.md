# Spec Delta

## ADDED Requirements

### Requirement: Depth movement
From idle, holding up or down SHALL move player 1 one row per tick deeper or
nearer while the direction is held, within rows 2 to 25, and the player SHALL
return to idle on release. A sideways direction added to it SHALL move
diagonally.

Evidence: code-read - $f222-$f25c, $fb6e, $fe32

#### Scenario: Holding up
- **WHEN** player 1 holds up from the starting row
- **THEN** the row rises by one each tick until release or the far limit

#### Scenario: Recording
- **WHEN** the original is recorded holding up, down and both diagonals and the recording is committed as a fixture
- **THEN** position and animation match it and this requirement is revised if they show otherwise
