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
A moving player's floor cell SHALL be 8 plus the column (1 to 4, each 40 units wide, from x = 0), plus 4 when the player's depth is above 14. It SHALL be 0 until a program's first iteration stores it.
Evidence: measured - cell rows of golden.ndjson and p1_walk.ndjson, $f836-$f842; match_whole_st_first and Hatari's first set-up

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
State 11 SHALL move the player one depth unit toward its own wall per new animation cell, stopping at 2 (player 1) or 69. State 12 SHALL move it one unit the other way. Both end in idle. A cell already shown is not new, as when a knock-down restarts its sequence.
Evidence: measured - golden.ndjson frames 63-70, p1_walk.ndjson 256, match_whole_st_14_204; state 12 code-read, $10554, $1057c

#### Scenario: Player 1 sinks
- **WHEN** player 1 at depth 18 is knocked down
- **THEN** its depth reads 17 from the first cell change and 16 from the next

### Requirement: Death state is terminal
An idle player marked down SHALL enter state 23, run the death animation and never leave that state.
Evidence: measured - golden.ndjson frame 97, $f11c, $10a72

#### Scenario: No way out
- **WHEN** a player in state 23 is given any input
- **THEN** its state stays 23 and it does not move

### Requirement: Falling when the floor vanishes
A player whose own cell is no longer floor SHALL start falling on that frame,
unless already in a jump or falling. The fall cannot be interrupted, marks that
player as lost and the opponent as winner, and counts as a death when its
animation ends.

Evidence: code-read - $10f16, $c76c, $10dda, $c69a, $10aba

#### Scenario: Floor destroyed under a player
- **WHEN** the original is recorded destroying the tile under each player and the recording is committed as a fixture
- **THEN** the fall starts on the recorded frame and the round ends as recorded

#### Scenario: Mid-jump
- **WHEN** the floor under a jumping player vanishes
- **THEN** the jump continues and the floor is checked again after landing

### Requirement: Jumping a one-tile gap
Walking sideways onto a missing cell with sound floor just beyond SHALL make the
player jump across it.

Evidence: code-read - $f65c-$f6e0, $f892-$f8f4, $b252-$b2d6, $109aa, $10a0e; manual - gaps

#### Scenario: Gap of one
- **WHEN** the original is recorded walking over a single hole each way and the recording is committed as a fixture
- **THEN** the player lands on the far side as recorded

### Requirement: Stumbling at an edge
Walking sideways into a gap with no floor beyond SHALL stop the player in a
stumble. If the direction is still held when the stumble ends, and the player is
not at the platform's side limit, the player SHALL fall.

Evidence: code-read - $f690-$f6a6, $f7dc, $105f4, $106b2; measured - stumble without fall at x 8, bonus_code1.ndjson f42

#### Scenario: Release in time
- **WHEN** the direction is released before the stumble ends
- **THEN** the player returns to idle

#### Scenario: Keep pushing
- **WHEN** the original is recorded walking into a two-tile gap without releasing and the recording is committed as a fixture
- **THEN** the player falls as recorded

### Requirement: Drops in depth and diagonally
Moving in depth SHALL stop at a hole straight ahead and at the back or front
limit, undoing the step onto a hole. If the direction is still held when the
stop ends, the player SHALL fall, except at the limit away from the opponent
(row 2 for player 1, row 69 for player 2), where the player only returns to
idle.

Evidence: measured - $fbb2, $fe76, $b594, $b83a, $10ac4, $10b7a, $c3bc, $c478; drop_limit_*, drop_back_p1, drop_front_p2, drop_hole_*

#### Scenario: Release at the edge
- **WHEN** the direction is released before the stop ends
- **THEN** the player returns to idle on the sound side of the edge

#### Scenario: Keep pushing
- **WHEN** the direction is held until the stop ends, at a hole or at the edge facing the opponent
- **THEN** the player moves one row over and falls

### Requirement: Diagonal drops
Moving in depth with the stick also pushed sideways, a player reaching a hole
SHALL jump diagonally if the cell one column and one row on is sound. Without
one, the step SHALL be undone and the player stumble sideways, or stop in depth
when only the row changed. Passing a side limit SHALL stumble. The cells the
original tests, its mistakes included, are kept.

Evidence: measured - $fcdc-$100c0, $b6be-$ba98; fixtures drop_jump_*, drop_bug_*, drop_block_*, drop_side_limit (drops.provenance.md)

#### Scenario: Landing cell sound
- **WHEN** the diagonal cell is sound
- **THEN** the player crosses the hole and the floor is checked again on landing

#### Scenario: Player 2 reads the wrong words
- **WHEN** player 2 moves up and left from the far row onto a hole
- **THEN** whether it jumps depends on player 1's hit-point records, not on the cell it lands on

### Requirement: Knocked over the back edge
A player in the upward knock-down on the back row (player 1 row 25 or more,
player 2 row 50 or less) SHALL, at its next animation cell, move one row further
and start falling.

Evidence: measured - $10592/$105a4, $be90/$bea0; sound_events.ndjson runs rand6 ($105c2), patch_two15 ($bebe, patched RAM); oracle only

#### Scenario: Pushed past the last row
- **WHEN** the recorded upward knock-down on the back row is replayed
- **THEN** the player moves one row over and enters the fall on the recorded frame

### Requirement: Depth movement
From idle with fire released, holding up or down SHALL move player 1 one row
per tick deeper or nearer, within rows 2 to 25, and release SHALL return the
player to idle, except that with fire alone held and a disc in hand the state lasts until its animation ends. A sideways direction added to it SHALL move one unit of X per
tick, within 8 to 152.

Evidence: measured (oracle) - tests/fixtures/p1_depth*.ndjson, match_whole_st_32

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
