# player-movement Specification

## Purpose
Defines the player state machine as far as it is implemented: walking, turning, standing throw selection, animation timing and knock-down movement.

## Requirements

### Requirement: Implemented player states
Each player SHALL be in one numbered state. Behaviour exists for 0 idle, 1-2 walk, 3-4 running throw, 11-12 knocked, 15-16 standing throw, 17 recovery, 18 intercept, 20 turn, 23 dead and 27 reach; 5-6 (up, down) for player 2 only. States 15-17 and 27 end in idle with their animation.
Evidence: measured - state rows of golden.ndjson and tile_damage.ndjson; states 5, 6 and 12 are code-read, $10e2c, $c6ec

#### Scenario: Recovery returns to idle
- **WHEN** golden.ndjson is replayed past player 2's throw
- **THEN** player 2 leaves state 15 for 17 and then 0 on the recorded frames

### Requirement: Last-state stamp
Every state except 0, 3, 4 and 17 SHALL record its own number as the player's facing value on each pass. Idle SHALL clear it only when no direction and no fire are held.
Evidence: measured - facing rows of golden.ndjson and tile_damage.ndjson frame 60, $f1c0

#### Scenario: Fire alone keeps the stamp
- **WHEN** an idle player holds only fire
- **THEN** the facing value is unchanged

### Requirement: Walking speed and bounds
A walk SHALL move the player 3 units per pass, limited to x 8 to 152, and SHALL continue only while exactly its own direction is held. A destroyed destination cell SHALL NOT stop the step.
Evidence: measured - x rows of p1_walk.ndjson; limits from docs/disc-notes.md Part 4; the unblocked step is code-read, $f654-$f86c

#### Scenario: Right limit
- **WHEN** a player at x = 150 walks right for one pass
- **THEN** the player is at x = 152

#### Scenario: A diagonal does not walk
- **WHEN** a walking player holds its direction together with up
- **THEN** the player does not step and enters the turn state

### Requirement: Turning from and to standing
Starting a walk from standing, or ending one, SHALL pass through the turn state for a 4-tick animation before the walk or idle begins. A walk started while the facing value is not clear SHALL skip the turn.
Evidence: measured - golden.ndjson frames 7, 11, 29, 86-89, $f260, $1094a

#### Scenario: Left from a standing start
- **WHEN** an idle player with a clear facing value starts holding left
- **THEN** the sampled states are 20, 20, 20, then 1

### Requirement: Floor cell tracking
A moving player's floor cell SHALL be 8 plus the column (1 to 4, each 40 units wide, from x = 0), plus 4 when the player's depth is above 14.
Evidence: measured - cell rows of golden.ndjson and p1_walk.ndjson, $f836-$f842

#### Scenario: Crossing a column boundary
- **WHEN** a player at depth 18 walks from x = 78 to x = 81
- **THEN** the floor cell changes from 14 to 15

### Requirement: Player 1 animation timing
Player 1's animation SHALL advance through cells with fixed tick counts, each cell giving a horizontal offset and a hit box. The idle sequence SHALL loop. An idle player SHALL apply a pending offset to x once.
Evidence: measured - animation cursor, offset and hit box rows of golden.ndjson, tile_damage.ndjson, p1_walk.ndjson, $f1c4, $2c78

#### Scenario: Long pauses in idle
- **WHEN** player 1 stands idle
- **THEN** its cell holds are 6,6,6,6,48,6,6,6,48,6,6,6,48,6,6,6 ticks and the sequence repeats

### Requirement: Player 2 standing throw selection
Idle player 2 holding fire with a direction other than down, under its disc cap, SHALL enter state 16 after stepping 4 left or state 15 after stepping 4 right, chosen by the held direction, the floor 13 units to one side and, with neither, the last throw's side. Fire alone SHALL throw nothing.
Evidence: measured - golden.ndjson and tile_damage.ndjson state and x rows, $ad82-$ae8c

#### Scenario: At the cap
- **WHEN** player 2 holds fire and up while its discs in play equal its cap
- **THEN** player 2 does not enter a throw state

### Requirement: Player 2 running throw entry
A walking player 2 that holds fire without down, with discs in play different from its cap, SHALL enter state 3 (walking left) or 4 (walking right) when the cell 38 units ahead is standing.
Evidence: measured - tile_damage.ndjson frame 162 (state 4); state 3 is code-read, $ae90, $aef0

#### Scenario: Fire during a right walk
- **WHEN** tile_damage.ndjson is replayed over frame 162
- **THEN** player 2 changes from state 2 to state 4

### Requirement: Knock-down movement
State 11 SHALL move the player one depth unit toward its own wall per new animation cell, stopping at 2 (player 1) or 69 (player 2). State 12 SHALL move it one unit the other way per new cell. Both end in idle.
Evidence: measured - golden.ndjson frames 63-70, p1_walk.ndjson frame 256; state 12 is code-read, $10554, $be54, $1057c

#### Scenario: Player 1 sinks
- **WHEN** player 1 at depth 18 is knocked down
- **THEN** its depth reads 17 from the first cell change and 16 from the next

### Requirement: Death state is terminal
An idle player marked down SHALL enter state 23, run the death animation and never leave that state.
Evidence: measured - golden.ndjson frame 97, $f11c, $10a72

#### Scenario: No way out
- **WHEN** a player in state 23 is given any input
- **THEN** its state stays 23 and it does not move
