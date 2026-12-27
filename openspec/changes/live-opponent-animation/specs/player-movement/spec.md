# Spec Delta

## ADDED Requirements

### Requirement: Walk animation holds beside a drop
While a player walks sideways and the floor 24 units ahead is off the platform
or destroyed, the walk SHALL keep showing its current animation cell, while the
position still advances. When the floor ahead is sound again, the sequence
SHALL resume.

Evidence: code-read - $f60a, $f78e, $f9a4, $b204, $b386; consistent with p1_walk.ndjson f131-135 and bonus.ndjson f141-145

#### Scenario: Opponent walks toward the right edge
- **WHEN** player 2 walks right past x 128 in the recorded p1_walk and bonus matches
- **THEN** its animation cursor matches the recording on every tick up to the end of the walk

#### Scenario: Player 1 walks toward an edge
- **WHEN** the original is recorded with player 1 walking within 24 units of an edge and the recording is committed as a fixture
- **THEN** the simulated animation cursor matches it on every tick

### Requirement: Opponent animation runs in live play
Player 2's animation frame, hit box and per-frame horizontal offset SHALL follow
its own state from the simulation alone, with no external recording. Every
state the opponent AI can put player 2 in SHALL animate and leave as the
original does.

Evidence: measured - golden and tile_damage for the states they visit; unknown - other states

#### Scenario: Live match
- **WHEN** a match is simulated from inputs only and player 2 walks
- **THEN** its animation cursor, hit box and horizontal offset change with the walk

#### Scenario: State not covered by a fixture
- **WHEN** the original is recorded with the AI putting player 2 in a state no fixture covers and the recording is committed as a fixture
- **THEN** this requirement is revised to match it and the simulation reproduces the recording
