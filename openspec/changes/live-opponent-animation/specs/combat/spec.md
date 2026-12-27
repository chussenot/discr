# Spec Delta

## ADDED Requirements

### Requirement: Opponent throw releases from its animation
The disc thrown by player 2 SHALL leave its hand on the release frame of its
standing-throw or running-throw animation, with nothing but the simulation
deciding the moment.

Evidence: measured - $c068/$c0fe release on exact cells (golden.ndjson f51); code-read - running throws

#### Scenario: Live throw
- **WHEN** the opponent AI presses fire with a direction and has a disc available
- **THEN** a disc appears on the release frame and player 2 follows through

#### Scenario: No disc available
- **WHEN** player 2 already has as many discs out as it is allowed
- **THEN** no throw starts

### Requirement: Uncommitted intercept ends
A player in the intercept pose who does not commit SHALL return to idle when the
pose's animation ends.

Evidence: code-read - $c196 shares the tail at $ac40; end of sequence at $ac78 restores idle. $1089e for player 1

#### Scenario: Fire not held
- **WHEN** a player enters the intercept pose and does not hold fire at a commit frame
- **THEN** the player is idle again after the pose's last frame
